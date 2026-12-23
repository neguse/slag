//! Modules in SPIR-V, made from the text form of the IR.
//!
//! `SLAG_SPIRV_VAL` names the program `spirv-val`, which then checks every module.
//! `SLAG_UPDATE` writes the expected texts anew.

use slag_base::{Diags, Names};
use slag_emit::spirv::{Options, TextOptions, assemble, disassemble, emit};
use slag_ir::{EntryId, Lang, Module, Platform, Target, parse, verify};
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

/// Every version that changes what is written, with the environment that brought it.
const VERSIONS: [((u8, u8), &str); 4] = [
    ((1, 0), "vulkan1.0"),
    ((1, 3), "vulkan1.1"),
    ((1, 5), "vulkan1.2"),
    ((1, 6), "vulkan1.3"),
];

/// The modules whose whole text is compared. Those that go through long lists of instructions are left to the validator.
const TEXTS: [&str; 8] = [
    "bindless",
    "buffers",
    "compute_derivatives",
    "control",
    "fragment",
    "triangle",
    "two_entries",
    "vertex",
];

fn folder() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/spirv/ir")
}

/// The names and texts of all modules, in the order of their names.
fn sources() -> Vec<(String, String)> {
    let mut out: Vec<_> = std::fs::read_dir(folder())
        .unwrap()
        .map(|f| f.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "ir"))
        .map(|p| {
            let name = p.file_stem().unwrap().to_str().unwrap().to_string();
            (name, std::fs::read_to_string(p).unwrap())
        })
        .collect();
    out.sort();
    out
}

/// The first version in which a module can be written, from its comment `// needs 1.3`.
fn first_version(source: &str) -> (u8, u8) {
    let line = source.lines().find_map(|l| l.strip_prefix("// needs "));
    line.and_then(|l| l.split_once('.'))
        .map_or((1, 0), |(a, b)| (a.parse().unwrap(), b.parse().unwrap()))
}

/// The binary, or the diagnostics as text.
fn compile(source: &str, version: (u8, u8)) -> Result<Vec<u32>, String> {
    let mut names = Names::new();
    let m: Module<Target> = parse(source, &mut names).unwrap();
    let problems = verify(&m, &names);
    assert!(problems.is_empty(), "{problems:#?}");
    let mut platform = Platform::new(Lang::Spirv);
    platform.version = version;
    let entries: Vec<EntryId> = m.entries.ids().collect();
    let mut diags = Diags::new();
    let options = Options::default();
    match emit(&m, &platform, &entries, &options, &names, &mut diags) {
        Some(words) => Ok(words.to_vec()),
        None => Err(diags
            .iter()
            .map(|d| format!("{}: {}\n", d.code, d.message))
            .collect()),
    }
}

fn text(words: &[u32]) -> String {
    disassemble(words, TextOptions::default())
        .unwrap()
        .to_string()
}

#[test]
fn modules_have_the_expected_text() {
    for (name, source) in sources() {
        if !TEXTS.contains(&name.as_str()) {
            continue;
        }
        let got = text(&compile(&source, (1, 5)).unwrap());
        let path = folder().join(format!("{name}.spvasm"));
        if std::env::var_os("SLAG_UPDATE").is_some() {
            std::fs::write(&path, &got).unwrap();
        }
        let want = std::fs::read_to_string(&path).unwrap();
        let first = got.lines().zip(want.lines()).find(|(a, b)| a != b);
        assert!(got == want, "{name} differs: {first:?}");
    }
}

#[test]
fn every_version_is_respected() {
    let raw = TextOptions {
        friendly_names: false,
        header: false,
    };
    for (name, source) in sources() {
        for (version, _) in VERSIONS {
            let result = compile(&source, version);
            if version < first_version(&source) {
                let e = result.unwrap_err();
                assert!(e.starts_with("E41013: "), "{name}: {e}");
                continue;
            }
            let words = result.unwrap_or_else(|e| panic!("{name} {version:?}: {e}"));
            let given = ((words[1] >> 16) as u8, (words[1] >> 8) as u8);
            assert!(given <= version, "{name} has the version {given:?}");
            assert_eq!(words, compile(&source, version).unwrap(), "{name}");
            // The text holds everything, so the instructions are well formed.
            let again = assemble(&disassemble(&words, raw).unwrap(), given).unwrap();
            assert!(again[5..] == words[5..], "{name} {version:?}");
        }
    }
}

#[test]
fn spirv_val_accepts_every_module() {
    let Some(program) = std::env::var_os("SLAG_SPIRV_VAL") else {
        println!("skipped: SLAG_SPIRV_VAL does not name the validator");
        return;
    };
    let mut bad = String::new();
    for (name, source) in sources() {
        for (version, environment) in VERSIONS {
            if version < first_version(&source) {
                continue;
            }
            let words = compile(&source, version).unwrap();
            let mut child = Command::new(&program)
                .args(["--scalar-block-layout", "--target-env", environment, "-"])
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .unwrap();
            let bytes: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
            child.stdin.take().unwrap().write_all(&bytes).unwrap();
            let out = child.wait_with_output().unwrap();
            if !out.status.success() {
                let why = String::from_utf8_lossy(&out.stderr);
                bad += &format!("{name} for {environment}: {why}");
            }
        }
    }
    assert!(bad.is_empty(), "{bad}");
}
