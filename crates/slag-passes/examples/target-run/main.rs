//! Runs a program on the processor in the form that an emitter gets, with the resources that a plan describes.
//!
//!     target-run <plan>
//!
//! The program is a text that `slagc -mono-ir` has written, so the front half of the compiler has no part in this.
//! Its first line says for which target it is. All passes for this target run, and then the interpreter runs what they leave.
//! A value that a pass breaks is wrong here too, on any machine and without the compiler of the target.
//! What the emitter does afterwards is not seen here.
//!
//! The plan is one for `tools/vulkan-run.c`, `tools/metal-run.m` or `tools/d3d12-run.c`, whose comments describe it, with these differences.
//!
//! - `program` names the text instead of code.
//! - `compute` has no name of a function and no size of a group, not even for Metal.
//! - `text` is a line of its own. It shows what the shader prints as `text <hexadecimal bytes>`, in front of the buffers.
//!
//! A resource goes where the bindings of the program say, as in a driver, so what the host is told about the places is checked too.
//! Nothing is left out in silence: whatever this program, the plan or the interpreter does not know ends the run.
//! The exit code is 1 for a mistake in the plan, 3 when the run fails or the passes leave something that breaks a rule, 4 when something is not known here, and 5 when the passes refuse the program.
//!
//! This is an example of the crate because only its tests may know both the passes and the interpreter, and no product has any of it.

mod bind;
mod plan;
#[cfg(test)]
mod tests;

use slag_base::{Code, Diag, Diags, List, Meter, Names, Severity, Shared};
use slag_interp::{Division, Event, Fault, Memory, Options, Program};
use slag_ir::{EntryPoint, GlobalKind, Lang, Module, Mono, Platform, Room, Rules, Target};
use slag_layout::Layouts;
use slag_passes::Wishes;
use std::fmt::Write;
use std::process::ExitCode;

/// Why there is no result, as the exit code and in words.
#[derive(Debug, PartialEq)]
pub enum Stop {
    /// The plan has a mistake.
    Wrong(String),
    /// The program cannot be right as it is.
    Failed(String),
    /// The passes refuse the program for its target.
    Refused(String),
    /// Nobody can say anything about the program here.
    Lacking(String),
}

pub fn wrong(what: impl Into<String>) -> Stop {
    Stop::Wrong(what.into())
}
pub fn lacking(what: impl Into<String>) -> Stop {
    Stop::Lacking(format!("this runner does not know {}", what.into()))
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let read = |path: &str| {
        let text = std::fs::read_to_string(path);
        text.map_err(|error| wrong(format!("{path}: {error}")))
    };
    let done = match &args[..] {
        [plan] => read(plan).and_then(|plan| run(&plan, read)),
        _ => Err(wrong("usage: target-run <plan>")),
    };
    let (code, what) = match done {
        Ok(shown) => {
            print!("{shown}");
            return ExitCode::SUCCESS;
        }
        Err(Stop::Wrong(what)) => (1, what),
        Err(Stop::Failed(what)) => (3, what),
        Err(Stop::Lacking(what)) => (4, what),
        Err(Stop::Refused(what)) => (5, what),
    };
    eprintln!("{what}");
    ExitCode::from(code)
}

/// Runs a plan and gives what it shows. `read` gives the text of a file.
fn run(plan: &str, read: impl Fn(&str) -> Result<String, Stop>) -> Result<String, Stop> {
    let plan = plan::read(plan)?;
    let (platform, mut module, mut names) = prepared(&read(&plan.program)?)?;
    let lang = platform.lang;
    // Without the emitter, the version that the text was made for is all that is known, as it is for code in HLSL.
    let of = |e: &EntryPoint| e.setup.fours.in_code(e.threads, &platform);
    let fours = module.entries.iter().map(|(_, e)| of(e)).collect();
    let division = Division::of_code(lang, fours);
    if slag_interp::has_blocks(&module) {
        let mut diags = Diags::new();
        let all: List<_> = module.funcs.ids().collect();
        slag_interp::translate(&mut module, &all, &mut names, &mut diags);
        refuse(&diags)?;
    }
    let entry = match module.entries.ids().collect::<Vec<_>>()[..] {
        [entry] => entry,
        _ => return Err(wrong("the program has not exactly one entry point")),
    };
    let mut bound = bind::bind(&plan, &module, entry, lang, &names)?;
    for (_, g) in module.globals.iter_mut() {
        // The host binds both, and the interpreter has only one word for it.
        // As a variable of the program, an array of descriptors would start with zeros, and nobody would hear of it.
        if g.kind == GlobalKind::Heap {
            g.kind = GlobalKind::Param;
        }
    }
    let special = slag_interp::specialize(&module, &bound.host);
    let module = special.as_ref().unwrap_or(&module);
    // The passes have written most places into the types, and the emitter leaves the others to the rules of the target.
    let layouts = Layouts::new(slag_layout::Options::new(platform));
    let memory = Shared::new(Memory::new(module, layouts).map_err(fault)?);
    let options = Options::default();
    let program = Program::for_waves(module, &names, memory, division, options.wave);
    let program = program.map_err(fault)?;
    let mut meter = Meter::unlimited();
    let host = &mut bound.host;
    let report = slag_interp::dispatch(&program, entry, plan.groups, host, &options, &mut meter);
    let report = report.map_err(fault)?;
    if report.times(Event::MissingResource) > 0 {
        let what = "the shader used a resource that nothing is bound to, and got zeros";
        return Err(Stop::Failed(what.into()));
    }
    let mut shown = String::new();
    if plan.shows_text {
        let _ = writeln!(shown, "text {}", hex(report.text.as_str().as_bytes()));
    }
    for name in &plan.shown {
        let _ = writeln!(shown, "{name} {}", hex(&bound.bytes(&plan, name)?));
    }
    Ok(shown)
}

