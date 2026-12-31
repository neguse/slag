//! `slagc`, the command line compiler.
//!
//! It takes the options of `slangc`. It reads the files that the session asks for, which the library never does itself.
//! Everything that it needs from its surroundings goes through [`System`], so that tests can run it where there are no files.
#![forbid(unsafe_code)]

mod args;
mod check;
mod embed;
mod errors;
mod extras;
mod foreign;
mod job;
mod look;
mod names;
pub mod options;
mod outputs;
mod target;

use args::{Action, Args, Bad};
use check::{Sample, Verdict};
use embed::Content;
use extras::{Ask, Color, Shape};
use slag::base::diag::{render_page, render_rows};
use slag::base::{Code, Diag, Severity, Sources, Span, Text};
use slag::emit::dxil;
use slag::emit::spirv::{TextOptions, disassemble};
use slag::{Answer, Missing, Output, Runnable, Session, Status, Target, interp, ir};
use target::Form;

/// The files and the output of a process.
pub trait System {
    /// `None` when there is no such file.
    fn read(&mut self, path: &str) -> Option<Vec<u8>>;
    /// A name that is the same for all paths that lead to the same file.
    fn identity(&mut self, path: &str) -> String;
    /// Says whether the file could be written.
    fn write(&mut self, path: &str, bytes: &[u8]) -> bool;
    fn print(&mut self, bytes: &[u8]);
    fn print_error(&mut self, text: &str);
    /// Everything that comes in through the standard input. `None` when it cannot be read.
    fn read_input(&mut self) -> Option<Vec<u8>> {
        None
    }
    /// Whether messages go to a terminal, which shows colors.
    fn has_terminal(&self) -> bool {
        false
    }
    /// The whole path of a program, which is a name for the folders of the PATH or a path of its own.
    fn find_program(&mut self, _name: &str) -> Option<String> {
        None
    }
    /// Starts a program and gives it, as its last argument, a file with this content and this ending.
    ///
    /// Gives whether it was content, and what it said. `None` when it could not be started.
    fn show_to(
        &mut self,
        _program: &str,
        _args: &[String],
        _ending: &str,
        _content: &[u8],
    ) -> Option<(bool, String)> {
        None
    }
}

/// Everything went well.
const DONE: u8 = 0;
/// The command line is wrong, or a program that was run ended early.
const FAILED: u8 = 1;
/// The program has mistakes, or nobody can have its code.
const REJECTED: u8 = 2;
/// Something in the program or on the command line is not implemented yet.
const UNSUPPORTED: u8 = 77;
/// slag has a defect.
pub const BROKEN: u8 = 101;

/// The same number as in the C interface.
const DEFECT: Code = Code::own(2);
/// The compiler for a target does not take the code.
const NOT_ACCEPTED: Code = Code::own(900);

/// How messages look.
#[derive(Clone, Copy)]
struct Look {
    shape: Shape,
    is_colored: bool,
}

impl Look {
    fn new(words: &[String], system: &dyn System) -> Look {
        let (shape, color) = extras::look_of_messages(words);
        Look {
            shape,
            is_colored: match color {
                Color::Always => true,
                Color::Never => false,
                Color::Auto => system.has_terminal(),
            },
        }
    }
    /// Prints a message for which the library has made a page and rows.
    fn print(self, page: &str, rows: &str, system: &mut dyn System) {
        match self.shape {
            Shape::Rows => system.print_error(rows),
            Shape::Studio => system.print_error(&look::for_studio(page)),
            Shape::Page if self.is_colored => system.print_error(&look::painted(page)),
            Shape::Page => system.print_error(page),
        }
    }
    /// Says something about the command line or about files, which has no place in a source.
    fn say(self, severity: Severity, code: Code, what: &str, system: &mut dyn System) {
        let (mut page, mut rows) = (Text::new(), Text::new());
        let d = Diag::new(severity, code, Span::NONE, what);
        render_page(&d, &Sources::default(), &mut page);
        render_rows(&d, &Sources::default(), &mut rows);
        self.print(&page, &rows, system);
    }
    fn error(self, code: u32, what: &str, system: &mut dyn System) {
        self.say(Severity::Error, Code::upstream(code), what, system);
    }
    fn unsupported(self, what: &str, system: &mut dyn System) {
        let what = format!("{what} is not supported yet");
        self.say(Severity::Error, Code::UNSUPPORTED, &what, system);
    }
}

