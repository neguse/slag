//! `slagc`, the command line compiler.
//!
//! It takes the options of `slangc`. It reads the files that the session asks for, which the library never does itself.

mod args;
mod job;
mod target;

use args::{Action, Args, Bad};
use slag::base::{Code, Names, Shared};
use slag::emit::spirv::{TextOptions, disassemble};
use slag::{Answer, Missing, Runnable, Session, Status, interp, ir};
use std::io::Write;
use std::process::ExitCode;
use target::Form;

/// Something in the program or on the command line is not implemented yet.
const UNSUPPORTED: u8 = 77;
/// The program has mistakes. A wrong command line ends with 1.
const REJECTED: u8 = 2;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args = match args::parse(&args) {
        Ok(a) => a,
        Err(Bad::Wrong(code, what)) => {
            eprintln!("error[{}]: {what}", Code::upstream(code));
            return ExitCode::FAILURE;
        }
        Err(Bad::Unsupported(what)) => {
            eprintln!("error[{}]: {what} is not supported yet", Code::UNSUPPORTED);
            return ExitCode::from(UNSUPPORTED);
        }
    };
    // The compiler needs more stack than the main thread of some systems has.
    let work = std::thread::Builder::new()
        .stack_size(64 << 20)
        .spawn(move || run(args));
    match work.map(|t| t.join()) {
        Ok(Ok(code)) => code,
        _ => ExitCode::from(101),
    }
}

fn run(mut args: Args) -> ExitCode {
    let job = match &args.action {
        Action::RunJob(path) => match read_job(path) {
            Ok(j) => Some(j),
            Err(f) => return job_failed(&f),
        },
        _ => None,
    };
    if let (Some(j), Some(e)) = (&job, args.request.entries.iter_mut().next()) {
        e.name = j.entry().as_str().into();
    }
    let args = &args;
    let mut session = Session::new();
    let broken = session.library_messages();
    for m in broken.iter() {
        eprint!("{}", m.page);
    }
    if !broken.is_empty() {
        return ExitCode::from(101);
    }
    let answer = loop {
        let a = session.compile(&args.request);
        match a.status {
            Status::NeedSource => {
                for m in a.missing.iter() {
                    fetch(&mut session, m);
                }
            }
            Status::Paused => {}
            _ => break a,
        }
    };
    let is_unsupported = report(args, &answer);
    // What fails for one target is no reason to keep the code for another from the user.
    if args.action == Action::Write
        && let Err(path) = write(args, &answer)
    {
        eprintln!("error[{}]: cannot write '{path}'", Code::upstream(4));
        return ExitCode::FAILURE;
    }
    if is_unsupported {
        return ExitCode::from(UNSUPPORTED);
    }
    if answer.status != Status::Ok {
        return match args.action {
            Action::Write => ExitCode::from(REJECTED),
            _ => ExitCode::FAILURE,
        };
    }
    match &args.action {
        Action::Write => ExitCode::SUCCESS,
        Action::RunMain => run_main(args, &answer),
        Action::RunJob(_) => {
            let (Some(job), Some(output)) = (&job, answer.outputs.first()) else {
                return ExitCode::FAILURE;
            };
            match (job.run(output), &output.program) {
                (Ok(text), _) => {
                    let _ = std::io::stdout().write_all(text.as_bytes());
                    ExitCode::SUCCESS
                }
                (Err(job::Failure::Fault(f)), Some(p)) => stopped(p, &f),
                (Err(f), _) => job_failed(&f),
            }
        }
    }
}

fn read_job(path: &str) -> Result<job::Job, job::Failure> {
    let text = std::fs::read_to_string(path);
    let text = text.map_err(|_| job::Failure::Wrong(format!("cannot read '{path}'")))?;
    job::Job::read(&text)
}

fn job_failed(f: &job::Failure) -> ExitCode {
    match f {
        job::Failure::Unsupported(what) => {
            eprintln!("error[{}]: {what} is not supported yet", Code::UNSUPPORTED);
            ExitCode::from(UNSUPPORTED)
        }
        job::Failure::Wrong(what) => {
            eprintln!("error: {what}");
            ExitCode::FAILURE
        }
        job::Failure::Fault(_) => ExitCode::FAILURE,
    }
}

