//! Runs whole programs and compares what they print with what upstream makes them print.

mod common;

use std::path::Path;

fn folder() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/programs")
}

fn check(name: &str) {
    let read = |ext: &str| std::fs::read_to_string(folder().join(name).with_extension(ext));
    let printed = common::run_source(&read("slang").unwrap());
    assert_eq!(printed, read("txt").unwrap());
}

macro_rules! programs {
    ($($name:ident)*) => {
        $(
            #[test]
            fn $name() {
                check(stringify!($name));
            }
        )*
        const ALL: &[&str] = &[$(stringify!($name)),*];
    };
}

programs! { bits calls constraints control enums extensions generics numbers optionals structs vectors }

#[test]
fn every_program_in_the_folder_has_a_test() {
    let mut found: Vec<String> = std::fs::read_dir(folder())
        .unwrap()
        .map(|f| f.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "slang"))
        .map(|p| p.file_stem().unwrap().to_str().unwrap().into())
        .collect();
    found.sort();
    assert_eq!(found, ALL);
}

/// A program in which a line is missing has mistakes that nobody chose, and must lead to messages instead of a crash.
#[test]
fn broken_programs_are_reported() {
    for name in ALL {
        let whole = std::fs::read_to_string(folder().join(name).with_extension("slang")).unwrap();
        let lines: Vec<&str> = whole.lines().collect();
        for left_out in (1..lines.len()).step_by(7) {
            let rest = lines.iter().enumerate().filter(|(i, _)| *i != left_out);
            let source: String = rest.map(|(_, l)| format!("{l}\n")).collect();
            let mut session = common::session(&[("test.slang", &source)]);
            let answer = session.compile(&common::request_to_run("test.slang"));
            let failed = answer.status == slag::Status::Failed;
            assert!(
                answer.status == slag::Status::Ok || failed,
                "{name}, line {left_out}"
            );
            assert_eq!(failed, answer.outputs[0].program.is_none());
        }
    }
}
