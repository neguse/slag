//! `slagc`, the command line compiler.
//!
//! It takes the options of `slangc`. It reads the files that the session asks for, which the library never does itself.
//! Everything that it needs from its surroundings goes through [`System`], so that tests can run it where there are no files.
#![forbid(unsafe_code)]

mod args;
mod foreign;
mod job;
mod names;
mod target;

use args::{Action, Args, Bad};
use slag::base::diag::render_rows;
use slag::base::{Code, Diag, Names, Shared, Sources, Span, Text};
use slag::emit::dxil;
use slag::emit::spirv::{TextOptions, disassemble};
use slag::{Answer, Missing, Runnable, Session, Status, interp, ir};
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
}

/// Everything went well.
const DONE: u8 = 0;
/// The command line is wrong, or a program that was run ended early.
const FAILED: u8 = 1;
/// The program has mistakes.
const REJECTED: u8 = 2;
/// Something in the program or on the command line is not implemented yet.
const UNSUPPORTED: u8 = 77;
/// slag has a defect.
pub const BROKEN: u8 = 101;

macro_rules! complain {
    ($system:expr, $($text:tt)*) => {
        $system.print_error(&(format!($($text)*) + "\n"))
    };
}

/// A mistake on the command line, in the form that programs read.
fn row(d: Diag) -> Text {
    let mut out = Text::new();
    render_rows(&d, &Sources::default(), &mut out);
    out
}
/// Says that an option should not be used any more. That counts even when the command line has a mistake elsewhere.
fn warn_about_options(words: &[String], rows: bool, system: &mut dyn System) {
    if !words.iter().any(|w| w == args::OLD_PACKING) {
        return;
    }
    let what = format!(
        "'{}' numbers the bits from the top, unlike MSVC; write '-bitfield-packing-rules legacy-msb-first-msvc' for that, or 'msvc' for the order of MSVC",
        args::OLD_PACKING
    );
    warn(134, &what, rows, system);
}

/// Says that something on the command line looks like a mistake.
fn warn(code: u32, what: &str, rows: bool, system: &mut dyn System) {
    match rows {
        true => system.print_error(&row(Diag::warning(code, Span::NONE, what))),
        false => complain!(system, "warning[{}]: {what}", Code::upstream(code)),
    }
}

/// Follows a command line, which does not have the name of the program. Gives the exit code.
pub fn run(words: &[String], system: &mut dyn System) -> u8 {
    // The option counts even behind a mistake, where nobody has read it.
    let rows = words.iter().any(|w| w == args::ROWS);
    warn_about_options(words, rows, system);
    let mut args = match args::parse(words) {
        Ok(a) => a,
        Err(Bad::Wrong(code, what)) => {
            match rows {
                true => system.print_error(&row(Diag::error(code, Span::NONE, what))),
                false => complain!(system, "error[{}]: {what}", Code::upstream(code)),
            }
            return FAILED;
        }
        Err(Bad::Unsupported(what)) => {
            complain!(
                system,
                "error[{}]: {what} is not supported yet",
                Code::UNSUPPORTED
            );
            return UNSUPPORTED;
        }
    };
    for (code, what) in &args.warnings {
        warn(*code, what, rows, system);
    }
    let job = match &args.action {
        Action::RunJob(path) => match read_job(path, system) {
            Ok(j) => Some(j),
            Err(f) => return job_failed(&f, system),
        },
        _ => None,
    };
    if let Some(j) = &job {
        j.complete(&mut args.request);
    }
    let args = &args;
    let mut session = Session::new();
    let answer = loop {
        let a = session.compile(&args.request);
        match a.status {
            Status::NeedSource => {
                for m in a.missing.iter() {
                    fetch(&mut session, m, system);
                }
            }
            Status::Paused => {}
            _ => break a,
        }
    };
    let is_unsupported = report(args, &answer, system);
    // What fails for one target is no reason to keep the code for another from the user.
    if args.action == Action::Write
        && let Err(path) = write(args, &answer, system)
    {
        complain!(
            system,
            "error[{}]: cannot write '{path}'",
            Code::upstream(4)
        );
        return FAILED;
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
        Action::Write => DONE,
        Action::RunMain => run_main(args, &answer, system),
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
                (Err(f), _) => job_failed(&f, system),
            }
        }
    }
}

fn read_job(path: &str, system: &mut dyn System) -> Result<job::Job, job::Failure> {
    let text = system.read(path).and_then(|b| String::from_utf8(b).ok());
    let text = text.ok_or(job::Failure::Wrong(format!("cannot read '{path}'")))?;
    job::Job::read(&text)
}

