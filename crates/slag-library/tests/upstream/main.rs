//! Compares the declarations of the core library with those of upstream.
//!
//! What is not the same has to stand in `differences.txt` with a reason.
//!
//! Upstream generates the text of its library, so it is not in its sources as it is.
//! It is what `Session::getCoreLibraryCode`, `getHLSLLibraryCode` and `getAutodiffLibraryCode` return.
//! With these texts as `core.slang`, `hlsl.slang` and `diff.slang` in a folder, run
//!
//! ```sh
//! SLAG_UPSTREAM_LIBRARY=<folder> cargo test -p slag-library -- --ignored --nocapture
//! ```

mod compare;
mod read;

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

#[test]
#[ignore = "needs the text of upstream's library, see the top of this file"]
fn every_difference_from_upstream_has_a_reason() {
    let folder = std::env::var("SLAG_UPSTREAM_LIBRARY").expect("SLAG_UPSTREAM_LIBRARY is a folder");
    let theirs = ["core.slang", "hlsl.slang", "diff.slang"].map(|name| {
        let path = std::path::Path::new(&folder).join(name);
        (name.to_string(), std::fs::read_to_string(path).unwrap())
    });
    let ours: Vec<_> = slag_library::CORE
        .iter()
        .map(|f| (f.name.to_string(), f.text.to_string()))
        .collect();
    let (theirs, mut ours) = (read::read(&theirs), read::read(&ours));
    ours.items.extend(read::attributes());
    let mut entries = entries(include_str!("differences.txt"));
    let mut unexplained = 0;
    for d in compare::compare(&theirs, &ours) {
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
        println!(
            "differences.txt:{}: nothing is '{}: {}'",
            e.line, e.what, e.pattern
        );
    }
    assert!(
        unexplained == 0 && gone == 0,
        "{unexplained} differences have no reason, and {gone} entries name none"
    );
}

#[test]
fn patterns_leave_out_the_middle() {
    assert!(fits("Texture*.Load(*)", "Texture2D.Load(int)"));
    assert!(fits("a*", "a"));
    assert!(!fits("a*b", "a"));
    assert!(!fits("a", "ab"));
}
