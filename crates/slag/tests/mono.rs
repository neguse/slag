//! The back half alone makes the same code from the text of a program as the whole compiler from its sources.

use crate::common;
use slag::base::{List, Severity};
use slag::ir::{Lang, Platform};
use slag::{
    Answer, Code, CodeTarget, EntryRequest, Output, Request, Session, Status, Target, compile_mono,
};
use std::collections::BTreeSet;

/// The numbers of messages about variables that nothing has set, as in `told.rs`.
const UNSET: [&str; 5] = ["E41015", "E41016", "E41017", "E41018", "E41035"];

/// A target that also gives the text.
fn telling(lang: Lang) -> CodeTarget {
    CodeTarget {
        tells_mono: true,
        ..CodeTarget::new(Platform::new(lang))
    }
}

/// Everything in an output that comes from the back half, as lines.
fn seen(o: &Output) -> String {
    let json = o.reflection.as_ref().and_then(|r| r.json());
    let mut out = format!("{:?}, blank: {}\n", o.status, o.is_blank);
    for text in json.iter().chain(&o.mono) {
        out += text;
    }
    for code in o.code.iter().chain(&o.descriptions) {
        out += &match code {
            Code::Text(text) => text.to_string(),
            code => format!("{:?}\n", code.bytes()),
        };
    }
    out
}

/// The numbers of the messages with their severity.
/// Several about one place are one message, and a text has no places, so how often a number comes says nothing.
fn said(a: &Answer) -> BTreeSet<(Severity, String)> {
    let all = a.messages.iter();
    all.map(|m| (m.severity, m.code.to_string())).collect()
}

/// Compiles a program for a language as a whole and from its text, and compares everything that comes out.
/// `None` when the front half has refused it.
fn both_ways(session: &mut Session, name: &str, request: &Request, lang: Lang) -> Option<Status> {
    let request = Request {
        targets: List::from([Target::Code(telling(lang))]),
        ..request.clone()
    };
    let first = session.compile(&request);
    let Some(text) = &first.outputs[0].mono else {
        assert_eq!(first.status, Status::Failed);
        return None;
    };
    let second = compile_mono("a.mono-ir", text, &request);
    let place = format!("{name} for {}", lang.name());
    let pages = common::pages(&second);
    let (a, b) = (seen(&first.outputs[0]), seen(&second.outputs[0]));
    if a != b {
        let line = a.lines().zip(b.lines()).find(|(a, b)| a != b);
        panic!("{place}: {line:?}\n{pages}");
    }
    assert_eq!(first.status, second.status, "{place}: {pages}");
    let (whole, half) = (said(&first), said(&second));
    if !half.is_superset(&whole) {
        // What the front half has said does not come again.
        // It says everything before it gives a program to layout.
        let mut only_front = telling(lang);
        only_front.only_layout = true;
        let front = said(&session.compile(&Request {
            targets: List::from([Target::Code(only_front)]),
            ..request
        }));
        let mut lost = whole.difference(&half);
        let lost = lost.find(|n| !front.contains(*n));
        assert_eq!(lost, None, "{place}: this is not said any more");
    }
    // An error takes the place of a warning with its number, and without places each of them stands for itself.
    // When the front half has named a variable that nothing sets, the source leaves out what the passes say about its resources.
    let is_named = whole.iter().any(|(_, code)| UNSET.contains(&code.as_str()));
    let is_hidden = |(severity, code): &&(Severity, String)| {
        let is_about_it = *severity == Severity::Warning && code == "E41016";
        is_named && is_about_it || whole.contains(&(Severity::Error, code.clone()))
    };
    let new = half.difference(&whole).find(|n| !is_hidden(n));
    assert_eq!(new, None, "{place}: only the text leads to this\n{pages}");
    Some(first.status)
}

fn languages() -> impl Iterator<Item = Lang> {
    Lang::ALL.into_iter().filter(|l| *l != Lang::Interp)
}

