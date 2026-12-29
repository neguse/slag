//! How much memory a session takes, and that it stops where the host wants it to.

mod common;

use common::*;
use slag::ir::{Lang, Platform, Stage};
use slag::{Answer, CodeTarget, Limits, Request, Session, Status, Target};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::fmt::Write;

/// Counts what each thread has on its own, because tests run side by side.
struct Counting;

#[global_allocator]
static COUNTING: Counting = Counting;

thread_local! {
    static USED: Cell<isize> = const { Cell::new(0) };
    static LARGEST: Cell<isize> = const { Cell::new(0) };
}

fn count(change: isize) {
    // A thread that ends still frees memory after its variables are gone.
    let _ = USED.try_with(|used| {
        let now = used.get() + change;
        used.set(now);
        LARGEST.set(LARGEST.get().max(now));
    });
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        count(l.size() as isize);
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        count(-(l.size() as isize));
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        count(l.size() as isize);
        unsafe { System.alloc_zeroed(l) }
    }
    // A list that grows can be there twice for a moment.
    unsafe fn realloc(&self, p: *mut u8, l: Layout, size: usize) -> *mut u8 {
        count(size as isize);
        count(-(l.size() as isize));
        unsafe { System.realloc(p, l, size) }
    }
}

fn request_for(lang: Lang, bytes: Option<u64>) -> Request {
    let mut r = request("main.slang");
    r.targets[0] = Target::Code(CodeTarget::new(Platform::new(lang)));
    r.limits = Limits {
        bytes_per_session: bytes,
        ..Limits::default()
    };
    r
}

/// Compiles, and gives the most memory that was in use meanwhile.
fn measured(s: &mut Session, r: &Request, before: isize) -> (Answer, u64) {
    LARGEST.set(USED.get());
    let a = s.compile(r);
    (a, (LARGEST.get() - before) as u64)
}

const HEAD: &str =
    "[shader(\"compute\")] [numthreads(1, 1, 1)] void main(uint3 id : SV_DispatchThreadID)";

/// Each struct has the one before it twice.
fn structs(name: &str, first: &str, count: usize) -> String {
    let mut s = format!("struct {name}0 {{ {first} }};\n");
    for i in 1..count {
        let last = i - 1;
        writeln!(s, "struct {name}{i} {{ {name}{last} x; {name}{last} y; }};").unwrap();
    }
    s
}
fn lines(count: usize, line: impl Fn(usize) -> String) -> String {
    (0..count).map(line).collect()
}

