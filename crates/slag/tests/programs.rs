//! Runs whole programs and compares what they print with what upstream makes them print.

mod common;

use std::path::Path;

fn folder() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/programs")
}

/// The files of a program. The ending of the first one says the language.
fn sources(name: &str) -> Vec<(String, String)> {
    let main = folder().join(name);
    let other = ["hlsl", "glsl"].map(|e| main.with_extension(e));
    let other = other.into_iter().find(|p| p.exists());
    common::sources(&other.unwrap_or(main.with_extension("slang")))
}

fn request(main: &str) -> slag::Request {
    slag::Request {
        complete: true,
        experimental: true,
        ..common::request_to_run(main)
    }
}

fn check(name: &str) {
    let sources = sources(name);
    let answer = common::session(&sources).compile(&request(&sources[0].0));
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

programs! { address_numbers arrays atomics bitfields bits calls choices classes classes_generic classes_made constant_parameters constraints control coop_vectors coop_vectors_in_memory default_values dialect dynamic_objects enums errors errors_dynamic extensions from_zero functions functions_as_values generics glsl_language glsl_operators gradients_custom gradients_dynamic gradients_forward gradients_generic gradients_host gradients_library gradients_linking gradients_only_back gradients_packs gradients_pointers gradients_reverse gradients_shapes gradients_twice gradients_types interface_arguments interface_combinations interface_values interfaces lambdas late_lengths library_functional library_glsl library_numerics linking lists members_of_members named_instructions names numbers operators optional_constraints optional_from_list optionals overloads_of_members pack_ends packs places pointers recursion replaced_defaults results sizes small_floats structs thrown_address tuple_values tuples types unsigned_words vectors vectors_generic }

/// The specification lets programs use every word of the language for something else. Upstream converts to the type here.
#[test]
fn functions_can_have_the_name_of_a_type() {
    let printed = common::run_source(
        "float half(float x) { return x / 2; }
        float half(int x) { return x / 4.0; }
        void main() { half h = 3; printf(\"%f %f %f\\n\", half(3.0), half(3), float(h)); }",
    );
    assert_eq!(printed, "1.500000 0.750000 3.000000\n");
}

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
        let whole = sources(name);
        let main = &whole[0].0;
        let counts = whole.iter().map(|(_, text)| text.lines().count());
        let all = counts.enumerate();
        let places = all.flat_map(|(file, n)| (1..n).step_by(7).map(move |line| (file, line)));
        for (broken, left_out) in places {
            let mut sources = whole.clone();
            let lines = whole[broken].1.lines().enumerate();
            let rest = lines.filter(|(i, _)| *i != left_out);
            sources[broken].1 = rest.map(|(_, l)| format!("{l}\n")).collect();
            let mut session = common::session(&sources);
            let answer = session.compile(&request(main));
            let failed = answer.status == slag::Status::Failed;
            assert!(
                answer.status == slag::Status::Ok || failed,
                "{name}, {}, line {left_out}",
                whole[broken].0
            );
            assert_eq!(failed, answer.outputs[0].program.is_none());
        }
    }
}
