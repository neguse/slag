//! Rules about the sources of this repository that no compiler checks.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// `slag` and every crate that it is made of.
fn embedded() -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let mut open = vec!["slag".to_string()];
    while let Some(name) = open.pop() {
        let manifest = read(&root().join("crates").join(&name).join("Cargo.toml"));
        let own = manifest.split("\n[dependencies]\n").nth(1).unwrap_or("");
        let own = own.split("\n[").next().unwrap_or("");
        let names = own.lines().filter_map(|l| l.split_once(" = "));
        if found.insert(name) {
            open.extend(names.map(|(n, _)| n.to_string()));
        }
    }
    found
}

/// All files of a folder and of those inside it whose name ends like this.
fn files(folder: &Path, ending: &str, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files(&path, ending, found);
        } else if path.extension().is_some_and(|e| e == ending) {
            found.push(path);
        }
    }
}

/// Whoever embeds the compiler gets nothing from others with it.
#[test]
fn nothing_comes_from_outside() {
    let lock = read(&root().join("Cargo.lock"));
    let outside: Vec<&str> = lock.lines().filter(|l| l.starts_with("source")).collect();
    assert!(outside.is_empty(), "{outside:?}");
}

/// Without these lines the compilers would let pass what the crates must not use.
#[test]
fn embedded_crates_refuse_what_they_must_not_use() {
    let crates = embedded();
    assert!(crates.len() > 10, "{crates:?}");
    for name in crates {
        let text = read(&root().join("crates").join(&name).join("src/lib.rs"));
        let mut lines = vec!["#![no_std]", "#![forbid(unsafe_code)]"];
        if name != "slag-base" {
            lines.push("#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]");
        }
        for line in lines {
            assert!(text.lines().any(|l| l == line), "{name} lacks {line}");
        }
    }
}

/// The same input has to give the same bytes in every run, so nobody may write an address.
#[test]
fn embedded_crates_write_no_addresses() {
    let mut sources = Vec::new();
    for name in embedded() {
        files(
            &root().join("crates").join(name).join("src"),
            "rs",
            &mut sources,
        );
    }
    for path in sources {
        let text = read(&path);
        for (n, line) in text.lines().enumerate() {
            let is_address = line.contains(":p}") || line.contains(":#p}");
            assert!(!is_address, "{}:{}: {line}", path.display(), n + 1);
        }
    }
}

/// GitHub reads such a file as a list of Python packages, and reports a failure after every push.
#[test]
fn no_text_is_named_like_a_list_of_packages() {
    let mut texts = Vec::new();
    for folder in ["conformance", "crates", "docs", "tools"] {
        files(&root().join(folder), "txt", &mut texts);
    }
    assert!(texts.len() > 100, "{texts:?}");
    texts.retain(|p| {
        p.file_name()
            .unwrap()
            .to_string_lossy()
            .contains("requirements")
    });
    assert!(texts.is_empty(), "{texts:?}");
}
