//! What the tests of whole programs share.
#![allow(dead_code)]

use slag::base::{List, Meter, Text};
use slag::ir::Rules;
use slag::{Answer, EntryRequest, ModuleRequest, Request, Session, Status, Target};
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

/// The numbers of all messages, in the order in which they are shown.
pub fn codes(a: &Answer) -> Vec<&str> {
    a.messages.iter().map(|m| m.code.as_str()).collect()
}

/// All messages as people see them.
pub fn pages(a: &Answer) -> String {
    a.messages.iter().map(|m| format!("{}\n", m.page)).collect()
}

/// What `main` prints.
pub fn run(a: &Answer) -> String {
    assert_eq!(a.status, Status::Ok, "{}", pages(a));
    let p = a.outputs[0]
        .program
        .as_ref()
        .expect("a program was asked for");
    let mut host = slag::interp::Host::new();
    let special = p.specialize(&host);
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
