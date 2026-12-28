//! Which atomic instructions each target has.

mod common;

use common::*;
use slag_base::Diags;
use slag_ir::*;
use slag_passes::*;

const ALL: &str = "load store exchange compare_exchange add sub and or xor min max";

const TYPES: [&str; 14] = [
    "uint", "int", "uint64_t", "int64_t", "uint16_t", "int16_t", "uint8_t", "int8_t", "float",
    "double", "half", "half2", "half3", "uint2",
];

/// What the documents of the targets promise: the memory, the numbers in it, and the instructions on them.
const THERE_IS: &[(&str, &str, &str, &str)] = &[
    (
        "spirv glsl",
        "storage shared texel sample",
        "uint int uint64_t int64_t",
        ALL,
    ),
    (
        "spirv glsl",
        "storage shared texel sample",
        "float",
        "load store exchange add sub min max",
    ),
    (
        "spirv glsl",
        "storage shared",
        "half double",
        "load store exchange add sub min max",
    ),
    (
        "spirv glsl",
        "storage shared",
        "half2",
        "store exchange add sub min max",
    ),
    (
        "hlsl dxil",
        "storage shared texel",
        "uint int uint64_t int64_t",
        ALL,
    ),
    (
        "hlsl dxil",
        "storage shared texel",
        "float",
        "load store exchange compare_exchange",
    ),
    ("metal", "storage shared texel", "uint int", ALL),
    (
        "metal",
        "storage",
        "float",
        "load store exchange compare_exchange add sub",
    ),
    ("wgsl", "storage shared", "uint int", ALL),
];

fn has(list: &str, word: &str) -> bool {
    list.split(' ').any(|w| w == word)
}

/// The messages about one operation whose result the program uses, or not.
fn messages(platform: &Platform, home: &str, ty: &str, op: &str, is_read: bool) -> Vec<String> {
    let place = match home {
        "texel" => "tex<2d, T, rw>",
        "sample" => "tex<2d, T, rw, ms>",
        space => &format!("ptr<{space}, T>"),
    };
    let (name, at) = match home {
        "texel" => ("tex_atomic", ", zero<uint2>"),
        "sample" => ("tex_atomic", ", zero<uint2>, uint(0)"),
        _ => ("atomic", ""),
    };
    let values = match op {
        "load" => "",
        "compare_exchange" => ", zero<T>, zero<T>",
        _ => ", zero<T>",
    };
    let used = if is_read { "store %1, %2" } else { "" };
    let text = format!(
        "fn f(%0: {place}, %1: ptr<local, T>) -> void {{
           %2 = {name}.{op}.device %0{at}{values} : T
           {used}
           return
         }}"
    );
    let (m, _) = read(&text.replace('T', ty));
    let mut diags = Diags::new();
    atomics::check(&m, m.funcs.ids(), platform, &mut diags);
    let shown = diags.iter().map(|d| format!("{} {}", d.code, d.message));
    shown.collect()
}

#[test]
fn a_target_takes_the_instructions_that_it_has() {
    for lang in Lang::ALL.into_iter().filter(|&l| l != Lang::Interp) {
        let platform = newest(lang);
        for home in ["storage", "shared", "texel", "sample"] {
            for ty in TYPES {
                let rows = THERE_IS.iter().filter(|r| has(r.0, lang.name()));
                let row = rows.filter(|r| has(r.1, home)).find(|r| has(r.2, ty));
                for op in ALL.split(' ') {
                    let what = format!("{} {home} {ty} {op}", lang.name());
                    let found = messages(&platform, home, ty, op, true);
                    let (Type::Scalar(s) | Type::Vector(s, _)) = type_named(ty) else {
                        panic!("{ty} is a number or a vector");
                    };
                    if row.is_some_and(|r| has(r.3, op)) || !platform.has_scalar(s) {
                        // The types themselves are looked at elsewhere.
                        assert!(found.is_empty(), "{what}: {found:?}");
                    } else {
                        assert_eq!(found.len(), 1, "{what}");
                        assert!(found[0].starts_with("E55204 "), "{what}: {found:?}");
                    }
                }
            }
        }
    }
}

fn type_named(name: &str) -> Type {
    let (m, _) = read(&format!("static @x: {name} in private\n"));
    let first = m.globals.ids().next().unwrap();
    m.ty(m.globals[first].ty)
}

