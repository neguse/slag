//! What the tests of whole programs share.
#![allow(dead_code)]

use slag::base::{List, Meter, Name, Names, Text};
use slag::ir::Rules;
use slag::{Answer, EntryRequest, Limits, ModuleRequest, Request, Session, Status, Target};
use std::path::{Path, PathBuf};

pub fn text(s: &str) -> Text {
    Text::from(s)
}

/// A request for one file that is checked, and that the interpreter can run when it has a function `main`.
pub fn request(file: &str) -> Request {
    let mut r = Request::default();
    r.modules.push(ModuleRequest {
        files: List::from([text(file)]),
        ..ModuleRequest::default()
    });
    r.targets.push(Target::None);
    r
}

pub fn request_to_run(file: &str) -> Request {
    let mut r = request(file);
    r.entries.push(EntryRequest {
        module: 0,
        name: text("main"),
        stage: Some(slag::ir::Stage::Compute),
        arguments: List::new(),
    });
    r.targets = List::from([Target::Interpreter(slag::CodeTarget::interpreter(
        Rules::Scalar,
    ))]);
    r
}

pub fn session(files: &[(impl AsRef<str>, impl AsRef<str>)]) -> Session {
    let mut s = Session::new();
    for (path, content) in files {
        s.provide(path.as_ref(), "", content.as_ref());
    }
    s
}

/// The names and texts of a test with one file, `main`, and of the modules that it imports. These are in a folder with the name of the test.
pub fn sources(main: &Path) -> Vec<(String, String)> {
    let modules = std::fs::read_dir(main.with_extension(""));
    let modules = modules
        .into_iter()
        .flatten()
        .map(|entry| entry.unwrap().path());
    let files = std::iter::once(main.to_path_buf()).chain(modules);
    let read = |p: PathBuf| {
        let name = p.file_name().unwrap().to_str().unwrap().into();
        (name, std::fs::read_to_string(&p).unwrap())
    };
    files.map(read).collect()
}

/// Runs `check` for each program in a folder of tests, with its files and a request for it.
///
/// `request` gets the name of the main file and its text.
pub fn for_all(
    folder: &str,
    request: impl Fn(&str, &str) -> Request,
    mut check: impl FnMut(&[(String, String)], &Request),
) {
    let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let files = std::fs::read_dir(tests.join(folder)).unwrap();
    let mut mains: Vec<_> = files.map(|f| f.unwrap().path()).collect();
    mains.retain(|p| p.extension().is_some_and(|e| e == "slang"));
    mains.sort();
    for main in mains {
        let files = sources(&main);
        let (file, source) = &files[0];
        check(&files, &request(file, source));
    }
}

/// Sends a request again until it is finished. Gives the last answer, and how many calls it took.
pub fn in_pieces(s: &mut Session, request: &Request, work: u64) -> (Answer, usize) {
    let mut request = request.clone();
    request.limits = Limits {
        work_per_call: Some(work),
        ..Limits::default()
    };
    for calls in 1..100_000 {
        let a = s.compile(&request);
        if a.status != Status::Paused {
            return (a, calls);
        }
    }
    panic!("the request does not come to an end");
}

/// The smallest number that is enough, when every larger one is.
pub fn least(mut is_enough: impl FnMut(u64) -> bool) -> u64 {
    let mut high = 1024;
    while !is_enough(high) {
        high *= 2;
    }
    let mut low = 0;
    while low + 1 < high {
        let middle = (low + high) / 2;
        match is_enough(middle) {
            true => high = middle,
            false => low = middle,
        }
    }
    high
}

/// The numbers of all messages, in the order in which they are shown.
pub fn codes(a: &Answer) -> Vec<&str> {
    a.messages.iter().map(|m| m.code.as_str()).collect()
}

/// All messages as people see them.
pub fn pages(a: &Answer) -> String {
    a.messages.iter().map(|m| format!("{}\n", m.page)).collect()
}

/// Everything in an answer that a host can see, except for numbers of the session.
pub fn whole(a: &Answer) -> String {
    let mut out = format!("{:?}\n{:?}\n{:?}\n", a.status, a.files, a.reads);
    out += &pages(a);
    for o in &a.outputs {
        out += &format!("{:?} {}\n", o.status, o.is_blank);
        for c in o.code.iter().chain(o.descriptions.iter()) {
            out += &String::from_utf8_lossy(&c.bytes());
        }
        if let Some(p) = &o.program {
            out += &slag::ir::print(&p.module, &p.names);
        }
        if let Some(r) = &o.reflection {
            out += &named(&format!("{:?}\n", r.reflection), &r.names);
        }
    }
    out
}

/// Puts names in the place of their numbers, which depend on what the session has read before.
fn named(text: &str, names: &Names) -> String {
    let mut parts = text.split("Name#");
    let mut out = String::from(parts.next().unwrap_or_default());
    for part in parts {
        let end = part.find(|c: char| !c.is_ascii_digit());
        let (number, rest) = part.split_at(end.unwrap_or(part.len()));
        out += names.get(Name(number.parse().unwrap()));
        out += rest;
    }
    out
}

/// Shows the first line in which two answers differ.
pub fn assert_same(a: &Answer, b: &Answer, what: &str) {
    let (a, b) = (whole(a), whole(b));
    if a == b {
        return;
    }
    let mut lines = a.lines().zip(b.lines());
    match lines.find(|(a, b)| a != b) {
        Some((a, b)) => panic!("{what}: `{a}` instead of `{b}`"),
        None => panic!("{what}: one answer goes on where the other one ends"),
    }
}

/// What `main` prints.
pub fn run(a: &Answer) -> String {
    assert_eq!(a.status, Status::Ok, "{}", pages(a));
    let p = a.outputs[0]
        .program
        .as_ref()
        .expect("a program was asked for");
    let mut host = slag::interp::Host::new();
    let special = p.specialize(&host).unwrap();
    let p = special.as_ref().unwrap_or(p);
    let program = slag::interp::Program::new(&p.module, &p.names)
        .unwrap_or_else(|f| panic!("{:?}", p.explain(&f)));
    let report = slag::interp::dispatch(
        &program,
        slag::ir::EntryId(0),
        [1, 1, 1],
        &mut host,
        &slag::interp::Options::default(),
        &mut Meter::unlimited(),
    )
    .unwrap_or_else(|f| panic!("{:?}", p.explain(&f)));
    report.text.as_str().into()
}

/// Checks and runs a program that has only one file.
pub fn run_source(source: &str) -> String {
    let answer = session(&[("test.slang", source)]).compile(&request_to_run("test.slang"));
    run(&answer)
}