/// Says that an option should not be used any more. That counts even when the command line has a mistake elsewhere.
fn warn_about_options(words: &[String], look: Look, system: &mut dyn System) {
    if !words.iter().any(|w| w == args::OLD_PACKING) {
        return;
    }
    let what = format!(
        "'{}' numbers the bits from the top, unlike MSVC; write '-bitfield-packing-rules legacy-msb-first-msvc' for that, or 'msvc' for the order of MSVC",
        args::OLD_PACKING
    );
    look.say(Severity::Warning, Code::upstream(134), &what, system);
}

/// Follows a command line, which does not have the name of the program. Gives the exit code.
pub fn run(words: &[String], system: &mut dyn System) -> u8 {
    let look = Look::new(words, system);
    warn_about_options(words, look, system);
    let mut args = match args::parse(words) {
        Ok(a) => a,
        Err(Bad::Wrong(code, what)) => {
            look.error(code, &what, system);
            // `slangc` finds these mistakes only after it has compiled the program.
            return match code {
                71 | 109..=114 => REJECTED,
                _ => FAILED,
            };
        }
        Err(Bad::Refused(what, why)) => {
            let what = format!("slag does not take {what}: {why}");
            look.say(Severity::Error, Code::UNSUPPORTED, &what, system);
            return UNSUPPORTED;
        }
        Err(Bad::Unsupported(what)) => {
            look.unsupported(&what, system);
            return UNSUPPORTED;
        }
    };
    for (code, what) in &args.warnings {
        look.say(Severity::Warning, *code, what, system);
    }
    for ask in &args.extras.asks {
        if let Err((code, what)) = answer(ask, &args.extras, system) {
            look.error(code, &what, system);
            return FAILED;
        }
    }
    if args.action == Action::Answer {
        return DONE;
    }
    let job = match &args.action {
        Action::RunJob(path) => match read_job(path, system) {
            Ok(j) => Some(j),
            Err(f) => return job_failed(&f, look, system),
        },
        _ => None,
    };
    if let Some(j) = &job
        && let Err(f) = j.complete(&mut args.request, args.names_entries)
    {
        return job_failed(&f, look, system);
    }
    let args = &args;
    let answer = match &args.mono {
        None => compile(args, system),
        Some(path) => {
            let read = match path == args::INPUT {
                true => system.read_input(),
                false => system.read(path),
            };
            let Some(bytes) = read else {
                look.error(1, &format!("the file '{path}' does not exist"), system);
                return REJECTED;
            };
            slag::compile_mono(path, &String::from_utf8_lossy(&bytes), &args.request)
        }
    };
    if args.extras.shows_includes {
        for (path, depth) in answer.reads.iter() {
            let gap = "  ".repeat(*depth as usize);
            let what = format!("include {gap}'{path}'");
            look.say(Severity::Note, Code::NONE, &what, system);
        }
    }
    let is_unsupported = report(look, &answer, system);
    if args.action == Action::Write {
        if let Some(what) = outputs::misfit(args, &answer) {
            look.error(70, &what, system);
            return FAILED;
        }
        for what in outputs::blank(args, &answer) {
            look.say(Severity::Warning, Code::upstream(57004), &what, system);
        }
    }
    if args.extras.reflection.is_some() && args.targets.is_empty() && answer.status == Status::Ok {
        let what = "'-reflection-json' tells where a target puts the parameters, but nothing says for which; add a '-target'";
        look.error(52009, what, system);
        return REJECTED;
    }
    // What fails for one target is no reason to keep the code for another from the user.
    if args.action == Action::Write {
        match write(args, &answer, system) {
            Ok(()) => {}
            Err(Loss::File(path)) => {
                look.error(4, &format!("cannot write '{path}'"), system);
                return REJECTED;
            }
            Err(Loss::Defect(why)) => {
                let what =
                    format!("slag has a defect: it cannot read the code that it wrote; {why}");
                look.say(Severity::Error, DEFECT, &what, system);
                return BROKEN;
            }
        }
        if args.extras.validates && !validate(args, &answer, look, system) {
            return REJECTED;
        }
    }
    if is_unsupported {
        return UNSUPPORTED;
    }
    if answer.status != Status::Ok {
        return match args.action {
            Action::Write => REJECTED,
            _ => FAILED,
        };
    }
    match &args.action {
        Action::Write | Action::Answer => DONE,
        Action::RunMain => run_main(args, &answer, look, system),
        Action::RunJob(_) => {
            let (Some(job), Some(output)) = (&job, answer.outputs.first()) else {
                return FAILED;
            };
            match (job.run(output), &output.program) {
                (Ok(text), _) => {
                    system.print(text.as_bytes());
                    DONE
                }
                (Err(job::Failure::Fault(f)), Some(p)) => stopped(p, &f, system),
                (Err(f), _) => job_failed(&f, look, system),
            }
        }
    }
}