/// Metal's two instructions on 64 bits give nothing.
#[test]
fn metal_changes_wide_integers_when_nobody_reads_the_old_ones() {
    let metal = newest(Lang::Metal);
    let found = |home, ty, op, is_read| messages(&metal, home, ty, op, is_read);
    for op in ["min", "max"] {
        assert_eq!(found("storage", "uint64_t", op, false), [""; 0]);
        let message = format!(
            "E55204 Metal has no atomic instruction '{op}' on uint64_t that gives the old value"
        );
        assert_eq!(found("storage", "uint64_t", op, true), [message]);
        assert_eq!(found("texel", "uint64_t", op, false), [""; 0]);
        let message = format!(
            "E55204 Metal has no atomic instruction '{op}' on a texture of uint64_t that gives the old value"
        );
        assert_eq!(found("texel", "uint64_t", op, true), [message]);
        for home in ["storage", "texel"] {
            assert_eq!(found(home, "int64_t", op, false).len(), 1);
        }
        assert_eq!(found("shared", "uint64_t", op, false).len(), 1);
    }
    for home in ["storage", "texel"] {
        assert_eq!(found(home, "uint64_t", "add", false).len(), 1);
    }
}

#[test]
fn an_old_version_of_metal_has_fewer() {
    let found = |home, ty, op, version| {
        let platform = Platform {
            version,
            ..Platform::new(Lang::Metal)
        };
        messages(&platform, home, ty, op, false)
    };
    let since = |home, ty, version| found(home, ty, "add", version);
    let largest = |version| found("storage", "uint64_t", "max", version);
    let missing = |version: &str, what: &str| {
        let old = match version {
            "3.1" => "3.0",
            "3.0" => "2.4",
            _ => "2.3",
        };
        [format!(
            "E41013 an atomic instruction on {what} needs Metal {version}, but the target allows only {old}"
        )]
    };
    assert_eq!(since("storage", "float", (2, 4)), missing("3.0", "float"));
    assert_eq!(since("storage", "float", (3, 0)), [""; 0]);
    assert_eq!(largest((2, 3)), missing("2.4", "uint64_t"));
    assert_eq!(largest((2, 4)), [""; 0]);
    assert_eq!(since("texel", "uint", (3, 0)), missing("3.1", "a texture"));
    assert_eq!(since("texel", "uint", (3, 1)), [""; 0]);
    let largest = |version| found("texel", "uint64_t", "max", version);
    assert_eq!(largest((3, 0)), missing("3.1", "a texture"));
    assert_eq!(largest((3, 1)), [""; 0]);
    assert_eq!(since("storage", "uint", (2, 3)), [""; 0]);
}

/// One newer version is the way out for all of them.
#[test]
fn a_missing_version_is_named_once_for_each_kind() {
    let (m, _) = read(
        "fn f(%0: tex<2d, uint, rw>, %1: ptr<storage, float>) -> void {
           %2 = tex_atomic.add.device %0, zero<uint2>, uint(1) : uint
           %3 = tex_atomic.or.device %0, zero<uint2>, uint(1) : uint
           %4 = atomic.add.device %1, float(1.0) : float
           %5 = atomic.sub.device %1, float(1.0) : float
           return
         }",
    );
    let platform = Platform {
        version: (2, 4),
        ..Platform::new(Lang::Metal)
    };
    let mut diags = Diags::new();
    atomics::check(&m, m.funcs.ids(), &platform, &mut diags);
    let messages: Vec<_> = diags.iter().map(|d| d.message.to_string()).collect();
    assert_eq!(
        messages,
        [
            "an atomic instruction on a texture needs Metal 3.1, but the target allows only 2.4",
            "an atomic instruction on float needs Metal 3.0, but the target allows only 2.4",
        ]
    );
}

#[test]
fn what_no_target_has_is_said_without_a_name() {
    for lang in [Lang::Spirv, Lang::Metal, Lang::Dxil] {
        assert_eq!(
            messages(&newest(lang), "storage", "float", "and", true),
            ["E55204 no target has an atomic instruction 'and' on float"]
        );
        assert_eq!(
            messages(&newest(lang), "shared", "uint2", "add", true),
            ["E55204 no target has an atomic instruction 'add' on uint2"]
        );
    }
}

#[test]
fn a_variable_of_one_thread_is_no_place_for_atomics() {
    for home in ["local", "private"] {
        let found = messages(&newest(Lang::Spirv), home, "uint", "add", true);
        assert_eq!(
            found,
            ["E41403 an atomic operation needs memory that other threads can reach"]
        );
    }
}
