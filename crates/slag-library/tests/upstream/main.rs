//! Compares the declarations of the core library with those of upstream.
//!
//! What is not the same has to stand in `differences.txt` with a reason.
//!
//! Upstream generates the text of its library, so it is not in its sources as it is.
//! It is what `Session::getCoreLibraryCode`, `getHLSLLibraryCode` and `getAutodiffLibraryCode` return.
//! With these texts as `core.slang`, `hlsl.slang` and `diff.slang` in a folder, run
//!
//! ```sh
//! SLAG_UPSTREAM_LIBRARY=<folder> SLAG_UPSTREAM_MODULES=<upstream>/source/standard-modules \
//!     cargo test -p slag-library -- --ignored --nocapture
//! ```
//!
//! The modules that a program imports are in upstream's sources, and `modules.txt` has the reasons for what is not the same in them.
//! `glsl.txt` has those for the module `glsl`, whose text `Session::getGLSLLibraryCode` returns. It has to be in the first folder as `glsl.slang`.

mod compare;
mod read;

use std::path::{Path, PathBuf};

/// A line of `differences.txt`: a difference that has a reason.
struct Entry {
    what: String,
    pattern: String,
    line: usize,
    is_used: bool,
}

fn entries(text: &str) -> Vec<Entry> {
    let mut out = Vec::new();
    let mut has_reason = false;
    for (i, line) in text.lines().enumerate() {
        if line.starts_with('#') {
            has_reason = true;
            continue;
        }
        let Some((what, pattern)) = line.split_once(": ") else {
            assert!(line.trim().is_empty(), "line {} has no pattern", i + 1);
            has_reason = false;
            continue;
        };
        assert!(has_reason, "line {} stands under no reason", i + 1);
        out.push(Entry {
            what: what.into(),
            pattern: pattern.trim().into(),
            line: i + 1,
            is_used: false,
        });
    }
    out
}

/// Whether a text has the form of a pattern, in which `*` stands for anything.
fn fits(pattern: &str, text: &str) -> bool {
    let mut parts = pattern.split('*');
    let first = parts.next().unwrap();
    let Some(mut rest) = text.strip_prefix(first) else {
        return false;
    };
    let parts: Vec<&str> = parts.collect();
    let Some((last, middle)) = parts.split_last() else {
        return rest.is_empty();
    };
    for part in middle {
        match rest.find(part) {
            Some(at) => rest = &rest[at + part.len()..],
            None => return false,
        }
    }
    rest.ends_with(last)
}

/// Shows the differences without a reason and the entries that name none, and fails if there are any.
fn explain(found: &[compare::Difference], file: &str, table: &str) {
    let mut entries = entries(table);
    let mut unexplained = 0;
    for d in found {
        let mut has_reason = false;
        for e in entries.iter_mut() {
            if e.what == d.what && fits(&e.pattern, &d.item) {
                e.is_used = true;
                has_reason = true;
            }
        }
        if has_reason {
            continue;
        }
        unexplained += 1;
        println!("{}: {}  ({})", d.what, d.item, d.place);
        if let Some((a, b)) = &d.sides {
            println!("    upstream  {a}\n    slag      {b}");
        }
    }
    let mut gone = 0;
    for e in entries.iter().filter(|e| !e.is_used) {
        gone += 1;
        println!("{file}:{}: nothing is '{}: {}'", e.line, e.what, e.pattern);
    }
    assert!(
        unexplained == 0 && gone == 0,
        "{unexplained} differences have no reason, and {gone} entries name none"
    );
}

fn folder(variable: &str) -> PathBuf {
    let path = std::env::var_os(variable);
    path.unwrap_or_else(|| panic!("{variable} is a folder"))
        .into()
}

fn texts(files: &[slag_library::File]) -> Vec<(String, String)> {
    let text = |f: &slag_library::File| (f.name.to_string(), f.text.to_string());
    files.iter().map(text).collect()
}

#[test]
#[ignore = "needs the text of upstream's library, see the top of this file"]
fn every_difference_from_upstream_has_a_reason() {
    let folder = folder("SLAG_UPSTREAM_LIBRARY");
    let theirs = ["core.slang", "hlsl.slang", "diff.slang"].map(|name| {
        let text = std::fs::read_to_string(folder.join(name)).unwrap();
        (name.to_string(), text)
    });
    let (theirs, mut ours) = (read::read(&theirs), read::read(&texts(slag_library::CORE)));
    ours.items.extend(read::attributes());
    let found = compare::compare(&theirs, &ours);
    let table = include_str!("differences.txt");
    explain(&found, "differences.txt", table);
}

