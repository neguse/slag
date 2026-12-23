//! What a bundle keeps and what it finds.

use slag_cli::System;
use slag_device::{Bundle, Digests, Recorder};
use std::collections::BTreeMap;

/// Files in memory. Two paths may lead to the same one.
#[derive(Default)]
struct Files {
    kept: BTreeMap<&'static str, &'static str>,
    written: BTreeMap<String, Vec<u8>>,
}

impl System for Files {
    fn read(&mut self, path: &str) -> Option<Vec<u8>> {
        let path = path.trim_start_matches("./");
        self.kept.get(path).map(|t| t.as_bytes().to_vec())
    }
    fn identity(&mut self, path: &str) -> String {
        format!("/home/somebody/{}", path.trim_start_matches("./"))
    }
    fn write(&mut self, path: &str, bytes: &[u8]) -> bool {
        self.written.insert(path.into(), bytes.into());
        true
    }
    fn print(&mut self, _: &[u8]) {}
    fn print_error(&mut self, _: &str) {}
}

fn record(line: &str, files: &[(&'static str, &'static str)]) -> (Bundle, Digests) {
    let args: Vec<String> = line.split(' ').map(String::from).collect();
    let mut recorder = Recorder::new(Files {
        kept: files.iter().copied().collect(),
        ..Files::default()
    });
    let wanted = recorder.run(&args);
    let mut bundle = Bundle::default();
    bundle.add(args, recorder.reads, wanted.clone());
    (bundle, wanted)
}

const MAIN: &str = r#"import scale; void main() { printf("%g\n", scaled(1.5)); }"#;
const SCALE: &str = "module scale; public float scaled(float x) { return x * 2; }";
const FILES: &[(&str, &str)] = &[("main.slang", MAIN), ("scale.slang", SCALE)];

#[test]
fn a_bundle_repeats_what_was_recorded() {
    let (bundle, wanted) = record("main.slang -run-main", FILES);
    assert_eq!(wanted.exit, 0);
    let again = Bundle::read(&bundle.write()).unwrap();
    assert_eq!(again, bundle);
    assert_eq!(again.differences(0), [""; 0]);
    assert_eq!(again.show(0).0, b"3\n");
}

#[test]
fn a_bundle_does_not_say_where_the_files_were() {
    let (bundle, _) = record("main.slang -run-main", FILES);
    let text = String::from_utf8_lossy(&bundle.write()).into_owned();
    assert!(text.contains("scale.slang"));
    assert!(!text.contains("somebody"));
}

#[test]
fn every_kind_of_difference_is_found() {
    let (mut bundle, _) = record(
        "main.slang -target spirv -entry main -stage compute -o a.spv",
        FILES,
    );
    assert_eq!(bundle.cases[0].wanted.files.len(), 1);
    let kept = bundle.clone();
    bundle.contents[0] = MAIN.replace("1.5", "2.5").into_bytes();
    assert_eq!(bundle.differences(0), ["the files differ"]);
    let mut bundle = kept;
    bundle.contents[0] = MAIN.replace("scaled", "scale").into_bytes();
    let found = bundle.differences(0);
    assert_eq!(found[0], "the exit code is 2 instead of 0");
    assert_eq!(found[1..], ["the messages differ", "the files differ"]);
    bundle.contents[0] = MAIN.replace("import scale", "import other").into_bytes();
    assert_eq!(bundle.differences(0)[0], "it asks for 'other.slang'");
}

#[test]
fn damaged_bytes_are_no_bundle() {
    let bytes = record("main.slang -run-main", FILES).0.write();
    for n in 0..bytes.len() {
        assert_eq!(Bundle::read(&bytes[..n]), None);
    }
    assert_eq!(Bundle::read(&[&bytes[..], b"x"].concat()), None);
}

#[test]
fn equal_files_and_equal_cases_are_kept_once() {
    let (mut bundle, _) = record("main.slang -run-main", FILES);
    bundle.append(record("main.slang -run-main", FILES).0);
    bundle.append(record("main.slang -target wgsl", FILES).0);
    bundle.tidy();
    assert_eq!((bundle.cases.len(), bundle.contents.len()), (2, 2));
    assert_eq!(bundle.differences(0), [""; 0]);
    assert_eq!(bundle.differences(1), [""; 0]);
}
