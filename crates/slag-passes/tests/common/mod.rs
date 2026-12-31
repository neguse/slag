//! What the tests of this crate share.
#![allow(dead_code, reason = "the tests of slag-emit use other parts")]

pub mod caller;
pub mod edges;
pub mod eval;
pub mod host;
pub mod loops;
pub mod random;

use slag_base::{Diags, Loc, Names};
use slag_ir::*;
use slag_layout::Options;
use slag_passes::{Prepared, Wishes, prepare};
use std::panic::{AssertUnwindSafe, catch_unwind};

/// How many random programs a test tries. `SLAG_RANDOM_PROGRAMS` asks for more.
pub fn programs() -> u64 {
    std::env::var("SLAG_RANDOM_PROGRAMS")
        .ok()
        .and_then(|n| n.parse().ok())
        .unwrap_or(400)
}

/// The random program that `make` makes, or another one that `tools/shrink.py` asks for.
///
/// `SLAG_PROGRAM` names a file with a program in the text of the IR, which takes the place of every random one.
/// `SLAG_PROGRAMS_TO` names a folder for the texts of all random ones.
pub fn chosen(names: &mut Names, make: impl FnOnce(&mut Names) -> Module<Mono>) -> Module<Mono> {
    if let Some(file) = std::env::var_os("SLAG_PROGRAM") {
        let text = std::fs::read_to_string(file).unwrap();
        let read = parse(&text, names).ok();
        return read
            .filter(|m| verify(m, names).is_empty())
            .unwrap_or_else(|| {
                println!("SLAG_PROGRAM holds no program");
                std::process::exit(3)
            });
    }
    let m = make(names);
    if let Some(folder) = std::env::var_os("SLAG_PROGRAMS_TO") {
        let text = print(&m, names).to_string();
        let file = format!("{:016x}.ir", host::hash(&text, 0));
        std::fs::write(std::path::Path::new(&folder).join(file), text).unwrap();
    }
    m
}

pub fn read(text: &str) -> (Module<Mono>, Names) {
    let mut names = Names::new();
    let m = parse(text, &mut names).unwrap();
    let problems = verify(&m, &names);
    assert!(problems.is_empty(), "{problems:#?}");
    (m, names)
}

/// Says that all instructions come from this place, as the copies of one do.
/// A text says nothing about places.
pub fn put_all_at(m: &mut Module<Mono>, place: Loc) {
    for (_, f) in m.funcs.iter_mut() {
        for (_, i) in f.body.insts.iter_mut() {
            i.loc = place;
        }
    }
}

/// A target whose devices take every version of its language.
pub fn newest(lang: Lang) -> Platform {
    Platform {
        version: (9, 0),
        ..Platform::new(lang)
    }
}

/// A target whose devices are some years old.
pub fn older(lang: Lang) -> Platform {
    let version = match lang {
        Lang::Metal => (2, 4),
        Lang::Hlsl => (6, 1),
        _ => (0, 0),
    };
    Platform {
        version,
        ..Platform::new(lang)
    }
}

/// What the emitter for a target gets when the host has no wishes.
pub fn prepared(
    m: Module<Mono>,
    platform: &Platform,
    names: &mut Names,
    diags: &mut Diags,
) -> Option<Prepared> {
    let mut room = Room::unlimited();
    let options = Options::new(*platform);
    prepare(m, &options, &Wishes::NONE, &mut room, names, diags)
}

/// Compares the text of a module with what a test expects.
///
/// `SLAG_ACTUAL` names a directory for texts that differ, one file for each test.
pub fn expect(text: &str, expected: &str) {
    let expected = trimmed(expected);
    let same = text
        .lines()
        .zip(expected.lines())
        .take_while(|(a, b)| a == b)
        .count();
    if text != expected
        && let Ok(dir) = std::env::var("SLAG_ACTUAL")
        && let Some(test) = std::thread::current().name()
    {
        std::fs::write(format!("{dir}/{test}.txt"), text).unwrap();
    }
    assert!(
        text == expected,
        "line {} differs from what is expected:\n{text}",
        same + 1
    );
}