/// The module that GLSL sources get. Its text is generated like that of the core library, as `glsl.slang`.
#[test]
#[ignore = "needs the text of upstream's library, see the top of this file"]
fn every_difference_in_the_module_for_glsl_has_a_reason() {
    let folder = folder("SLAG_UPSTREAM_LIBRARY");
    let theirs = |name: &str| {
        let text = std::fs::read_to_string(folder.join(name)).unwrap();
        (name.to_string(), text)
    };
    let around = ["core.slang", "hlsl.slang", "diff.slang"].map(theirs);
    let ours = slag_library::MODULES.iter().find(|(n, _)| *n == "glsl");
    let ours = texts(ours.expect("there is a module 'glsl'").1);
    let found = compare::compare(
        &read::read_inside(&around, &[theirs("glsl.slang")]),
        &read::read_inside(&texts(slag_library::CORE), &ours),
    );
    explain(&found, "glsl.txt", include_str!("glsl.txt"));
}

/// Finds the files that start a module, in an order that does not depend on the machine.
fn modules_in(folder: &Path, out: &mut Vec<PathBuf>) {
    let is_name = |line: &str| {
        let line = line.strip_prefix("public ").unwrap_or(line);
        line.starts_with("module ")
    };
    let entries = std::fs::read_dir(folder).unwrap();
    let mut paths: Vec<PathBuf> = entries.map(|e| e.unwrap().path()).collect();
    paths.sort();
    for path in paths {
        if path.is_dir() {
            modules_in(&path, out);
        } else if path.extension().is_some_and(|e| e == "slang") {
            let text = std::fs::read_to_string(&path).unwrap();
            if text.lines().any(is_name) {
                out.push(path);
            }
        }
    }
}

/// A file of a module and those that it includes.
fn files_of(start: &Path) -> Vec<(String, String)> {
    let folder = start.parent().unwrap();
    let text = std::fs::read_to_string(start).unwrap();
    let mut out = Vec::new();
    for line in text.lines() {
        if let Some(name) = line.strip_prefix("__include \"") {
            let name = name.split('"').next().unwrap();
            // The name may leave out how the file ends.
            let path = folder.join(name).with_extension("slang");
            out.push((name.to_string(), std::fs::read_to_string(path).unwrap()));
        }
    }
    let name = start.file_name().unwrap().to_string_lossy();
    out.push((name.into_owned(), text));
    out
}

#[test]
#[ignore = "needs the sources of upstream, see the top of this file"]
fn every_difference_in_a_module_has_a_reason() {
    let folder = folder("SLAG_UPSTREAM_MODULES");
    let mut starts = Vec::new();
    modules_in(&folder, &mut starts);
    let mut found = Vec::new();
    for start in starts {
        let path = start.strip_prefix(&folder).unwrap().with_extension("");
        let path = path.to_string_lossy().replace('\\', "/");
        // The file with the name of a folder around it is what an import of its folder gets.
        let name = match path.rsplit_once('/') {
            Some((folder, file)) if folder.split('/').any(|f| f == file) => folder,
            _ => &path,
        };
        // The folder for experiments stands beside the one that has all others.
        let around = if name.starts_with("experimental/") {
            ""
        } else {
            "slang/"
        };
        let name = format!("{around}{name}");
        let parts = format!("{name}/__");
        let is_ours = |n: &str| n == name || n.starts_with(&parts);
        let ours: Vec<_> = slag_library::MODULES
            .iter()
            .filter(|(n, _)| is_ours(n))
            .flat_map(|(_, files)| texts(files))
            .collect();
        if ours.is_empty() {
            found.push(compare::Difference {
                what: "missing",
                item: format!("module {name}"),
                place: path,
                sides: None,
            });
            continue;
        }
        let theirs = files_of(&start);
        let is_newest = theirs
            .iter()
            .any(|(_, t)| t.contains("#language slang 2026"));
        let is_open = theirs.iter().any(|(_, t)| t.starts_with("public module "));
        let open = match (is_open, is_newest) {
            (true, _) => read::Open::All,
            (_, true) => read::Open::Members,
            _ => read::Open::Nothing,
        };
        let theirs = read::read_module(&theirs, open);
        let ours = read::read_module(&ours, read::Open::Members);
        found.extend(compare::compare(&theirs, &ours));
    }
    explain(&found, "modules.txt", include_str!("modules.txt"));
}

#[test]
fn patterns_leave_out_the_middle() {
    assert!(fits("Texture*.Load(*)", "Texture2D.Load(int)"));
    assert!(fits("a*", "a"));
    assert!(!fits("a*b", "a"));
    assert!(!fits("a", "ab"));
}