/// Compiles the sources, and gives the session the files that it asks for.
fn compile(args: &Args, system: &mut dyn System) -> Answer {
    let mut session = Session::new();
    loop {
        let a = session.compile(&args.request);
        match a.status {
            Status::NeedSource => {
                for m in a.missing.iter() {
                    fetch(&mut session, m, system);
                }
            }
            Status::Paused => {}
            _ => return a,
        }
    }
}

fn read_job(path: &str, system: &mut dyn System) -> Result<job::Job, job::Failure> {
    let text = system.read(path).and_then(|b| String::from_utf8(b).ok());
    let text = text.ok_or(job::Failure::Wrong(format!("cannot read '{path}'")))?;
    job::Job::read(&text)
}

fn job_failed(f: &job::Failure, look: Look, system: &mut dyn System) -> u8 {
    match f {
        job::Failure::Unsupported(what) => {
            look.unsupported(what, system);
            UNSUPPORTED
        }
        job::Failure::Wrong(what) => {
            system.print_error(&format!("error: {what}\n"));
            FAILED
        }
        job::Failure::Fault(_) => FAILED,
    }
}

/// Answers a question about slag, or gives the number and the text of what is wrong with it.
fn answer(
    ask: &Ask,
    extras: &extras::Extras,
    system: &mut dyn System,
) -> Result<(), (u32, String)> {
    match ask {
        Ask::Version => {
            system.print_error(concat!("slag-", env!("CARGO_PKG_VERSION"), "\n"));
        }
        Ask::Warnings => system.print_error(&names::listing()),
        Ask::Path(name) => {
            let found = check::find(name, &extras.paths, system);
            let path = found.as_deref().unwrap_or("not found");
            system.print_error(&format!("{name} path: {path}\n"));
        }
        Ask::Help(group) => match options::help(group.as_deref()) {
            Some(text) => system.print(text.as_bytes()),
            None => {
                let group = group.as_deref().unwrap_or_default();
                let what =
                    format!("there is no group '{group}' of options; '-h' prints their names");
                return Err((63, what));
            }
        },
    }
    Ok(())
}

/// Why the user does not get the code.
enum Loss {
    /// This file cannot be written.
    File(String),
    /// The code is damaged, and this says how.
    Defect(String),
}

/// The bytes of the code in the form that the command line asks for.
fn written(code: &slag::Code, form: Form) -> Result<(Vec<u8>, Content), Loss> {
    let defect = |why: &dyn std::fmt::Display| Loss::Defect(why.to_string());
    Ok(match (code, form) {
        (slag::Code::Spirv(words), Form::Assembly) => {
            let options = TextOptions {
                comments: true,
                ..TextOptions::default()
            };
            let text = disassemble(words, options).map_err(|why| defect(&why))?;
            (text.as_bytes().to_vec(), Content::Text)
        }
        (slag::Code::Dxil(bytes), Form::Assembly) => {
            let bitcode = dxil::container::bitcode(bytes).unwrap_or_default();
            let module = dxil::read(bitcode).map_err(|why| defect(&why))?;
            let text = dxil::print(&module);
            (text.as_bytes().to_vec(), Content::Text)
        }
        (slag::Code::Spirv(_), Form::Code) => (code.bytes().to_vec(), Content::Words),
        (slag::Code::Dxil(_), Form::Code) => (code.bytes().to_vec(), Content::Bytes),
        (slag::Code::Text(_), _) => (code.bytes().to_vec(), Content::Text),
    })
}

