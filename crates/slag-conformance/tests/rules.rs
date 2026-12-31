//! Rules about the sources of this repository that no compiler checks.

#[path = "rules/places.rs"]
mod places;

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The crates that one is built with, by a part of its manifest such as `dependencies`.
fn needed(name: &str, part: &str) -> Vec<String> {
    let manifest = read(&root().join("crates").join(name).join("Cargo.toml"));
    let own = manifest.split(&format!("\n[{part}]\n")).nth(1);
    let own = own.unwrap_or("").split("\n[").next().unwrap_or("");
    let names = own.lines().filter_map(|l| l.split([' ', '.']).next());
    names.filter(|n| !n.is_empty()).map(String::from).collect()
}

/// `slag` and every crate that it is made of.
fn embedded() -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let mut open = vec!["slag".to_string()];
    while let Some(name) = open.pop() {
        let names = needed(&name, "dependencies");
        if found.insert(name) {
            open.extend(names);
        }
    }
    found
}

/// The table in the document is what people read before they add a dependency.
#[test]
fn crates_only_need_those_further_down_in_the_document() {
    let text = read(&root().join("docs/architecture.md"));
    let part = text.split("\n## 構成\n").nth(1).unwrap();
    let rows = part.split("\n## ").next().unwrap().lines();
    let rows = rows.filter_map(|l| l.strip_prefix("| `")?.split_once('`'));
    let known: Vec<String> = rows.map(|r| r.0.to_string()).collect();
    let there = fs::read_dir(root().join("crates")).unwrap();
    let there = there.map(|e| e.unwrap().file_name().into_string().unwrap());
    let sorted: BTreeSet<String> = known.iter().cloned().collect();
    assert_eq!(sorted, there.collect());
    for (at, name) in known.iter().enumerate() {
        for part in ["dependencies", "build-dependencies"] {
            for other in needed(name, part) {
                let place = known.iter().position(|n| *n == other);
                assert!(place > Some(at), "{name} needs {other}");
            }
        }
    }
}

/// The crates from the sources to the monomorphic IR.
const FRONT: [&str; 6] = [
    "slag-syntax",
    "slag-image",
    "slag-sema",
    "slag-lower",
    "slag-expand",
    "slag-library",
];

/// The crates that work on IR from anywhere, also on that of a text.
fn apart() -> BTreeSet<String> {
    let mut apart = embedded();
    for name in FRONT {
        assert!(apart.remove(name), "{name} is not a part of slag");
    }
    // It joins the two, so whoever needs it gets the front as well.
    assert!(apart.remove("slag"));
    apart
}

/// The table alone would allow it, because the front is further down.
/// A test that needs the front could no longer show that the back works on IR from anywhere.
#[test]
fn crates_behind_the_front_do_not_need_it() {
    let apart = apart();
    for name in &apart {
        for other in locked(name) {
            assert!(
                apart.contains(&other),
                "{name} is built or tested with {other}"
            );
        }
    }
}

/// The checker decides what the words around a declaration mean, and answers in the types of the IR.
/// Expansion could still get at the syntax tree through the checker without needing the crate, so its sources may not ask for it either.
#[test]
fn expansion_does_not_read_the_syntax_tree() {
    let needed = locked("slag-expand");
    assert!(!needed.contains(&"slag-syntax".to_string()), "{needed:?}");
    let mut found = Vec::new();
    files(&root().join("crates/slag-expand"), "rs", &mut found);
    assert!(!found.is_empty());
    for path in &found {
        let text = read(path);
        for name in ["slag_syntax", "ast_of", "ast", "units"] {
            let is_there = uses_of(&text, name).next().is_some();
            assert!(!is_there, "{} has {name}", path.display());
        }
        // The field with this name is only a number, and the checker wants it with its questions.
        let is_asked = uses_of(&text, "decl")
            .any(|(before, behind)| before.ends_with("::") || behind.starts_with('('));
        assert!(!is_asked, "{} calls decl", path.display());
    }
}

