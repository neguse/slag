//! All passes together: a shader computes the same before and after them.

use crate::common::host::{Source, Written};
use crate::common::*;
use slag_base::{Diags, Meter, Names, Severity};
use slag_interp::{Event, Host, Options, Program, Report, dispatch};
use slag_ir::*;
use slag_layout::Layouts;
use slag_passes::{Wishes, legalize};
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
        Event::MissingResource,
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
        "E56004: a resource is used here, but there is none",
        // An element of an array is replaced at an index that only the shader knows.
        "E56004: which resource this is",
        "E56019: which resource this is",
        "S0001: slag does not support an array of constant buffers that contain resources",
    ];
    why.lines().all(|l| known.iter().any(|k| l.starts_with(k)))
}

fn legal(
    m: &Module<Mono>,
    names: &mut Names,
    platform: &Platform,
) -> Result<(Module<Target>, Layouts), String> {
    let mut m = m.clone();
    let mut diags = Diags::new();
    let layouts = slag_layout::assign(&mut m, platform, names, &mut diags);
    // What has no layout is refused before the passes, and they may take any place for it.
    let new = match diags.has_errors() {
        true => None,
        false => legalize(
            m,
            &layouts,
            platform,
            &Wishes::NONE,
            &mut Room::unlimited(),
            names,
            &mut diags,
        ),
    };
    let errors = diags.iter().filter(|d| d.severity == Severity::Error);
    let errors: String = errors
        .map(|d| format!("{}: {}\n", d.code, d.message))
        .collect();
    let Some(new) = new else {
        assert!(!errors.is_empty(), "a refusal has a reason");
        return Err(errors);
    };
    assert_eq!(errors, "", "what is refused has no code");
    if let Ok(dir) = std::env::var("SLAG_ACTUAL") {
        std::fs::write(
            format!("{dir}/last-target.ir"),
            print(&new, names).to_string(),
        )
        .unwrap();
    }
    Ok((new, layouts))
}

/// `forever` keeps `main` from going on, and `set` writes to a variable of `main`.
#[test]
fn calls_disappear_when_their_results_are_not_needed_and_nothing_else_happens() {
    let source = r#"
param @o: structured<int, rw, target> in handle
fn twice(%0/x: int) -> int { %1 = var "y" : ptr<local, int>; store %1, %0; %2 = load %1 : int; %3 = add %2, %0 : int; return %3 }
fn all(%0/x: int) -> void { %1 = call twice(%0) : int; return }
fn set(%0/p: out ptr<local, int>) -> void { store %0, int(7); return }
fn forever() -> void { loop^1 () { continue^1 } step () { next^1 }; return }
fn main(%0/id: uint3 sys(SV_DispatchThreadID 0)) -> void {
  %1 = swizzle.x %0 : uint
  %2 = cast %1 : int
  %3 = call twice(%2) : int
  call all(%2)
  %4 = var "z" : ptr<local, int>
  call set(%4)
  call forever()
  %5 = load %4 : int
  %6 = load @o : structured<int, rw, target>
  %7 = buf_ptr %6, int(0) : ptr<storage, int>
  store %7, %5
  return
}
entry compute "main" main threads 1 1 1
"#;
    let (m, mut names) = read(source);
    let (new, _) = legal(&m, &mut names, &Platform::new(Lang::Wgsl)).unwrap();
    let text = print(&new, &names).to_string();
    let kept: Vec<_> = text.lines().filter(|l| l.contains("call ")).collect();
    assert_eq!(kept, ["  call set(%1)", "  call forever()"], "{text}");
}

#[test]
fn random_shaders_compute_the_same_on_every_target() {
    let first = std::env::var("SLAG_FIRST_PROGRAM").map_or(1, |s| s.parse().unwrap());
    let (mut compared, mut open, mut refused) = (0, 0, 0);
    for seed in first..first + programs() {
        let lang = LANGS[seed as usize / 6 % LANGS.len()];
        // Nobody can compare programs that read what was never set, but the passes have to come to an end with them too.
        let undefined = seed % 16 == 14;
        let has_pointers = matches!(lang, Lang::Spirv | Lang::Glsl | Lang::Metal);
        let options = random::Options {
            size: [6, 15, 30][seed as usize % 3],
            functions: 1 + seed as usize % 3,
            resources: seed % 2 == 0,
            shader: true,
            undefined,
            // No target takes an address that was never set.
            pointers: has_pointers && seed % 4 < 3 && !undefined,
            push: seed % 3 != 1,
            lists: [0, 40][(seed / 3 % 2) as usize],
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
        let report = run(source.m, source.names, &mut bound.host);
        let is_open = report.is_none_or(|r| is_open(&r));
        let wanted = bound.written();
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
        let (new, layouts) = match changed {
            Ok(done) => done,
            Err(why) => {
                assert!(is_known(&why), "seed {seed} {lang:?}: {why}");
                refused += 1;
                continue;
            }
        };
        let there = Source {
            m: source.m,
            names: &names,
            layouts,
        };
        there.check_places(&new);
        if is_open {
            open += 1;
            continue;
        }
        let source = Source {
            layouts: source.layouts,
            ..there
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
            let [v, w] = [v.bits, w.bits];
            out += &format!("{}[{}] is {v:#x} and not {w:#x}\n", k.0, k.1);
        }
    }
    out
}