/// Lets the compiler for each target look at the code. Says whether all of them take it.
fn validate(args: &Args, answer: &Answer, look: Look, system: &mut dyn System) -> bool {
    let mut is_good = true;
    for (target, o) in args.request.targets.iter().zip(&answer.outputs) {
        let Target::Code(target) = target else {
            continue;
        };
        for (i, code) in o.code.iter().enumerate() {
            let entry = match o.code.len() == 1 {
                true => entry_of(o, None),
                false => entry_of(o, Some(i)),
            };
            let bytes = code.bytes();
            let sample = Sample {
                lang: target.layout.platform.lang,
                version: target.layout.platform.version,
                entry: entry.as_ref().map(|(s, n)| (*s, n.as_str())),
                code: &bytes,
            };
            match check::judge(&sample, &args.extras.paths, system) {
                Verdict::Good => continue,
                // slag has a defect, or the target lacks something that nobody has said.
                Verdict::Bad(what) => look.say(Severity::Error, NOT_ACCEPTED, &what, system),
                Verdict::NoJudge(what) => look.error(100, &what, system),
            }
            is_good = false;
        }
    }
    is_good
}

/// The stage and the name of an entry point. Without a number there has to be only one.
fn entry_of(o: &Output, index: Option<usize>) -> Option<(ir::Stage, String)> {
    let r = o.reflection.as_ref()?;
    let mut entries = r.reflection.entries.iter().map(|(_, e)| e);
    let e = match index {
        Some(i) => entries.nth(i)?,
        None => {
            let first = entries.next()?;
            if entries.next().is_some() {
                return None;
            }
            first
        }
    };
    Some((e.stage, r.names.get(e.name).to_string()))
}

/// Writes the code for all targets into the files of the command line, or prints it.
fn write(args: &Args, answer: &Answer, system: &mut dyn System) -> Result<(), Loss> {
    let mut printed = Vec::new();
    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    let mut add = |path: &str, bytes: Vec<u8>| match path {
        "-" => printed.extend(bytes),
        _ => files.push((path.into(), bytes)),
    };
    let embed = &args.extras.embed;
    let mut made = Vec::new();
    for (t, o) in args.targets.iter().zip(&answer.outputs) {
        for (i, code) in o.code.iter().enumerate() {
            let (bytes, content) = written(code, t.form)?;
            let path = t.outputs.get(i).map_or("-".into(), |path| embed.path(path));
            add(&path, embed.write(&bytes, content));
            if let Some(more) = o.descriptions.get(i) {
                add(&t.debug_path(&path), written(more, Form::Code)?.0);
            }
            made.push(path);
        }
    }
    let found = answer.outputs.iter().find_map(|o| o.reflection.as_ref());
    if let (Some(path), Some(r)) = (&args.extras.reflection, found) {
        let json = r.json().ok_or_else(|| Loss::File(path.clone()))?;
        add(path, json.as_bytes().to_vec());
    }
    let mono = answer.outputs.iter().find_map(|o| o.mono.as_ref());
    if let (Some(path), Some(text)) = (&args.extras.mono, mono) {
        add(path, text.as_bytes().to_vec());
    }
    if let Some(path) = &args.extras.dependencies {
        let mut paths = Vec::new();
        for file in answer.files.iter().filter(|f| f.as_str() != args::INPUT) {
            // Build tools compare paths, so the same file has to have the same one from every folder.
            let whole = system.identity(file);
            paths.push(escaped(if whole.is_empty() { file } else { &whole }));
        }
        let paths = paths.join(" ");
        if made.is_empty() {
            made.push("-".into());
        }
        let rules: Vec<String> = made
            .iter()
            .map(|to| format!("{}: {paths}\n", escaped(to)))
            .collect();
        add(path, rules.concat().into_bytes());
    }
    for (path, bytes) in files {
        if !system.write(&path, &bytes) {
            return Err(Loss::File(path));
        }
    }
    system.print(&printed);
    Ok(())
}

