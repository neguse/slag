//! What a user is told about shaders that make vertices.

mod common;

use common::*;
use slag::base::List;
use slag::ir::{Lang, Platform, Stage};
use slag::{CodeTarget, EntryRequest, Target};

/// The numbers and lines of all messages for the entry point `run`.
fn said(stage: Stage, lang: Lang, source: &str) -> Vec<String> {
    let mut r = request("m.slang");
    r.entries.push(EntryRequest {
        module: 0,
        name: text("run"),
        stage: Some(stage),
        arguments: List::new(),
    });
    r.targets = List::from([Target::Code(CodeTarget::new(Platform::new(lang)))]);
    let answer = session(&[("m.slang", source)]).compile(&r);
    let line = |page: &str| {
        let place = page.split("m.slang:").nth(1).unwrap_or("0:");
        place.split(':').next().unwrap().to_string()
    };
    let one = |m: &slag::Message| format!("{} {}", m.code, line(&m.page));
    answer.messages.iter().map(one).collect()
}

const MESH: &str = "struct V { float4 place : SV_Position; float2 uv : UV; }
";

#[test]
fn a_mesh_says_what_it_makes() {
    let check = |head: &str, params: &str, expected: &[&str]| {
        let source = format!("{MESH}{head}\n[numthreads(1, 1, 1)]\nvoid run({params}) {{}}\n");
        assert_eq!(
            said(Stage::Mesh, Lang::Spirv, &source),
            expected,
            "{source}"
        );
    };
    let topology = "[outputtopology(\"triangle\")]";
    let (vertices, numbers) = ("out vertices V v[3]", "out indices uint3 n[1]");
    let both = format!("{vertices}, {numbers}");
    check(topology, &both, &[]);
    check("", &both, &["E38047 4"]);
    check("[outputtopology(\"square\")]", &both, &["E50060 2"]);
    check(topology, vertices, &["E38048 4"]);
    check(
        topology,
        &format!("out vertices V v, {numbers}"),
        &["E38048 4", "E54002 4"],
    );
    check(
        topology,
        &format!("out vertices V v[], {numbers}"),
        &["E38048 4", "E54003 4"],
    );
    check(
        topology,
        &format!("vertices V v[3], {numbers}"),
        &["E54001 4"],
    );
    let twice = format!("out vertices OutputVertices<V, 3> v, {numbers}");
    check(topology, &twice, &["E54004 4"]);
}

/// Direct3D has no meshes of points.
#[test]
fn points_of_a_mesh_depend_on_the_target() {
    let source = format!(
        "{MESH}[outputtopology(\"point\")]
[numthreads(1, 1, 1)]
void run(out vertices V v[3], out indices uint n[1]) {{}}"
    );
    assert_eq!(said(Stage::Mesh, Lang::Hlsl, &source), ["E50060 2"]);
    assert_eq!(said(Stage::Mesh, Lang::Metal, &source), [""; 0]);
}