/// The text before and behind each place where a source has a name that is not a part of a longer one.
/// The name alone counts, because a method can be called by its path, and a pattern takes a field without a dot.
fn uses_of<'t>(text: &'t str, name: &'t str) -> impl Iterator<Item = (&'t str, &'t str)> {
    let is_in_name = |c: char| c.is_alphanumeric() || c == '_';
    let found = text.match_indices(name);
    let around = found.map(move |(at, _)| (&text[..at], &text[at + name.len()..]));
    around.filter(move |(before, behind)| {
        !before.ends_with(is_in_name) && !behind.starts_with(is_in_name)
    })
}

/// A text says nothing about places in the source, so what is decided by them would become something else on the way through a text.
/// A thing whose kind is told by its place needs a name for that in the IR.
/// Whether two messages belong to the same place is only asked in `place.rs` of `slag-base`, where what has no place is never the same as anything else.
#[test]
fn crates_behind_the_front_do_not_ask_for_places() {
    let mut apart = apart();
    assert!(apart.remove("slag-base"));
    let (mut found, mut asked) = (Vec::new(), Vec::new());
    for name in &apart {
        let folder = root().join("crates").join(name).join("src");
        files(&folder, "rs", &mut found);
    }
    for path in found {
        let text = read(&path);
        let lines: Vec<&str> = text.lines().collect();
        for n in places::asked(&text) {
            let line = lines[n - 1].trim();
            asked.push(format!("{}:{n}: {line}", path.display()));
        }
    }
    assert!(asked.is_empty(), "{}", asked.join("\n"));
}

/// Each of these lines decides something by a place.
#[test]
fn questions_about_places_are_found() {
    let asking = [
        "fn f(i: &Inst) { if i.loc == there {} }",
        "fn f(i: &Inst) { let same = there != i.loc; }",
        "fn f(f: &Func, g: &Global) { g.filter(|&f| funcs[f].span == t.globals[g].span) }",
        "fn f(a: Loc, b: usize) { while b > 0 && a != last {} }",
        "fn f(o: &Out) -> bool { (o.name, o.span) == (s.name, s.span) }",
        "fn f() { let at = Span::at(i.loc, 1); if at == other {} }",
        "struct Told { place: Span }\nfn f(t: &Told) { t.place != last }",
        "type Known = (u32, Loc);\nfn f(a: Known, b: Known) { a == b }",
        "fn f(at: Loc) { if at.is_unknown() {} }",
        "fn f() { places.filter(Loc::is_unknown) }",
        "fn f(at: Loc) { match at { Loc::NONE => 1, _ => 2 } }",
        "fn f(at: Loc) { if let Loc::NONE = at {} }",
        "fn f(at: Loc) { matches!(at, Loc::NONE) }",
        "fn f(at: Loc) { at.0 > 4 }",
        "fn f(at: Loc, b: Loc) { if at < b {} }",
        "fn f(at: Loc, b: Loc) { at.min(b) }",
        "fn f() { all.sort_by_key(|i| i.loc) }",
        "fn f() { let mut seen: Set<Loc> = Set::new(); }",
        "struct S { seen: Map<(Span, u32), u8> }",
        "fn f() { seen.insert((i.loc, code)) }",
        "fn f() { seen.contains(&f.span) }",
        "fn f() { seen.entry(i.loc).or_insert(1) }",
        "fn f() { seen.get_or_insert_with(i.loc, || 1) }",
        "fn f() { all.dedup_by_key(|i| i.loc) }",
        "fn f() { all.sort_unstable_by_key(|i| i.loc) }",
        "fn f() { let Loc(n) = i.loc; }",
        "fn f() { matches!(i.loc, Loc(0)) }",
        "fn f() { match i.loc { Loc(0) => 1, _ => 2 } }",
        "#[derive(Clone, PartialEq)]\nstruct Told { at: Span, what: u32 }",
        "fn f() { let mut told: Set<Diag> = Set::new(); }",
    ];
    for text in asking {
        assert_eq!(places::asked(text).len(), 1, "{text}");
    }
    let others = [
        "fn f(i: &Inst) { diags.push(Diag::error(1, Span::at(i.loc, 1), \"a == b\")) }",
        "fn f(at: usize, end: usize) { if at == end { list.insert(at, 0) } }",
        "fn f(i: &Inst) { b.push(Inst { loc: Loc::NONE, ..i }) } // i.loc == at",
        "fn f(a: Loc, b: Loc) { if Span::from(a).is_same(b.into()) {} }",
        "fn f(at: Loc) { once.is_first(at, code) && code == 3 }",
        "fn f(at: Loc, n: u32) { g(at, n == 3, 'a', '\\'') }",
        "#[derive(Clone, Debug)]\nstruct Told { at: Span, what: u32 }",
        "fn f(is_unknown: bool) { if is_unknown {} }",
        "fn f(i: &Inst) { matches!(i.op, Op::Load) && names.entry(i.name).is_new() }",
        "fn f() { all.sort_unstable_by_key(|i| i.op) }",
    ];
    for text in others {
        assert_eq!(places::asked(text), [0; 0], "{text}");
    }
}