/// Writes the code for all targets into the files of the command line, or prints it.
///
/// Gives the name of a file that could not be written.
fn write<'a>(args: &'a Args, answer: &Answer) -> Result<(), &'a str> {
    for (t, o) in args.targets.iter().zip(&answer.outputs) {
        for (i, code) in o.code.iter().enumerate() {
            let bytes = match code {
                slag::Code::Spirv(words) if t.form == Form::Assembly => {
                    let text = disassemble(words, TextOptions::default());
                    text.unwrap_or_else(|why| why).as_bytes().to_vec()
                }
                _ => code.bytes().to_vec(),
            };
            match t.outputs.get(i) {
                Some(path) => std::fs::write(path, &bytes).map_err(|_| path.as_str())?,
                None => {
                    let _ = std::io::stdout().write_all(&bytes);
                }
            }
        }
    }
    let found = answer.outputs.iter().find_map(|o| o.reflection.as_ref());
    if let (Some(path), Some(r)) = (&args.reflection, found) {
        let json = r.json().ok_or(path.as_str())?;
        std::fs::write(path, json.as_bytes()).map_err(|_| path.as_str())?;
    }
    Ok(())
}

/// Gives the first candidate that is a file, and says of the ones before it that they do not exist.
fn fetch(session: &mut Session, m: &Missing) {
    for c in m.candidates.iter() {
        match std::fs::read(c.as_str()) {
            Ok(bytes) => {
                // Paths that lead to the same file have the same canonical path.
                let identity = std::fs::canonicalize(c.as_str())
                    .map(|p| p.to_string_lossy().into_owned())
                    .unwrap_or_default();
                session.provide(c, &identity, &String::from_utf8_lossy(&bytes));
                return;
            }
            Err(_) => session.provide_absent(c),
        }
    }
}

/// Prints the messages. Returns whether something is not supported yet.
fn report(args: &Args, answer: &Answer) -> bool {
    let mut err = std::io::stderr().lock();
    let mut is_unsupported = false;
    for m in answer.messages.iter() {
        is_unsupported |= m.code.as_str() == Code::UNSUPPORTED.to_string();
        let _ = err.write_all(if args.rows {
            m.rows.as_bytes()
        } else {
            m.page.as_bytes()
        });
    }
    is_unsupported
}

fn run_main(args: &Args, answer: &Answer) -> ExitCode {
    let Some(mut p) = answer.outputs.first().and_then(|o| o.program.clone()) else {
        return ExitCode::FAILURE;
    };
    let name = args
        .request
        .entries
        .first()
        .map_or("main", |e| e.name.as_str());
    let mut host = interp::Host::new();
    give_arguments(args, name, &mut p, &mut host);
    let program = match interp::Program::new(&p.module, &p.names) {
        Ok(p) => p,
        Err(f) => return stopped(&p, &f),
    };
    let Some(entry) = program.entry(name) else {
        eprintln!(
            "error[{}]: there is no function '{name}' to start",
            Code::upstream(38000)
        );
        return ExitCode::FAILURE;
    };
    let mut meter = slag::base::Meter::unlimited();
    let options = interp::Options::default();
    match interp::dispatch(&program, entry, [1; 3], &mut host, &options, &mut meter) {
        Ok(report) => {
            let _ = std::io::stdout().write_all(report.text.as_bytes());
            ExitCode::SUCCESS
        }
        Err(f) => stopped(&p, &f),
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
fn stopped(p: &Runnable, f: &interp::Fault) -> ExitCode {
    let messages = p.explain(f);
    for m in messages.iter() {
        eprint!("{}", m.page);
    }
    let unsupported = Code::UNSUPPORTED.to_string();
    match messages.iter().any(|m| m.code.as_str() == unsupported) {
        true => ExitCode::from(UNSUPPORTED),
        false => ExitCode::FAILURE,
    }
}