/// The hardware keeps what a mesh shader has written to itself.
#[test]
fn what_a_mesh_has_given_cannot_be_read() {
    let source = "struct V { float4 place : SV_Position; float2 uv : UV; [mutating] void reset() { uv = 0; } }
[outputtopology(\"triangle\")]
[numthreads(1, 1, 1)]
void run(out vertices V v[3], out indices uint3 n[1])
{
    v[0].uv = 1;
    v[1].uv = v[0].uv;
    v[2].uv += 1;
    v[2].reset();
}";
    // A method gets a copy of the whole vertex, which it changes.
    let expected = ["E54005 7", "E54005 8", "E54005 9"];
    for lang in [Lang::Spirv, Lang::Hlsl, Lang::Metal, Lang::Glsl] {
        assert_eq!(said(Stage::Mesh, lang, source), expected, "{lang:?}");
    }
}

/// Metal takes a vertex only as a whole.
#[test]
fn metal_takes_no_part_of_a_vertex() {
    let source = format!(
        "{MESH}[outputtopology(\"triangle\")]
[numthreads(1, 1, 1)]
void run(out vertices V v[3], out indices uint3 n[1])
{{
    v[0].uv = 1;
}}"
    );
    assert_eq!(said(Stage::Mesh, Lang::Metal, &source), ["E56104 6"]);
    assert_eq!(said(Stage::Mesh, Lang::Spirv, &source), [""; 0]);
}

/// The compiler of DirectX crashes when a shader writes a part of a matrix.
#[test]
fn some_parts_of_a_vertex_cannot_be_written() {
    let source = "struct V { float4 place : SV_Position; row_major float3x2 m : M; }
[outputtopology(\"triangle\")]
[numthreads(3, 1, 1)]
void run(uint i : SV_GroupIndex, out vertices V v[3], out indices uint3 n[1])
{
    v[i].m[1] = 1;
    v[i].m[1].y = 1;
}";
    assert_eq!(
        said(Stage::Mesh, Lang::Hlsl, source),
        ["S0001 6", "S0001 7"]
    );
    assert_eq!(said(Stage::Mesh, Lang::Spirv, source), [""; 0]);
    let chosen = source.replace("m[1]", "m[i]");
    assert_eq!(said(Stage::Mesh, Lang::Glsl, &chosen), [""; 0]);
}

#[test]
fn a_geometry_shader_says_where_its_vertices_go() {
    let check = |head: &str, params: &str, lang: Lang, expected: &[&str]| {
        let source = format!("{MESH}{head}\nvoid run({params}) {{}}\n");
        assert_eq!(said(Stage::Geometry, lang, &source), expected, "{source}");
    };
    let (most, from) = ("[maxvertexcount(3)]", "triangle V v[3]");
    let both = format!("{from}, inout TriangleStream<V> s");
    check(most, &both, Lang::Spirv, &[]);
    check("", &both, Lang::Spirv, &["E38046 3"]);
    check(most, from, Lang::Spirv, &["E38045 3"]);
    check(most, &both, Lang::Metal, &["E36107 3"]);
}

#[test]
fn streams_belong_to_the_geometry_stage() {
    let source = format!("{MESH}float4 run(inout PointStream<V> s) : SV_Target {{ return 0; }}");
    assert_eq!(said(Stage::Fragment, Lang::Spirv, &source), ["E38050 2"]);
}

#[test]
fn a_patch_says_how_it_is_divided() {
    let check = |domain: &str, way: &str, order: &str, factors: u32, expected: &[&str]| {
        let source = format!(
            "{MESH}struct F {{ float e[{factors}] : SV_TessFactor; float i : SV_InsideTessFactor; }}
F divide() {{ F f = {{}}; return f; }}
[domain(\"{domain}\")]
[partitioning(\"{way}\")]
[outputtopology(\"{order}\")]
[outputcontrolpoints(3)]
[patchconstantfunc(\"divide\")]
V run(InputPatch<V, 3> v, uint i : SV_OutputControlPointID) {{ return v[i]; }}"
        );
        assert_eq!(
            said(Stage::Hull, Lang::Spirv, &source),
            expected,
            "{source}"
        );
    };
    check("tri", "integer", "triangle_cw", 3, &[]);
    check("cube", "integer", "triangle_cw", 3, &["S0800 4"]);
    check("tri", "half", "triangle_cw", 3, &["E57003 5"]);
    check("tri", "integer", "square", 3, &["E50061 6"]);
    check("tri", "integer", "triangle_cw", 5, &["E30024 2"]);
}

/// Direct3D passes on such values like others, and Vulkan has them only for vertices.
#[test]
fn a_patch_has_no_position() {
    let source = "struct V { float4 place : SV_Position; }
struct F { float e[3] : SV_TessFactor; float i : SV_InsideTessFactor; float far : SV_ClipDistance; }
F divide() { F f = {}; return f; }
[domain(\"tri\")] [partitioning(\"integer\")] [outputtopology(\"triangle_cw\")] [outputcontrolpoints(3)]
[patchconstantfunc(\"divide\")]
V run(InputPatch<V, 3> v, uint i : SV_OutputControlPointID) { return v[i]; }";
    assert_eq!(said(Stage::Hull, Lang::Spirv, source), ["E55202 2"]);
    assert_eq!(said(Stage::Hull, Lang::Hlsl, source), [""; 0]);
}

#[test]
fn a_hull_shader_names_a_function_that_exists() {
    let source = format!(
        "{MESH}[domain(\"tri\")] [partitioning(\"integer\")] [outputtopology(\"line\")] [outputcontrolpoints(3)]
[patchconstantfunc(\"nowhere\")]
V run(InputPatch<V, 3> v, uint i : SV_OutputControlPointID) {{ return v[i]; }}"
    );
    assert_eq!(said(Stage::Hull, Lang::Hlsl, &source), ["E31006 3"]);
}

/// In Metal an attachment is a parameter and a result of the same shader, and both have one type.
#[test]
fn metal_has_one_type_for_an_attachment() {
    let source = "[[vk::input_attachment_index(0)]] SubpassInput<int4> old;
float4 run() : SV_Target { return old.SubpassLoad(); }";
    assert_eq!(said(Stage::Fragment, Lang::Metal, source), ["S0501 2"]);
    assert_eq!(said(Stage::Fragment, Lang::Spirv, source), [""; 0]);
    // An output with a semantic of its own has a location, too, which is the number of an attachment.
    let located = source.replace("SV_Target", "COLOR");
    assert_eq!(said(Stage::Fragment, Lang::Metal, &located), ["S0501 2"]);
    let two = "[[vk::input_attachment_index(1)]] SubpassInput<int4> one;
[[vk::input_attachment_index(1)]] SubpassInput<TYPE> other;
float4 run() : SV_Target { return one.SubpassLoad() + other.SubpassLoad(); }";
    let same = two.replace("TYPE", "int4");
    // Two names for one attachment are allowed, but seldom meant.
    assert_eq!(said(Stage::Fragment, Lang::Metal, &same), ["E39001 2"]);
    let different = two.replace("TYPE", "float4");
    let both = ["E39001 2", "S0501 2"];
    assert_eq!(said(Stage::Fragment, Lang::Metal, &different), both);
    assert_eq!(said(Stage::Fragment, Lang::Spirv, &different), both[..1]);
}

/// The compiler of GLSL evaluates only what the program itself hands on.
#[test]
fn glsl_has_one_position_for_a_pixel() {
    let source = "float4 run(float4 at : SV_Position) : SV_Target
{ return EvaluateAttributeAtSample(at, 0); }";
    assert_eq!(said(Stage::Fragment, Lang::Glsl, source), ["E55204 2"]);
    assert!(said(Stage::Fragment, Lang::Spirv, source).is_empty());
}

#[test]
fn metal_has_eight_attachments() {
    let last = "float4 run() : SV_Target7 { return 1; }";
    assert_eq!(said(Stage::Fragment, Lang::Metal, last), [""; 0]);
    let beyond = last.replace("Target7", "Target8");
    assert_eq!(said(Stage::Fragment, Lang::Metal, &beyond), ["E55204 1"]);
    assert_eq!(said(Stage::Fragment, Lang::Spirv, &beyond), [""; 0]);
}

/// Variables with `in` and `out` outside of functions are parameters of the entry points that use them.
#[test]
fn variables_can_be_inputs_and_outputs() {
    let source = "in float2 uv : UV;
out float4 color : SV_Target;
float2 twice() { return uv * 2; }
void run() { color = twice().xyxy; }";
    let mut r = request("m.slang");
    r.entries.push(EntryRequest {
        module: 0,
        name: text("run"),
        stage: Some(Stage::Fragment),
        arguments: List::new(),
    });
    r.targets = List::from([Target::Code(CodeTarget::new(Platform::new(Lang::Glsl)))]);
    let answer = session(&[("m.slang", source)]).compile(&r);
    let slag::Code::Text(code) = &answer.outputs[0].code[0] else {
        panic!("{}", pages(&answer))
    };
    assert!(code.contains("layout(location = 0)\nin vec2 uv_"), "{code}");
    assert!(code.contains("layout(location = 0)\nout vec4 "), "{code}");
    assert!(!code.contains("uniform"), "{code}");
}

/// Metal connects values by name, and the place of a value that has none is the same in both stages.
#[test]
fn values_without_a_semantic_meet_in_metal() {
    let source = "struct V { float4 place : SV_Position; float2 a; float3 b; }
[shader(\"vertex\")] V first(float2 a : A) { return { float4(0), a, a.xyx }; }
[shader(\"fragment\")] float4 second(V v) : SV_Target { return float4(v.a, v.b.xy); }";
    let mut r = request("m.slang");
    r.targets = List::from([Target::Code(CodeTarget::new(Platform::new(Lang::Metal)))]);
    let answer = session(&[("m.slang", source)]).compile(&r);
    let slag::Code::Text(code) = &answer.outputs[0].code[0] else {
        panic!("{}", pages(&answer))
    };
    for name in ["[[user(_SLANG_ATTR)]]", "[[user(_SLANG_ATTR_1)]]"] {
        assert_eq!(code.matches(name).count(), 2, "{code}");
    }
}