/// Files of a few kilobytes that ask for much more memory than others, each in another part of the compiler.
fn growing() -> Vec<(&'static str, String)> {
    let small = |i: usize| format!("#define A{i} A{} A{}\n", i - 1, i - 1);
    let macros = lines(20, |i| small(i + 1));
    let name = "a".repeat(20_000);
    let shares = lines(12, |i| small(i + 1));
    let derivatives = lines(12, |i| {
        let next = i + 1;
        format!(
            "[Differentiable] float f{next}(float x) {{ return fwd_diff(f{i})(diffPair(x, 1.0)).d; }}\n"
        )
    });
    let sines = lines(300, |i| format!("+ sin((each v).toFloat() * {i}.0)"));
    let twice = lines(17, |i| {
        let next = i + 1;
        format!("[ForceInline] float f{next}(float x) {{ return f{i}(x) + f{i}(x * 1.5); }}\n")
    });
    let choices = lines(14, |i| {
        let next = i + 1;
        format!(
            "Texture2D<float> f{next}(Texture2D<float> x, Texture2D<float> y, uint i) {{ return f{i}(f{i}(x, y, i + 1), f{i}(y, x, i + 2), i); }}\n"
        )
    });
    let values = lines(250, |i| {
        format!("{} float(id.x) + {i}", if i == 0 { "" } else { "," })
    });
    vec![
        (
            "macros",
            format!(
                "#define A0 (id.x + 1) *\n{macros}RWStructuredBuffer<uint> b;\n{HEAD} {{ b[0] = A20 1; }}"
            ),
        ),
        (
            "names",
            format!(
                "#define N {name}\n#define A0 N += N; N += N;\n{shares}RWStructuredBuffer<float> b;\n{HEAD} {{ float N = b[1]; A12 b[0] = N; }}"
            ),
        ),
        (
            "one long function",
            format!(
                "RWStructuredBuffer<float4x4> b;\n{HEAD} {{\n{}}}",
                lines(6000, |i| format!("b[{i}] = b[id.x + {i}] * 2.0;\n"))
            ),
        ),
        (
            "one long list",
            format!(
                "static const int t[] = {{ {} }};\nRWStructuredBuffer<int> b;\n{HEAD} {{ b[0] = t[id.x]; }}",
                lines(60_000, |i| format!("{}, ", i % 97))
            ),
        ),
        (
            "derivatives",
            format!(
                "RWStructuredBuffer<float> b;\n[Differentiable] float f0(float x) {{ return sin(x) * exp(x) + x * x * cos(x); }}\n{derivatives}{HEAD} {{ b[0] = f12(id.x); }}"
            ),
        ),
        (
            "packs",
            format!(
                "RWStructuredBuffer<float> b;\nfloat g<each T : IFloat>(expand each T v) {{ float s = 0; expand s += (0.0 {sines}); return s; }}\n{HEAD} {{ b[0] = g({values}); }}"
            ),
        ),
        (
            "functions in the place of their calls",
            format!(
                "RWStructuredBuffer<float> b;\n[ForceInline] float f0(float x) {{ return sin(x); }}\n{twice}{HEAD} {{ b[0] = f17(id.x); }}"
            ),
        ),
        (
            "functions that choose textures",
            format!(
                "RWStructuredBuffer<float> b; Texture2D<float> s, t;\nTexture2D<float> f0(Texture2D<float> x, Texture2D<float> y, uint i) {{ return i > 3 ? x : y; }}\n{choices}{HEAD} {{ b[0] = f14(s, t, 1)[id.xy]; }}"
            ),
        ),
        (
            "loops that are written out",
            format!(
                "RWStructuredBuffer<float> b;\n{HEAD} {{ float s = 0;\n[ForceUnroll] for (int i = 0; i < 64; i++) [ForceUnroll] for (int j = 0; j < 64; j++) {{ s += sin(s * i + j); s += cos(s * j + i); }}\nb[0] = s; }}"
            ),
        ),
        (
            "structs in memory",
            format!(
                "{}RWStructuredBuffer<S11> b;\n{HEAD} {{\n{}}}",
                structs("S", "bool a; float3 b; int c;", 12),
                lines(100, |i| format!("b[id.x + {i}] = b[id.y + {i}];\n"))
            ),
        ),
        (
            "bits of structs",
            format!(
                "{}{}RWStructuredBuffer<S10> b; RWStructuredBuffer<T10> c;\n{HEAD} {{\n{}}}",
                structs("S", "uint a; float b; uint c; int d;", 11),
                structs("T", "float4 a;", 11),
                lines(100, |i| format!(
                    "c[id.x + {i}] = bit_cast<T10>(b[id.y + {i}]);\n"
                ))
            ),
        ),
        (
            "copies of variables",
            format!(
                "{}RWStructuredBuffer<float> b;\n{HEAD} {{\nS11 v[2] = {{}};\n{}b[0] = v[1].{}b;\n}}",
                structs("S", "float a; float b;", 12),
                lines(200, |i| format!(
                    "v[id.x & 1].{}a = {i}; v[0] = v[id.y & 1];\n",
                    "x.".repeat(11)
                )),
                "x.".repeat(11)
            ),
        ),
    ]
}

/// Programs as people write them, each in all kinds of output.
///
/// If each had one language by its place in the folder, a new page would give all behind it another one.
fn usual() -> Vec<(String, Lang, String)> {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/targets");
    let mut pages: Vec<_> = std::fs::read_dir(folder)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "slang"))
        .collect();
    pages.sort();
    let langs = [Lang::Spirv, Lang::Metal, Lang::Dxil];
    let with_text = |p: std::path::PathBuf| {
        let text = std::fs::read_to_string(&p).unwrap();
        langs.map(|lang| (p.display().to_string(), lang, text.clone()))
    };
    // Only DXIL copies a long array number by number.
    let is_long =
        |(_, lang, text): &(String, Lang, String)| *lang == Lang::Dxil && text.contains("[5000]");
    let all = pages.into_iter().flat_map(with_text);
    all.filter(|page| !is_long(page)).collect()
}

/// A host sets a limit by what a session says, so this has to be what the session really has.
///
/// A table that nobody counts shows here as soon as one of the programs puts more than a little into it.
#[test]
fn a_session_knows_how_much_it_holds() {
    let long = growing().into_iter().take(4);
    let long = long.map(|(name, text)| (name.to_string(), Lang::Spirv, text));
    for (name, lang, text) in &usual().into_iter().chain(long).collect::<Vec<_>>() {
        let r = request_for(*lang, None);
        let before = USED.get();
        let mut s = Session::new();
        s.provide("main.slang", "", text);
        drop(s.compile(&r));
        let held = (USED.get() - before) as usize;
        let said = s.bytes();
        assert!(said <= held, "{name}: {said} of {held}");
        assert!(held - said <= held / 500 + 500, "{name}: {said} of {held}");
    }
}

