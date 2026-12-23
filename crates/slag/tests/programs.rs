//! Runs whole programs and compares what they print with what upstream makes them print.

mod common;

use std::path::Path;

fn folder() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/programs")
}

/// The name of a program with its ending, which says the language, and its text.
fn source(name: &str) -> (String, String) {
    let is_hlsl = folder().join(name).with_extension("hlsl").exists();
    let file = format!("{name}.{}", if is_hlsl { "hlsl" } else { "slang" });
    let text = std::fs::read_to_string(folder().join(&file)).unwrap();
    (file, text)
}

fn check(name: &str) {
    let (file, text) = source(name);
    let answer = common::session(&[(&file, &text)]).compile(&common::request_to_run(&file));
    let expected = std::fs::read_to_string(folder().join(name).with_extension("txt")).unwrap();
    assert_eq!(common::run(&answer), expected);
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

programs! { arrays bits calls choices constraints control dialect dynamic_objects enums extensions functions generics interface_arguments interface_combinations interface_values interfaces numbers operators optional_constraints optional_from_list optionals recursion replaced_defaults structs tuples vectors }

#[test]
fn every_program_in_the_folder_has_a_test() {
    let mut found: Vec<String> = std::fs::read_dir(folder())
        .unwrap()
        .map(|f| f.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e != "txt"))
        .map(|p| p.file_stem().unwrap().to_str().unwrap().into())
        .collect();
    found.sort();
    assert_eq!(found, ALL);
}

/// A program in which a line is missing has mistakes that nobody chose, and must lead to messages instead of a crash.
#[test]
fn broken_programs_are_reported() {
    for name in ALL {
        let (file, whole) = source(name);
        let lines: Vec<&str> = whole.lines().collect();
        for left_out in (1..lines.len()).step_by(7) {
            let rest = lines.iter().enumerate().filter(|(i, _)| *i != left_out);
            let source: String = rest.map(|(_, l)| format!("{l}\n")).collect();
            let mut session = common::session(&[(&file, &source)]);
            let answer = session.compile(&common::request_to_run(&file));
            let failed = answer.status == slag::Status::Failed;
            assert!(
                answer.status == slag::Status::Ok || failed,
                "{name}, line {left_out}"
            );
            assert_eq!(failed, answer.outputs[0].program.is_none());
        }
    }
}
