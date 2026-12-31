//! Arrays whose length follows from specialization constants, which the host sets when the program is complete.

mod common;

use common::*;
use slag::base::Meter;
use slag::ir::{Lang, Platform};
use slag::{CodeTarget, Inputs, Status, Target, interp};

/// The errors for one target, each with its line.
fn errors(lang: Lang, source: &str) -> Vec<String> {
    let mut request = match source.contains("compute") {
        true => request_to_run("main.slang"),
        false => request("main.slang"),
    };
    request.complete = true;
    let target = CodeTarget::new(Platform::new(lang));
    request.targets = [Target::Code(target)].into_iter().collect();
    let answer = session(&[("main.slang", source)]).compile(&request);
    let pages = pages(&answer);
    let mut lines = pages.lines().peekable();
    let mut found = Vec::new();
    while let Some(line) = lines.next() {
        if line.starts_with("error[") {
            let place = lines
                .peek()
                .and_then(|l| l.trim().strip_prefix("--> main.slang:"));
            let place = place.and_then(|p| p.split(':').next()).unwrap_or("nowhere");
            let code = &line[6..line.find(']').unwrap()];
            found.push(format!("{code} in line {place}"));
        }
    }
    assert_eq!(found.is_empty(), answer.status == Status::Ok, "{pages}");
    found
}

const START: &str = "[SpecializationConstant] const int COUNT = 4;
RWStructuredBuffer<float> written;
";

fn program(outside: &str, inside: &str) -> String {
    format!(
        "{START}{outside}
[shader(\"compute\")] [numthreads(1, 1, 1)] void main(uint3 id : SV_DispatchThreadID) {{
{inside}
}}"
    )
}

#[test]
fn languages_without_such_arrays_are_named() {
    let local = program("", "float a[COUNT]; a[id.x] = 1; written[0] = a[id.y];");
    let shared = program(
        "groupshared float a[COUNT];",
        "a[id.x] = 1; written[0] = a[id.y];",
    );
    let in_buffer = program("cbuffer Block { float a[COUNT]; }", "written[0] = a[id.y];");
    for lang in [Lang::Spirv, Lang::Glsl] {
        for source in [&local, &shared, &in_buffer] {
            assert_eq!(errors(lang, source), [""; 0]);
        }
    }
    assert_eq!(errors(Lang::Wgsl, &shared), [""; 0]);
    assert_eq!(errors(Lang::Wgsl, &local), ["S0506 in line 5"]);
    assert_eq!(errors(Lang::Wgsl, &in_buffer), ["S0506 in line 3"]);
    for lang in [Lang::Metal, Lang::Hlsl, Lang::Dxil] {
        assert_eq!(errors(lang, &local), ["S0506 in line 5"]);
        assert_eq!(errors(lang, &shared), ["S0506 in line 3"]);
        assert_eq!(errors(lang, &in_buffer), ["S0506 in line 3"]);
    }
}