fn job_failed(f: &job::Failure, system: &mut dyn System) -> u8 {
    match f {
        job::Failure::Unsupported(what) => {
            complain!(
                system,
                "error[{}]: {what} is not supported yet",
                Code::UNSUPPORTED
            );
            UNSUPPORTED
        }
        job::Failure::Wrong(what) => {
            complain!(system, "error: {what}");
            FAILED
        }
        job::Failure::Fault(_) => FAILED,
    }
}

/// Writes the code for all targets into the files of the command line, or prints it.
///
/// Gives the name of a file that could not be written.
fn write<'a>(args: &'a Args, answer: &Answer, system: &mut dyn System) -> Result<(), &'a str> {
    let mut to_file = |path: &'a str, bytes: &[u8]| match system.write(path, bytes) {
        true => Ok(()),
        false => Err(path),
    };
    let mut printed = Vec::new();
    for (t, o) in args.targets.iter().zip(&answer.outputs) {
        for (i, code) in o.code.iter().enumerate() {
            let bytes = match code {
                slag::Code::Spirv(words) if t.form == Form::Assembly => {
                    let options = TextOptions {
                        sections: true,
                        ..TextOptions::default()
                    };
                    let text = disassemble(words, options);
                    text.unwrap_or_else(|why| why).as_bytes().to_vec()
                }
                slag::Code::Dxil(bytes) if t.form == Form::Assembly => {
                    let bitcode = dxil::container::bitcode(bytes).unwrap_or_default();
                    let text = match dxil::read(bitcode) {
                        Ok(module) => dxil::print(&module),
                        Err(why) => slag::base::text!("{why:?}"),
                    };
                    text.as_bytes().to_vec()
                }
                _ => code.bytes().to_vec(),
            };
            match t.outputs.get(i) {
                Some(path) => to_file(path, &bytes)?,
                None => printed.extend(bytes),
            }
        }
    }
    let found = answer.outputs.iter().find_map(|o| o.reflection.as_ref());
    if let (Some(path), Some(r)) = (&args.reflection, found) {
        let json = r.json().ok_or(path.as_str())?;
        to_file(path, json.as_bytes())?;
    }
    system.print(&printed);
    Ok(())
}

/// Gives the first candidate that is a file, and says of the ones before it that they do not exist.
fn fetch(session: &mut Session, m: &Missing, system: &mut dyn System) {
    for c in m.candidates.iter() {
        match system.read(c) {
            Some(bytes) => {
                session.provide(c, &system.identity(c), &String::from_utf8_lossy(&bytes));
                return;
            }
            None => session.provide_absent(c),
        }
    }
}

/// Prints the messages. Returns whether something is not supported yet.
fn report(args: &Args, answer: &Answer, system: &mut dyn System) -> bool {
    let mut is_unsupported = false;
    for m in answer.messages.iter() {
        is_unsupported |= m.code.as_str() == Code::UNSUPPORTED.to_string();
        system.print_error(if args.rows { &m.rows } else { &m.page });
    }
    is_unsupported
}

fn run_main(args: &Args, answer: &Answer, system: &mut dyn System) -> u8 {
    let Some(mut p) = answer.outputs.first().and_then(|o| o.program.clone()) else {
        return FAILED;
    };
    let name = args
        .request
        .entries
        .first()
        .map_or("main", |e| e.name.as_str());
    let mut host = interp::Host::new();
    give_arguments(args, name, &mut p, &mut host);
    if let Some(special) = p.specialize(&host) {
        p = special;
    }
    let program = match p.prepare() {
        Ok(p) => p,
        Err(f) => return stopped(&p, &f, system),
    };
    let Some(entry) = program.entry(name) else {
        complain!(
            system,
            "error[{}]: there is no function '{name}' to start",
            Code::upstream(38000)
        );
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
fn give_arguments(args: &Args, name: &str, p: &mut Runnable, host: &mut interp::Host) {
    let Some(file) = args.request.modules.first().and_then(|m| m.files.first()) else {
        return;
    };
    let entry = p
        .module
        .entries
        .iter()
        .find(|(_, e)| p.names.get(e.name) == name);
    let Some((_, entry)) = entry else { return };
    let mut names = Names::clone(&p.names);
    let text = names.add(file);
    p.names = Shared::new(names);
    for param in entry.params.iter() {
        let ir::EntryParam::Uniform(g) = *param else {
            continue;
        };
        match p.module.types.get(p.module.globals[g].ty) {
            ir::Type::Scalar(ir::Scalar::I32) => host.set(g, 0, &1i32.to_le_bytes()),
            ir::Type::Ptr { .. } => {
                let texts = host.add_buffer(&(text.0 as u64).to_le_bytes());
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
