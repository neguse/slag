//! Hosts build with `slag.h`, so it has to say what the library does, and later versions have to go on with it.

use std::collections::{BTreeMap, BTreeSet};

#[test]
fn the_header_is_that_of_the_code() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/include/slag.h");
    let made = slag_capi::header();
    let kept = std::fs::read_to_string(path).unwrap_or_default();
    if made == kept {
        return;
    }
    let broken = broken(&kept, &made);
    assert!(
        broken.is_empty(),
        "hosts that were built with the old include/slag.h would misread {broken:?}. \
         New fields have to stand at the end of a struct with a 'size'. \
         If no such host exists, delete the header first"
    );
    assert!(
        std::env::var_os("SLAG_BLESS").is_some(),
        "include/slag.h is out of date. Run the tests with SLAG_BLESS=1 to write it"
    );
    std::fs::write(path, &made).unwrap();
}

/// What hosts have built into their programs.
struct Interface {
    /// The fields of each struct in their order.
    structs: BTreeMap<String, Vec<String>>,
    /// The names with their numbers, and the functions.
    others: BTreeSet<String>,
}

fn interface(header: &str) -> Interface {
    let mut code = String::new();
    let mut rest = header;
    while let Some((before, comment)) = rest.split_once("/*") {
        code += before;
        rest = comment.split_once("*/").unwrap().1;
    }
    code += rest;
    let (mut structs, mut others) = (BTreeMap::new(), BTreeSet::new());
    let mut open: Option<&str> = None;
    for line in code.lines().map(str::trim).filter(|l| !l.is_empty()) {
        if let Some(name) = line
            .strip_prefix("struct ")
            .and_then(|l| l.strip_suffix(" {"))
        {
            structs.insert(name.to_string(), Vec::new());
            open = Some(name);
        } else if line == "};" {
            open = None;
        } else if let Some(name) = open {
            structs.get_mut(name).unwrap().push(line.to_string());
        } else if line.starts_with("SLAG_") || line.ends_with(");") {
            others.insert(line.to_string());
        }
    }
    Interface { structs, others }
}

/// The structs, numbers and functions of an old header that mean something else in a new one.
fn broken(old: &str, new: &str) -> Vec<String> {
    let (old, new) = (interface(old), interface(new));
    let mut found: Vec<String> = old.others.difference(&new.others).cloned().collect();
    for (name, fields) in &old.structs {
        let now = new.structs.get(name).map_or(&[][..], |f| f);
        // Whoever makes such a struct says how large it is, so the library knows where it ends.
        let can_grow = fields.first().is_some_and(|f| f.ends_with(" size;"));
        let is_same = match can_grow {
            true => now.starts_with(fields),
            false => now == fields,
        };
        if !is_same {
            found.push(name.clone());
        }
    }
    found
}

#[test]
fn a_struct_can_only_grow_at_its_end() {
    let old = slag_capi::header();
    let changed = |from: &str, to: &str| {
        assert_eq!(old.matches(from).count(), 1, "{from}");
        broken(&old, &old.replace(from, to))
    };
    let all = interface(&old);
    assert!(all.structs.len() > 30 && all.others.len() > 150);

    let last = all.structs["slag_run_desc"].last().unwrap();
    let grown = format!("{last}\n\tuint32_t more;\n}};\n");
    let end = format!("{last}\n}};\n");
    assert_eq!(changed(&end, &grown), [""; 0]);
    let first = "struct slag_run_desc {\n\tsize_t size;\n";
    let shifted = changed(first, &format!("{first}\tuint32_t more;\n"));
    assert_eq!(shifted, ["slag_run_desc"]);
    // This one has no size, so hosts could not tell where the next one begins.
    let place = all.structs["slag_place"].last().unwrap();
    let end = format!("\t{place}\n}};\n");
    let shifted = changed(&end, &format!("\t{place}\n\tuint32_t more;\n}};\n"));
    assert_eq!(shifted, ["slag_place"]);
    assert_eq!(
        changed("SLAG_PAUSED = 3,", "SLAG_PAUSED = 7,"),
        ["SLAG_PAUSED = 3,"]
    );
    assert_eq!(changed("uint32_t slag_version(void);\n", "").len(), 1);
}