#[test]
fn the_text_of_a_program_gives_the_same_code() {
    let (mut same, mut refused) = (0, 0);
    for folder in ["programs", "targets", "reflection", "messages"] {
        let whole = |file: &str, _: &str| Request {
            complete: true,
            experimental: true,
            ..common::request(file)
        };
        common::for_all(folder, whole, |files, request| {
            let mut session = common::session(files);
            for lang in languages() {
                match both_ways(&mut session, &files[0].0, request, lang) {
                    Some(Status::Ok) => same += 1,
                    Some(_) => refused += 1,
                    None => {}
                }
            }
        });
    }
    assert!(same > 500 && refused > 100, "{same} and {refused}");
}

/// In the source, the place of a declaration tells these things apart, and the text has no places.
#[test]
fn a_text_says_what_only_the_source_could_tell() {
    let programs = [
        // Only the first value of a `static` variable must not come from code of the target.
        "Texture2D<float4> one;
Texture2D<float4> other;
RWStructuredBuffer<float4> all;
static Texture2D<float4> now;
int raw(int x) { __target_switch { default: __intrinsic_asm \"($0)\"; } }
Texture2D<float4> choose(int x) { int y = raw(x); return other; }
[shader(\"compute\")]
[numthreads(1, 1, 1)]
void main(uint3 id: SV_DispatchThreadID) {
    now = choose(id.x);
    all[0] = now[id.xy];
}",
        // Two sizes from the host are two, although no place tells them apart.
        "[SpecializationConstant] const int wide = 4;
RWStructuredBuffer<int> all;
int size() { return WorkgroupSize().x; }
[shader(\"compute\")]
[numthreads(wide, 1, 1)]
void first() { all[0] = size(); }
[shader(\"compute\")]
[numthreads(wide, 1, 1)]
void second() { all[1] = size(); }",
        // A struct of the program looks like the one that stands for a texture with its own sampler.
        "struct Three { Texture2D map; SamplerState smooth; SamplerComparisonState compared; }
RWStructuredBuffer<float4> all;
float4 read(Three three) { return three.map.SampleLevel(three.smooth, 0.5, 0); }
[shader(\"compute\")]
[numthreads(1, 1, 1)]
void main() {
    Three three;
    all[0] = read(three);
}",
        // The front half names the variable, so that nothing else is said about its texture.
        "static Texture2D<float4> never;
RWStructuredBuffer<float4> all;
[shader(\"compute\")]
[numthreads(1, 1, 1)]
void main() { all[0] = never.Load(int3(0)); }",
    ];
    for source in programs {
        let mut session = common::session(&[("a.slang", source)]);
        let mut request = common::request("a.slang");
        request.complete = true;
        let made = languages().filter(|&l| both_ways(&mut session, source, &request, l).is_some());
        assert!(made.count() > 3, "{source}");
    }
}

/// Only what a stage exchanges with others has to be of the type that its semantic asks for.
#[test]
fn data_of_a_program_can_have_any_semantic() {
    for factor in ["Part edges[2]", "float2x3 edges", "float2x3 edges[2]"] {
        let source = format!(
            "struct Part {{ float x; }}
struct Factors {{ {factor} : SV_TessFactor; float inside : SV_InsideTessFactor; }}
RWStructuredBuffer<Factors> all;
[noinline] float change(inout Factors f, {factor} : SV_TessFactor) {{ f.edges = edges; return f.inside; }}
[shader(\"compute\")]
[numthreads(1, 1, 1)]
void run(uint3 id : SV_DispatchThreadID)
{{
    Factors f = all[id.y];
    f.inside = change(f, all[id.z].edges);
    all[id.x] = f;
}}"
        );
        let mut session = common::session(&[("a.slang", &source)]);
        let request = common::request("a.slang");
        for lang in languages() {
            let status = both_ways(&mut session, factor, &request, lang);
            assert_eq!(status, Some(Status::Ok), "{factor} for {}", lang.name());
        }
    }
}

/// A function that several entry points call names the size of their groups where all of them have one.
/// When the host sets it, that is so for the copies of a generic function, and not for functions that each ask for it.
///
/// One code cannot have two entry points with a name, but Metal has `main` for itself, so there each of the copies gets another one.
#[test]
fn copies_of_an_entry_point_have_one_size_of_a_group() {
    let start = "[SpecializationConstant] const int wide = 4;
RWStructuredBuffer<int> all;
interface I { static int at(); }
struct A : I { static int at() { return 1; } }
struct B : I { static int at() { return 2; } }
int size() { return WorkgroupSize().x; }
";
    let copies = "[shader(\"compute\")]
[numthreads(wide, 1, 1)]
void main<T : I>() { all[T::at()] = size(); }";
    let two = "[shader(\"compute\")]
[numthreads(wide, 1, 1)]
void one() { all[1] = size(); }
[shader(\"compute\")]
[numthreads(wide, 1, 1)]
void two() { all[2] = size(); }";
    let one_size = "return int3(uint3(uint(wide_0), 1U, 1U)).x;";
    let own_sizes = "return int3(*group_size_0).x;";
    for (rest, entries, said) in [
        (copies, [("main", "A"), ("main", "B")], one_size),
        (two, [("one", ""), ("two", "")], own_sizes),
    ] {
        let source = format!("{start}{rest}");
        let mut session = common::session(&[("a.slang", &source)]);
        let mut request = common::request("a.slang");
        for (name, argument) in entries {
            let arguments = Some(argument).filter(|a| !a.is_empty());
            request.entries.push(EntryRequest {
                module: 0,
                name: name.into(),
                stage: None,
                arguments: arguments.into_iter().map(|a| a.into()).collect(),
            });
        }
        let made = languages().filter(|&l| both_ways(&mut session, rest, &request, l).is_some());
        assert!(made.count() > 2, "{rest}");
        request.targets = List::from([Target::Code(telling(Lang::Metal))]);
        let answer = session.compile(&request);
        let Some(Code::Text(code)) = answer.outputs[0].code.first() else {
            panic!("no code: {}", common::pages(&answer));
        };
        assert!(code.contains(said), "{code}");
    }
}

/// Each of these is true of every program that the front half gives away, and the passes count on it.
/// It stops being true while they work, so that the verifier alone cannot ask for it.
#[test]
fn what_the_front_half_never_writes_is_refused() {
    let request = Request {
        complete: true,
        experimental: true,
        targets: List::from([Target::Code(telling(Lang::Hlsl))]),
        ..Request::default()
    };
    let mut asked = common::request("a.slang");
    asked.targets = request.targets.clone();
    let mut session = common::session(&[("a.slang", "")]);
    let made = session.compile(&asked);
    let first = made.outputs[0].mono.as_ref().expect("a text");
    let first = first.lines().next().unwrap();
    let whole = "
param @flat: tex<2d, float4> in handle
param @smooth: sampler in handle
param @many: float in uniform
shared @sum: uint in shared
shared @other: uint in shared
static @count: uint in private = uint(0)
fn change(%0/x: inout ptr<local, uint>, %1/y: ref ptr<shared, uint>) -> void {
  store %0, uint(1)
  return
}
fn main(%0/at: float2 sys(SV_Position 0)) -> void {
  %1/x = var \"x\" : ptr<local, uint>
  store %1, uint(0)
  call change(%1, @other)
  %2 = load @flat : tex<2d, float4>
  %3 = load @smooth : sampler
  %4, %5 = tex_sample.zero.status %2, %3, %0 : float4, uint
  %6 = load @sum : uint
  return
}
entry fragment \"main\" main
";
    let refused = |old: &str, new: &str| {
        assert!(whole.contains(old), "{old}");
        let text = format!("{first}{}", whole.replacen(old, new, 1));
        let answer = compile_mono("a.mono-ir", &text, &request);
        common::pages(&answer)
    };
    let said = refused("", "");
    assert!(!said.contains("S0401") && !said.contains("S0400"), "{said}");
    let memory = "it cannot be in this memory";
    let nothing = "it holds nothing that a program can keep";
    let address = "a constant is an address, but not one that a program can keep";
    for (old, new, problem) in [
        (
            "param @many: float in uniform",
            "param @many: float in uniform
struct Two { a: float[0], a: float }",
            "two fields have the name 'a'",
        ),
        (
            "param @many: float in uniform",
            "param @many: float in handle",
            memory,
        ),
        (
            "param @many: float in uniform",
            "param @many: ptr<storage, float> in uniform",
            nothing,
        ),
        (
            "param @many: float in uniform",
            "param @many: void in uniform",
            nothing,
        ),
        (
            "@smooth: sampler in handle",
            "@smooth: sampler in uniform",
            memory,
        ),
        (
            "shared @sum: uint in shared",
            "shared @sum: uint in private",
            memory,
        ),
        (
            "static @count: uint in private",
            "static @count: uint in uniform",
            memory,
        ),
        (
            "static @count: uint in private = uint(0)",
            "input @count: uint in input",
            memory,
        ),
        (
            "store %1, uint(0)",
            "store zero<ptr<local, uint>>, uint(0)",
            address,
        ),
        (
            "store %1, uint(0)",
            "store undef<ptr<private, uint>>, uint(0)",
            address,
        ),
        (
            "%1/y: ref ptr<shared, uint>",
            "%1/y: inout ptr<shared, uint>",
            "function change: a parameter that is given back is not in a variable of the caller",
        ),
        (
            "store %1, uint(0)",
            "end_strip",
            "function main: 'end_strip' names no stream, which the front half never writes",
        ),
        (
            "float4, uint",
            "float4, bool",
            "function main: 'tex_sample' gives its status as a 'bool', which the front half never writes",
        ),
        (
            "entry fragment \"main\" main",
            "entry fragment \"main\" main setup(fours by_model)",
            "entry point main: 'fours by_model' leaves the quads to the shader model, which the front half never writes",
        ),
    ] {
        let said = refused(old, new);
        assert!(
            said.starts_with("error[S0401]") && said.contains(problem),
            "{new}: {said}"
        );
    }
}

/// Whoever wrote the block can change the name, so the message says what the front half says about it.
#[test]
fn an_unknown_set_of_instructions_is_refused_as_in_a_source() {
    let source = |set: &str| {
        format!(
            "RWStructuredBuffer<float> all;
[shader(\"compute\")]
[numthreads(1, 1, 1)]
void main() {{
    float x = all[0];
    all[1] = spirv_asm {{
        %set = OpExtInstImport \"{set}\";
        result:$$float = OpExtInst %set 31 $x
    }};
}}
"
        )
    };
    let request = Request {
        targets: List::from([Target::Code(telling(Lang::Spirv))]),
        ..common::request("a.slang")
    };
    let compile = |set: &str| {
        let mut session = common::session(&[("a.slang", source(set))]);
        session.compile(&request)
    };
    let known = compile("GLSL.std.450");
    let text = known.outputs[0].mono.as_ref().expect("a text");
    assert!(text.contains("GLSL.std.450"), "{text}");
    let text = text.replace("GLSL.std.450", "GLSL.std.451");
    let answer = compile_mono("a.mono-ir", &text, &request);
    assert_eq!(answer.status, Status::Failed);
    assert_eq!(said(&answer), said(&compile("GLSL.std.451")));
    assert_eq!(common::codes(&answer), ["S0202"]);
}

/// The limits of a request hold for a text as well.
/// A host that takes texts from others would otherwise have none.
#[test]
fn a_text_cannot_take_more_memory_than_the_host_allows() {
    let source = "RWStructuredBuffer<uint> all;
[shader(\"compute\")]
[numthreads(1, 1, 1)]
void main(uint3 id: SV_DispatchThreadID) { all[id.x] = id.y; }";
    let mut request = Request {
        targets: List::from([Target::Code(telling(Lang::Hlsl))]),
        ..common::request("a.slang")
    };
    let first = common::session(&[("a.slang", source)]).compile(&request);
    let text = first.outputs[0].mono.as_ref().expect("a text");
    for (bytes, status) in [(1 << 26, Status::Ok), (1 << 8, Status::Limit)] {
        request.limits.bytes_per_session = Some(bytes);
        let answer = compile_mono("a.mono-ir", text, &request);
        assert_eq!(answer.status, status, "{bytes}");
        assert_eq!(answer.outputs[0].code.is_empty(), status != Status::Ok);
    }
}