/// A host that asks between two calls sees the number that the limit is compared with.
#[test]
fn a_limit_counts_what_a_session_says() {
    for (name, lang, text) in usual().into_iter().step_by(5) {
        let mut r = request_for(lang, None);
        r.limits.work_per_call = Some(300);
        let mut s = session(&[("main.slang", &text)]);
        let mut most = 0;
        while s.compile(&r).status == Status::Paused {
            most = most.max(s.bytes() as u64);
        }
        if most == 0 {
            continue;
        }
        r.limits.bytes_per_session = Some(most);
        let mut s = session(&[("main.slang", &text)]);
        let end = loop {
            let held = s.bytes() as u64;
            match s.compile(&r).status {
                Status::Paused => assert!(held < most, "{name}"),
                end => break end,
            }
        };
        assert_eq!(end, Status::Limit, "{name}");
    }
}

/// So the shaders that a host knows tell it which limit it needs.
#[test]
fn three_times_of_what_a_session_says_is_enough() {
    for (name, lang, text) in usual() {
        let mut s = session(&[("main.slang", &text)]);
        let whole = s.compile(&request_for(lang, None));
        let r = request_for(lang, Some(3 * s.bytes() as u64));
        let a = session(&[("main.slang", &text)]).compile(&r);
        assert_same(&a, &whole, &name);
    }
}

#[test]
fn a_limit_holds_for_programs_that_grow() {
    const LIMIT: u64 = 6 << 20;
    for (name, text) in growing() {
        for lang in [Lang::Spirv, Lang::Metal, Lang::Dxil] {
            let before = USED.get();
            let mut s = Session::new();
            s.provide("main.slang", "", &text);
            let (a, largest) = measured(&mut s, &request_for(lang, Some(LIMIT)), before);
            // Only DXIL copies such variables number by number.
            if name != "copies of variables" || lang == Lang::Dxil {
                assert_eq!(a.status, Status::Limit, "{name} for {lang:?}");
                assert!(a.messages.is_empty(), "{name}: {}", pages(&a));
            }
            // A list that grows is there twice for a moment, so there can be more than the limit then.
            assert!(largest < LIMIT * 5 / 2, "{name} for {lang:?}: {largest}");
            assert!(s.bytes() as u64 <= LIMIT, "{name} for {lang:?}");
        }
    }
}

/// What the session has is of no use to the host any more after the limit, but the session itself is.
#[test]
fn a_session_can_go_on_after_its_limit() {
    let small = format!("RWStructuredBuffer<uint> b;\n{HEAD} {{ b[0] = id.x; }}");
    let (_, large) = growing()
        .into_iter()
        .find(|g| g.0 == "one long function")
        .unwrap();
    let mut alone = session(&[("main.slang", &large)]);
    let whole = alone.compile(&request_for(Lang::Spirv, None));
    assert_eq!(whole.status, Status::Ok, "{}", pages(&whole));

    let mut s = session(&[("main.slang", &large)]);
    let few = request_for(Lang::Spirv, Some(3 << 20));
    assert_eq!(s.compile(&few).status, Status::Limit);
    assert_eq!(s.compile(&few).status, Status::Limit);
    let more = request_for(Lang::Spirv, Some(100 << 20));
    let a = s.compile(&more);
    assert_eq!(a.status, Status::Ok, "{}", pages(&a));
    assert!(a.outputs[0].code[0].bytes() == whole.outputs[0].code[0].bytes());

    s.provide("main.slang", "", &small);
    let a = s.compile(&few);
    assert_eq!(a.status, Status::Ok, "{}", pages(&a));
    assert!((s.bytes() as u64) < 3 << 20);
}

/// The interpreter gets a copy of the program, and it says itself how much memory the program may use.
#[test]
fn a_limit_also_holds_for_the_interpreter() {
    let (_, text) = growing().into_iter().find(|g| g.0 == "packs").unwrap();
    let mut r = request_to_run("main.slang");
    r.entries[0].stage = Some(Stage::Compute);
    r.limits.bytes_per_session = Some(6 << 20);
    let a = session(&[("main.slang", text)]).compile(&r);
    assert_eq!(a.status, Status::Limit);
}