/// A path in a rule for `make`, which gives some signs a meaning.
fn escaped(path: &str) -> String {
    let path = path.replace('$', "$$");
    path.replace(' ', "\\ ").replace('#', "\\#")
}

/// Gives the first candidate that is a file, and says of the ones before it that they do not exist.
fn fetch(session: &mut Session, m: &Missing, system: &mut dyn System) {
    for c in m.candidates.iter() {
        let is_input = c.as_str() == args::INPUT;
        let read = if is_input {
            system.read_input()
        } else {
            system.read(c)
        };
        match read {
            Some(bytes) => {
                let identity = if is_input {
                    c.to_string()
                } else {
                    system.identity(c)
                };
                session.provide(c, &identity, &String::from_utf8_lossy(&bytes));
                return;
            }
            None => session.provide_absent(c),
        }
    }
}

/// Prints the messages. Returns whether something is not supported yet.
fn report(look: Look, answer: &Answer, system: &mut dyn System) -> bool {
    let mut is_unsupported = false;
    for m in answer.messages.iter() {
        is_unsupported |= m.code.as_str() == Code::UNSUPPORTED.to_string();
        look.print(&m.page, &m.rows, system);
    }
    is_unsupported
}

fn run_main(args: &Args, answer: &Answer, look: Look, system: &mut dyn System) -> u8 {
    let Some(mut p) = answer.outputs.first().and_then(|o| o.program.clone()) else {
        return FAILED;
    };
    let name = args
        .request
        .entries
        .first()
        .map_or("main", |e| e.name.as_str());
    let mut host = interp::Host::new();
    give_arguments(args, name, &p, &mut host);
    match p.specialize(&host) {
        Ok(Some(special)) => p = special,
        Ok(None) => {}
        Err(f) => return stopped(&p, &f, system),
    }
    let program = match p.prepare() {
        Ok(p) => p,
        Err(f) => return stopped(&p, &f, system),
    };
    let Some(entry) = program.entry(name) else {
        let what = format!("there is no function '{name}' to start");
        look.error(38000, &what, system);
        return FAILED;
    };
    let mut meter = slag::base::Meter::unlimited();
    let options = interp::Options::default();
    match interp::dispatch(&program, entry, [1; 3], &mut host, &options, &mut meter) {
        Ok(report) => {
            system.print(report.text.as_bytes());
            DONE
        }
        Err(f) => stopped(&p, &f, system),
    }
}

/// Sets the parameters of a `main` that has them as in C: their number, and a pointer to the texts. The first is the name of the file.
fn give_arguments(args: &Args, name: &str, p: &Runnable, host: &mut interp::Host) {
    let Some(file) = args.request.modules.first().and_then(|m| m.files.first()) else {
        return;
    };
    let entry = p
        .module
        .entries
        .iter()
        .find(|(_, e)| p.names.get(e.name) == name);
    let Some((_, entry)) = entry else { return };
    let mut text = Vec::from(file.as_bytes());
    text.push(0);
    for param in entry.params.iter() {
        let ir::EntryParam::Uniform(g) = *param else {
            continue;
        };
        match p.module.types.get(p.module.globals[g].ty) {
            ir::Type::Scalar(ir::Scalar::I32) => host.set(g, 0, &1i32.to_le_bytes()),
            ir::Type::Ptr { .. } => {
                let text = host.add_buffer(&text);
                let texts = host.add_buffer(&host.address(text).to_le_bytes());
                let at = host.address(texts);
                host.set(g, 0, &at.to_le_bytes());
            }
            _ => {}
        }
    }
}

/// Reports why a run ended early.
fn stopped(p: &Runnable, f: &interp::Fault, system: &mut dyn System) -> u8 {
    let messages = p.explain(f);
    for m in messages.iter() {
        system.print_error(&m.page);
    }
    let unsupported = Code::UNSUPPORTED.to_string();
    match messages.iter().any(|m| m.code.as_str() == unsupported) {
        true => UNSUPPORTED,
        false => FAILED,
    }
}