/// The packages that one is built or tested with, as the lock file names them.
/// A manifest can name a package in several ways, and only the usual one is read above.
fn locked(name: &str) -> Vec<String> {
    let lock = read(&root().join("Cargo.lock"));
    let mut packages = lock.split("\n[[package]]\n");
    let own = packages.find(|p| p.starts_with(&format!("name = \"{name}\"\n")));
    let own = own.unwrap_or_else(|| panic!("{name} is not in the lock file"));
    let listed = own.split("\ndependencies = [\n").nth(1).unwrap_or("");
    let listed = listed.split("\n]").next().unwrap_or("");
    // Behind the name stands a version, where a package exists in two of them.
    let names = listed
        .lines()
        .filter_map(|l| l.trim().trim_matches(['"', ',']).split(' ').next());
    names.filter(|n| !n.is_empty()).map(String::from).collect()
}

/// What a source names of the crate with the passes: the first word of each path, or a star for everything.
fn passes_in(text: &str) -> Vec<&str> {
    let is_end = |c: char| !c.is_alphanumeric() && c != '_' && c != '*';
    let uses = text.split("slag_passes::").skip(1);
    let lists = uses.map(|u| match u.strip_prefix('{') {
        Some(list) => list.split('}').next().unwrap_or(""),
        None => u.split(is_end).next().unwrap_or(""),
    });
    let names = lists.flat_map(|l| l.split(','));
    let names = names.filter_map(|n| n.trim().split(is_end).next());
    names.filter(|n| !n.is_empty()).collect()
}

/// The compiler and the tests of the emitters go the same way from the expanded program to an emitter.
/// A pass that one of them runs beside `prepare` would change the program where the other does not see it.
#[test]
fn whoever_calls_an_emitter_runs_no_pass_by_itself() {
    // `split` only lends the parts of a module.
    let entry = ["Calls", "Prepared", "Wishes", "prepare", "reflect", "split"];
    let mut found = Vec::new();
    files(&root().join("crates"), "rs", &mut found);
    let mut callers = Vec::new();
    for path in found.iter().filter(|p| !p.ends_with("tests/rules.rs")) {
        let text = read(path);
        if !text.contains("slag_emit") || !text.contains("emit(") {
            continue;
        }
        for name in passes_in(&text) {
            let is_entry = entry.contains(&name);
            assert!(is_entry, "{} names slag_passes::{name}", path.display());
        }
        callers.push(path);
    }
    let compiler = callers.iter().any(|p| p.ends_with("slag/src/output.rs"));
    assert!(compiler && callers.len() > 3, "{callers:?}");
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

/// Where the tests of a crate are one program, cargo does not look for their files, and one that nobody names would never run.
#[test]
fn every_file_with_tests_belongs_to_a_program() {
    for entry in fs::read_dir(root().join("crates")).unwrap() {
        let folder = entry.unwrap().path();
        let manifest = read(&folder.join("Cargo.toml"));
        if !manifest.contains("\nautotests = false\n") {
            continue;
        }
        let all = read(&folder.join("tests/all.rs"));
        for entry in fs::read_dir(folder.join("tests")).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_none_or(|e| e != "rs") {
                continue;
            }
            let name = path.file_stem().unwrap().to_str().unwrap();
            let is_part = all.lines().any(|l| l == format!("mod {name};"));
            let is_whole = manifest.contains(&format!("\n[[test]]\nname = \"{name}\"\n"));
            assert!(is_part || is_whole, "nothing runs {}", path.display());
        }
    }
}