/// Without a report, everything behind such an array would be read from a wrong place.
#[test]
fn nothing_can_be_behind_such_an_array() {
    let cases = [
        (
            "struct S { float a[COUNT]; float b; }; ConstantBuffer<S> c;",
            "written[0] = c.b;",
            "S0001 in line 3",
        ),
        (
            "struct S { int n; float a[COUNT]; }; RWStructuredBuffer<S> all;",
            "written[0] = all[1].n;",
            "S0001 in line 3",
        ),
        (
            "struct S { int n; float a[COUNT]; };\nstruct T { S s; int n; };\nConstantBuffer<T> c;",
            "written[0] = c.s.n;",
            "S0001 in line 4",
        ),
        (
            "ByteAddressBuffer raw; struct S { int n; float a[COUNT]; };",
            "S s = raw.Load<S>(0); written[0] = s.a[id.x];",
            "S0001 in line 5",
        ),
        (
            "struct S { int n; float a[COUNT]; };\nstruct P { S* p; };\n[push_constant] P pushed;",
            "written[0] = pushed.p[1].n;",
            "S0001 in line 5",
        ),
    ];
    for (outside, inside, wanted) in cases {
        let found = errors(Lang::Spirv, &program(outside, inside));
        assert!(found.iter().any(|f| f == wanted), "{outside}: {found:?}");
    }
    let stage = format!(
        "{START}struct V {{ float4 at : SV_Position; float a[COUNT] : A; }};
[shader(\"vertex\")] V main() {{ V v = {{}}; return v; }}"
    );
    assert_eq!(errors(Lang::Spirv, &stage), ["S0001 in line 4"]);
}

/// What a program writes when the host sets a constant.
fn run(source: &str, count: i32) -> Result<Vec<f32>, interp::Fault> {
    let answer = session(&[("main.slang", source)]).compile(&request_to_run("main.slang"));
    assert_eq!(answer.status, Status::Ok, "{}", pages(&answer));
    let mut host = Inputs::new(&answer.outputs[0], 0).unwrap();
    host.set("COUNT", &count.to_le_bytes()).unwrap();
    result(&mut host)
}

/// What a program writes when the host has set everything else.
fn result(host: &mut Inputs) -> Result<Vec<f32>, interp::Fault> {
    let written = host.buffer("written", &[0; 16], 0, None).unwrap().handle;
    host.run([1; 3], &interp::Options::default(), &mut Meter::unlimited())?;
    let bytes = &host.host.buffer(written).unwrap().bytes;
    let numbers = bytes
        .chunks(4)
        .map(|b| f32::from_le_bytes(b.try_into().unwrap()));
    Ok(numbers.collect())
}

#[test]
fn the_host_decides_how_long_the_arrays_are() {
    let source = program(
        "groupshared int together[COUNT * 2];
struct Mark { float x = 3; };
int length<let N : int>(int a[N]) { return N; }",
        "float a[COUNT] = {};
for (int i = 0; i < COUNT; i++) a[i] = i;
Mark marks[COUNT + 1] = {};
written[0] = a[COUNT - 1];
written[1] = length(together);
written[2] = marks[COUNT].x;",
    );
    assert_eq!(run(&source, 4).unwrap(), [3.0, 8.0, 3.0, 0.0]);
    assert_eq!(run(&source, 9).unwrap(), [8.0, 18.0, 3.0, 0.0]);
    // Two arrays can get the same type in the end, and one can get a type that is there already.
    let source = program(
        "",
        "float a[COUNT] = {}; float b[COUNT * 2 % 5] = {}; float c[3] = {};
a[id.x] = 1; b[id.x] = 2; c[id.x] = 4;
written[0] = a[id.y] + b[id.y] + c[id.y];",
    );
    assert_eq!(run(&source, 3).unwrap()[0], 7.0);
}

/// The interpreter knows the length only when it runs, and the host asks for places before that.
#[test]
fn the_host_and_the_interpreter_see_such_an_array_in_the_same_place() {
    let read = "written[0] = c.first; written[1] = c.a[0]; written[2] = c.a[COUNT - 1];";
    let fields = "float first; float a[COUNT];";
    for outside in [
        format!("struct S {{ {fields} }}; ConstantBuffer<S> c;"),
        format!("struct S {{ {fields} }}; ParameterBlock<S> c;"),
        format!("struct S {{ {fields} }}; uniform S c;"),
        format!("struct I {{ {fields} }}; struct S : I {{ }}; ConstantBuffer<S> c;"),
    ] {
        let source = program(&outside, read);
        let answer = session(&[("main.slang", &source)]).compile(&request_to_run("main.slang"));
        assert_eq!(answer.status, Status::Ok, "{}", pages(&answer));
        let mut host = Inputs::new(&answer.outputs[0], 0).unwrap();
        host.set("COUNT", &3i32.to_le_bytes()).unwrap();
        for (path, value) in [("first", 1f32), ("a[0]", 2.0), ("a[1]", 3.0), ("a[2]", 4.0)] {
            host.set(&format!("c.{path}"), &value.to_le_bytes())
                .unwrap();
        }
        assert_eq!(
            result(&mut host).unwrap()[..3],
            [1.0, 2.0, 4.0],
            "{outside}"
        );
    }
    let behind = program(
        "struct S { float a[COUNT]; float b; };\nConstantBuffer<S> c;",
        "written[0] = c.b;",
    );
    let answer = session(&[("main.slang", behind)]).compile(&request_to_run("main.slang"));
    assert_eq!(answer.status, Status::Failed);
    assert_eq!(codes(&answer), ["S0001"]);
}

#[test]
fn lengths_that_no_pipeline_can_have_do_no_harm() {
    let source = program(
        "",
        "float a[COUNT]; float b[8 / COUNT]; a[id.x] = 1; b[id.x] = 1; written[0] = 5;",
    );
    for count in [0, -1, i32::MIN] {
        assert_eq!(run(&source, count).unwrap()[0], 5.0);
    }
    assert!(run(&source, i32::MAX).is_err());
}
