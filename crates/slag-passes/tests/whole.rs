//! All passes together: a shader computes the same before and after them.

mod common;

use common::host::{Source, Written};
use common::*;
use slag_base::{Diags, Meter, Names, Severity};
use slag_interp::{Event, Host, Options, Program, Report, dispatch};
use slag_ir::*;
use slag_passes::legalize;
use std::panic::{AssertUnwindSafe, catch_unwind};

const LANGS: [Lang; 6] = [
    Lang::Spirv,
    Lang::Glsl,
    Lang::Hlsl,
    Lang::Metal,
    Lang::Wgsl,
    Lang::Dxil,
];

fn run<P: Expanded>(m: &Module<P>, names: &Names, host: &mut Host) -> Option<Report> {
    let program = Program::new(m, names).unwrap_or_else(|e| panic!("{e:?}"));
    let entry = program.entry("main").unwrap();
    let mut meter = Meter::unlimited();
    meter.begin_request(Some(1 << 22));
    dispatch(
        &program,
        entry,
        [3, 1, 1],
        host,
        &Options::default(),
        &mut meter,
    )
    .ok()
}

/// Whether the source leaves some result of the run open.
fn is_open(r: &Report) -> bool {
    [
        Event::Undefined,
        Event::ReadOutside,
        Event::WriteOutside,
        Event::DivisionByZero,
        Event::Unreachable,
    ]
    .into_iter()
    .any(|e| r.times(e) > 0)
}

/// Whether the reasons are ones that random programs are expected to have.
fn is_known(why: &str) -> bool {
    let known = [
        "E56003: a resource is used here that has never been set",
        "E56004: which resource this is",
        "E56019: which resource this is",
        "S0001: slag does not support an array of constant buffers that contain resources",
        "S0001: slag does not support the data of a parameter without a layout",
        "S0001: slag does not support the parameter 'cbs.r' without a binding",
    ];
    why.lines().all(|l| known.iter().any(|k| l.starts_with(k)))
}

fn legal(
    m: &Module<Mono>,
    names: &mut Names,
    platform: &Platform,
) -> Result<Module<Target>, String> {
    let mut m = m.clone();
    let mut diags = Diags::new();
    let layouts = slag_layout::assign(&mut m, platform, names, &mut diags);
    let new = legalize(m, &layouts, platform, names, &mut diags);
    let errors = diags.iter().filter(|d| d.severity == Severity::Error);
    let errors: String = errors
        .map(|d| format!("{}: {}\n", d.code, d.message))
        .collect();
    let Some(new) = new else {
        assert!(!errors.is_empty(), "a refusal has a reason");
        return Err(errors);
    };
    if let Ok(dir) = std::env::var("SLAG_ACTUAL") {
        std::fs::write(
            format!("{dir}/last-target.ir"),
            print(&new, names).to_string(),
        )
        .unwrap();
    }
    let problems = verify_target(&new, platform, names);
    assert!(
        problems.is_empty(),
        "{platform:?} {problems:#?}\n{}",
        print(&new, names)
    );
    Ok(new)
}

#[test]
fn random_shaders_compute_the_same_on_every_target() {
    let first = std::env::var("SLAG_FIRST_PROGRAM").map_or(1, |s| s.parse().unwrap());
    let (mut compared, mut open, mut refused) = (0, 0, 0);
    for seed in first..first + programs() {
        let options = random::Options {
            size: [6, 15, 30][seed as usize % 3],
            functions: 1 + seed as usize % 3,
            resources: seed % 2 == 0,
            shader: true,
            undefined: false,
            ..Default::default()
        };
        let mut names = Names::new();
        let mut m = random::module(seed, options, &mut names);
        let problems = verify(&m, &names);
        assert!(problems.is_empty(), "seed {seed}: {problems:#?}");
        let before = m.clone();
        let source = Source::new(&mut m, &mut names);
        let mut bound = source.bind();
        let untouched = bound.written();
        let Some(report) = run(source.m, source.names, &mut bound.host) else {
            open += 1;
            continue;
        };
        if is_open(&report) {
            open += 1;
            continue;
        }
        let wanted = bound.written();
        let lang = LANGS[seed as usize / 6 % LANGS.len()];
        let mut platform = Platform::new(lang);
        // Only these let the host choose where things are.
        // Other storage rules than scalar ones would also move the parts of what is loaded from raw buffers,
        // so the source would mean something else.
        if lang.is_khronos() && seed % 5 < 2 {
            platform.storage_rules = Some(Rules::Scalar);
            platform.constant_rules = [None, Some(Rules::Scalar)][seed as usize % 5];
        }
        let mut names = source.names.clone();
        let changed = catch_unwind(AssertUnwindSafe(|| legal(&before, &mut names, &platform)));
        let Ok(changed) = changed else {
            panic!(
                "seed {seed} {lang:?}: the passes panic\n{}",
                print(&before, &names)
            );
        };
        let new = match changed {
            Ok(new) => new,
            Err(why) => {
                assert!(is_known(&why), "seed {seed} {lang:?}: {why}");
                refused += 1;
                continue;
            }
        };
        let source = Source {
            m: source.m,
            names: &names,
            layouts: source.layouts,
        };
        let mut bound = source.bind_target(&new);
        let ran = run(&new, &names, &mut bound.host).is_some();
        assert!(ran, "seed {seed} {lang:?}: the new program does not run");
        let got = bound.written();
        let wrong = differences(&untouched, &wanted, &got);
        assert!(
            wrong.is_empty(),
            "seed {seed} {lang:?}\n{wrong}before\n{}\nafter\n{}",
            print(source.m, &names),
            print(&new, &names)
        );
        compared += 1;
    }
    println!("{compared} shaders compared, {open} without a defined result, {refused} refused");
    assert!(compared > programs() / 4, "too few shaders have a result");
}

/// The first few places that have different values.
fn differences(untouched: &Written, wanted: &Written, got: &Written) -> String {
    let mut out = String::new();
    for (k, w) in wanted {
        // A buffer that is not a parameter any more keeps what the host had put into it.
        let v = got.get(k).unwrap_or(&untouched[k]);
        if v != w && out.lines().count() < 8 {
            out += &format!("{}[{}] is {v:#x} and not {w:#x}\n", k.0, k.1);
        }
    }
    out
}