/// The text of a module without the indentation that the source of a test has.
fn trimmed(text: &str) -> String {
    let lines = text.lines().filter(|l| !l.trim().is_empty());
    let indent = lines
        .clone()
        .map(|l| l.len() - l.trim_start().len())
        .min()
        .unwrap_or(0);
    lines.map(|l| format!("{}\n", &l[indent..])).collect()
}

/// Changes programs of several sizes, small ones first so that a failure is easy to read.
pub fn check_sizes<Q: Expanded>(
    options: random::Options,
    mut change: impl FnMut(&Module<Mono>, &mut Names) -> Option<Module<Q>>,
) {
    let n = programs();
    for (size, functions, share) in [(5, 1, 2), (12, 2, 4), (30, 3, 4)] {
        let o = random::Options {
            size,
            functions,
            ..options
        };
        let first = std::env::var("SLAG_FIRST_PROGRAM").map_or(1, |s| s.parse().unwrap());
        check_random(o, first, n / share, &mut change);
    }
}

/// Changes random programs and checks that they still compute the same.
///
/// A program that the change refuses, because the target cannot express it, is not compared.
pub fn check_random<Q: Expanded>(
    options: random::Options,
    first: u64,
    count: u64,
    change: impl FnMut(&Module<Mono>, &mut Names) -> Option<Module<Q>>,
) {
    check_random_for(None, options, first, count, change);
}

/// Like [`check_random`], but the compiler of the target must not get anything that it would calculate in another way.
pub fn check_random_for<Q: Expanded>(
    target: Option<Lang>,
    options: random::Options,
    first: u64,
    count: u64,
    change: impl FnMut(&Module<Mono>, &mut Names) -> Option<Module<Q>>,
) {
    let make = |seed, names: &mut Names| random::module(seed, options, names);
    check_made(
        target,
        first..first + count,
        make,
        random::arguments,
        change,
    );
}

/// Like [`check_random_for`], with programs and arguments from somewhere else. The last function of each program is called.
pub fn check_made<Q: Expanded>(
    target: Option<Lang>,
    seeds: std::ops::Range<u64>,
    make: impl Fn(u64, &mut Names) -> Module<Mono>,
    arguments: impl Fn(&Module<Mono>, FuncId, &mut random::Rng) -> Vec<eval::V>,
    mut change: impl FnMut(&Module<Mono>, &mut Names) -> Option<Module<Q>>,
) {
    let count = seeds.end - seeds.start;
    let (mut compared, mut skipped, mut refused) = (0, 0, 0);
    for seed in seeds {
        let mut names = Names::new();
        let m = make(seed, &mut names);
        let problems = verify(&m, &names);
        assert!(
            problems.is_empty(),
            "seed {seed}: the generator is wrong: {problems:#?}"
        );
        let changed = catch_unwind(AssertUnwindSafe(|| change(&m, &mut names)));
        let Ok(new) = changed else {
            panic!("seed {seed}: the pass panics\n{}", print(&m, &names));
        };
        let Some(new) = new else {
            refused += 1;
            continue;
        };
        let problems = verify(&new, &names);
        assert!(
            problems.is_empty(),
            "seed {seed}: {problems:#?}\nbefore\n{}\nafter\n{}",
            print(&m, &names),
            print(&new, &names)
        );
        let last = FuncId(m.funcs.len() as u32 - 1);
        let new_last = new
            .funcs
            .ids()
            .find(|f| new.funcs[*f].name == m.funcs[last].name)
            .expect("the entry function is still there");
        let mut r = random::Rng::new(seed ^ 0x5555);
        for _ in 0..4 {
            let args = arguments(&m, last, &mut r);
            let Ok(old) = eval::run(&m, &names, last, &args, 200_000) else {
                skipped += 1;
                continue;
            };
            let got = eval::run_for(target, &new, &names, new_last, &args, 2_000_000);
            let same = got.as_ref().is_ok_and(|n| eval::same_run(&old, n));
            assert!(
                same,
                "seed {seed}, arguments {args:?}\nexpected {old:?}\ngot {got:?}\nbefore\n{}\nafter\n{}",
                print(&m, &names),
                print(&new, &names)
            );
            compared += 1;
        }
    }
    println!(
        "{compared} runs compared, {skipped} without a defined result, {refused} programs refused"
    );
    assert!(compared > skipped / 4, "too few programs have a result");
    assert!(refused < count, "every program was refused");
}