/// The program after all passes, and the target for which it is.
fn prepared(text: &str) -> Result<(Platform, Module<Target>, Names), Stop> {
    let (first, rest) = text.split_once('\n').unwrap_or_default();
    let platform = platform(first)?;
    let mut names = Names::new();
    let module: Module<Mono> = slag_ir::parse(rest, &mut names)
        .map_err(|e| wrong(format!("line {} of the program: {}", e.line + 1, e.what)))?;
    let broken = |form: &str, problems: List<slag_base::Text>| match problems.first() {
        Some(problem) => Err(Stop::Failed(format!("the {form} breaks a rule: {problem}"))),
        None => Ok(()),
    };
    broken("program", slag_ir::verify(&module, &names))?;
    let mut diags = Diags::new();
    let done = slag_passes::prepare(
        module,
        &slag_layout::Options::new(platform),
        &Wishes::NONE,
        &mut Room::unlimited(),
        &mut names,
        &mut diags,
    );
    refused(&diags)?;
    let module = done.map(|p| p.module);
    let module = module.ok_or(Stop::Failed("the passes give no program".into()))?;
    // What follows relies on these rules just as an emitter does.
    broken(
        "result of the passes",
        slag_ir::verify_target(&module, &platform, &names),
    )?;
    Ok((platform, module, names))
}

/// What the first line of a program says about its target.
fn platform(line: &str) -> Result<Platform, Stop> {
    let unknown = || wrong(format!("'{line}' does not say for which target it is"));
    let mut words = line
        .strip_prefix("expanded for ")
        .ok_or_else(unknown)?
        .split(' ');
    let name = words.next().unwrap_or_default();
    let lang = Lang::ALL.into_iter().find(|lang| lang.name() == name);
    let mut platform = Platform::new(lang.ok_or_else(unknown)?);
    while let Some(word) = words.next() {
        let mut rules = || {
            let name = words.next()?;
            Rules::ALL.into_iter().find(|rules| rules.name() == name)
        };
        match word {
            // What the target has besides decided about the program before this text was written.
            "with" => break,
            "constants" => platform.constant_rules = Some(rules().ok_or_else(unknown)?),
            "storage" => platform.storage_rules = Some(rules().ok_or_else(unknown)?),
            version => {
                let numbers = version.split_once('.');
                let numbers = numbers.and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?)));
                platform.version = numbers.ok_or_else(unknown)?;
            }
        }
    }
    Ok(platform)
}

/// Stops at what the passes say about the program.
///
/// They check their own result, and a rule that it breaks is their mistake, whatever else they say.
/// Taken for a refusal, it would look like something that the target lacks, and nobody would hear of it.
fn refused(diags: &Diags) -> Result<(), Stop> {
    let errors = diags.iter().filter(|d| d.severity == Severity::Error);
    match errors.min_by_key(|d| d.code != Code::INTERNAL) {
        Some(d) if d.code == Code::INTERNAL => Err(stopped(d)),
        Some(d) => Err(Stop::Refused(format!("{}: {}", d.code, d.message))),
        None => Ok(()),
    }
}

fn refuse(diags: &Diags) -> Result<(), Stop> {
    match diags.iter().find(|d| d.severity == Severity::Error) {
        Some(d) => Err(stopped(d)),
        None => Ok(()),
    }
}

fn fault(fault: Fault) -> Stop {
    match fault {
        Fault::Diag(all) => match all.first() {
            Some(d) => stopped(d),
            None => Stop::Failed("the run ended without a reason".into()),
        },
        Fault::Stop(_) => Stop::Failed("the run did not come to an end".into()),
    }
}

fn stopped(d: &Diag) -> Stop {
    let what = format!("{}: {}", d.code, d.message);
    match d.code {
        Code::UNSUPPORTED => Stop::Lacking(what),
        _ => Stop::Failed(what),
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}
