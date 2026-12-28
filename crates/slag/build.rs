//! Gives this version of the checker a name.
//!
//! A host keeps what the checks of modules have found, and another version can find something else in the same text.
//! The number of the version alone would not tell apart what is built between two releases.

use slag_base::digest::Hasher;
use std::path::{Path, PathBuf};
use std::{env, fs};

fn main() {
    let here = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("cargo sets it"));
    let manifest = fs::read_to_string(here.join("Cargo.toml")).expect("cargo has read it");
    // Everything below this crate counts, so nobody has to keep a list of what the checks depend on.
    let below = manifest.lines().filter_map(|l| {
        let (_, path) = l.split_once("path = \"")?;
        Some(here.join(path.split('"').next()?))
    });
    let mut files = Vec::new();
    for folder in below.chain([here.clone()]) {
        for part in ["src", "slang", "build.rs"] {
            let part = folder.join(part);
            if part.exists() {
                println!("cargo::rerun-if-changed={}", part.display());
                collect(&part, &mut files);
            }
        }
    }
    let mut named: Vec<(String, PathBuf)> = files.into_iter().map(|f| (name(&f), f)).collect();
    named.sort();
    named.dedup();
    let mut h = Hasher::new();
    for (name, file) in named {
        let text = fs::read(&file).expect("the file is there");
        // The same version can have other line ends on another machine.
        let text: Vec<u8> = text.into_iter().filter(|b| *b != b'\r').collect();
        h.field(name.as_bytes());
        h.field(&text);
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("cargo sets it"));
    fs::write(out.join("version"), h.finish().0).expect("cargo has made the folder");
}

fn collect(at: &Path, files: &mut Vec<PathBuf>) {
    if at.is_file() {
        files.push(at.into());
        return;
    }
    for entry in fs::read_dir(at).expect("the folder is there") {
        collect(&entry.expect("the folder can be read").path(), files);
    }
}

/// The path behind the folder with all crates.
fn name(file: &Path) -> String {
    let parts: Vec<_> = file.iter().map(|p| p.to_string_lossy()).collect();
    let crates = parts.iter().rposition(|p| p == "crates").unwrap_or(0);
    parts[crates..].join("/")
}