/// The licenses of data by others ask for their text beside every copy, also beside a library without its sources.
#[test]
fn what_others_made_is_in_the_notices() {
    let notices = read(&root().join("THIRD-PARTY-NOTICES.txt"));
    let mut found = Vec::new();
    files(&root().join("crates"), "rs", &mut found);
    let mut count = 0;
    for path in found.iter().filter(|p| !p.ends_with("tests/rules.rs")) {
        let text = read(path);
        let Some((_, rest)) = text.split_once("has this license:\n//\n") else {
            continue;
        };
        let lines = rest.lines().map_while(|l| l.strip_prefix("//"));
        let lines = lines.take_while(|l| !l.starts_with(['/', '!']));
        let license: Vec<&str> = lines.map(|l| l.strip_prefix(' ').unwrap_or(l)).collect();
        let license = license.join("\n");
        assert!(license.contains("Copyright (c)"), "{}", path.display());
        assert!(notices.contains(license.trim_end()), "{}", path.display());
        count += 1;
    }
    assert!(count >= 3, "only {count} files name a license");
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

/// The files of all these crates, with their text.
fn embedded_sources() -> Vec<(PathBuf, String)> {
    let mut found = Vec::new();
    for name in embedded() {
        files(
            &root().join("crates").join(name).join("src"),
            "rs",
            &mut found,
        );
    }
    let with_text = |p: PathBuf| {
        let text = read(&p);
        (p, text)
    };
    found.into_iter().map(with_text).collect()
}

/// The same input has to give the same bytes in every run, so nobody may write an address.
#[test]
fn embedded_crates_write_no_addresses() {
    for (path, text) in embedded_sources() {
        for (n, line) in text.lines().enumerate() {
            let is_address = line.contains(":p}") || line.contains(":#p}");
            assert!(!is_address, "{}:{}: {line}", path.display(), n + 1);
        }
    }
}

/// Whether a line looks at a field of `self` by its name, or leaves out the fields that a pattern does not name.
fn passes_over_fields(line: &str) -> bool {
    let is_field = |rest: &str| {
        let end = rest.find(|c: char| !c.is_alphanumeric() && c != '_');
        let (name, next) = rest.split_at(end.unwrap_or(rest.len()));
        // The type of a tuple shows all that it has.
        name.starts_with(|c: char| c.is_alphabetic()) && !next.starts_with('(')
    };
    let line = line.trim();
    line == ".." || line.contains(".. }") || line.split("self.").skip(1).any(is_field)
}

/// A session stops when it holds more than the host allows. A table that nobody counts could take any amount of memory, and the compiler finds a forgotten field only where all of them are named.
#[test]
fn whoever_counts_bytes_names_every_field() {
    const START: &str = "fn bytes(&self) -> usize {";
    let (mut count, mut wrong) = (0, Vec::new());
    for (path, text) in embedded_sources() {
        let mut lines = text.lines().enumerate();
        while let Some((_, start)) = lines.by_ref().find(|(_, l)| l.ends_with(START)) {
            let indent = &start[..start.len() - start.trim_start().len()];
            count += 1;
            let end = |l: &str| l.strip_prefix(indent) == Some("}");
            for (n, line) in lines.by_ref().take_while(|(_, l)| !end(l)) {
                if passes_over_fields(line) {
                    wrong.push(format!("{}:{}: {line}", path.display(), n + 1));
                }
            }
        }
    }
    assert!(count > 30, "{count}");
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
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
