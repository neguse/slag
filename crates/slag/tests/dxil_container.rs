//! What a container with DXIL says about its shader, and which shaders Direct3D cannot have.

mod common;

use slag::base::Text;
use slag::emit::dxil;
use slag::ir::{Lang, Platform, Stage};
use slag::{Answer, Code, CodeTarget, EntryRequest, Lines, Profile, Target};

/// Compiles the function `main` for a shader model `6.minor`, or for the oldest one that is enough.
fn compile(source: &str, stage: Stage, minor: Option<u8>) -> Answer {
    compile_with(source, stage, minor, Lines::None)
}

fn compile_with(source: &str, stage: Stage, minor: Option<u8>, lines: Lines) -> Answer {
    let mut request = common::request("main.slang");
    request.entries.push(EntryRequest {
        module: 0,
        name: Text::from("main"),
        stage: Some(stage),
        arguments: Default::default(),
    });
    let mut platform = Platform::new(Lang::Dxil);
    let mut profile = None;
    if let Some(minor) = minor {
        platform.version = (6, minor);
        profile = Profile::named(&format!("sm_6_{minor}"));
    }
    let mut target = CodeTarget::new(platform);
    target.profile = profile;
    target.lines = lines;
    request.targets = [Target::Code(target)].into();
    common::session(&[("main.slang", source)]).compile(&request)
}

/// The module as text, and the features of the hardware that the container asks for.
fn accepted(source: &str, stage: Stage, minor: Option<u8>) -> (String, u64) {
    let answer = compile(source, stage, minor);
    let [Code::Dxil(container)] = &answer.outputs[0].code[..] else {
        panic!("{}", common::pages(&answer));
    };
    let module = dxil::read(dxil::container::bitcode(container).unwrap()).unwrap();
    let parts = dxil::container::unpack(container).unwrap();
    let features = parts.iter().find(|p| &p.0 == b"SFI0").unwrap().1;
    let features = u64::from_le_bytes(features.try_into().unwrap());
    (dxil::print(&module).to_string(), features)
}

fn model(assembly: &str) -> &str {
    let line = assembly.lines().find(|l| l.contains("s\", i32 6, i32 "));
    line.unwrap().split(" = ").nth(1).unwrap()
}

const HEAPS: &str = "
RWStructuredBuffer<float4> colors;
[numthreads(4, 1, 1)]
void main(uint3 id : SV_DispatchThreadID)
{
    Texture2D<float4> t = ResourceDescriptorHeap[NonUniformResourceIndex(id.y)];
    SamplerState s = SamplerDescriptorHeap[id.z];
    colors[id.x] = t.SampleLevel(s, float2(0.5), 0);
}
";

#[test]
fn descriptors_from_the_heaps_are_taken_by_their_numbers() {
    let (text, features) = accepted(HEAPS, Stage::Compute, None);
    assert_eq!(model(&text), "!{!\"cs\", i32 6, i32 6}");
    let calls: Vec<&str> = text
        .lines()
        .filter(|l| l.contains("= call") && l.contains("createHandleFromHeap"))
        .map(|l| l.split(')').next().unwrap())
        .collect();
    assert_eq!(calls.len(), 2);
    // The last two operands choose the heap of the samplers and allow numbers that are not uniform.
    assert!(calls.iter().any(|c| c.ends_with("i1 false, i1 true")));
    assert!(calls.iter().any(|c| c.ends_with("i1 true, i1 false")));
    assert_eq!(features & 0x600_0000, 0x600_0000);
    // Only the buffer has a register, so nothing else is in the lists of the resources.
    assert!(text.contains("!\"colors\"") && !text.contains("!\"__slang_resource_heap\""));
    let answer = compile(HEAPS, Stage::Compute, Some(5));
    assert_eq!(common::codes(&answer), ["E41013"]);
}

/// The elements of a signature: the semantic with its number, the register, and the mask of the components.
fn signature(source: &str, stage: Stage, output: bool) -> Vec<String> {
    let answer = compile(source, stage, None);
    let [Code::Dxil(container)] = &answer.outputs[0].code[..] else {
        panic!("{}", common::pages(&answer));
    };
    let parts = dxil::container::unpack(container).unwrap();
    let name = if output { b"OSG1" } else { b"ISG1" };
    let part = parts.iter().find(|p| &p.0 == name).unwrap().1;
    let word = |at: usize| u32::from_le_bytes(part[at..at + 4].try_into().unwrap());
    let element = |k: u32| {
        let at = 8 + 32 * k as usize;
        let text = &part[word(at + 4) as usize..];
        let text = &text[..text.iter().position(|&b| b == 0).unwrap()];
        let text = std::str::from_utf8(text).unwrap();
        let register = match word(at + 20) {
            u32::MAX => "-".into(),
            n => n.to_string(),
        };
        let mask = part[at + 24];
        format!("{text}{} {register} {mask:x}", word(at + 8))
    };
    (0..word(0)).map(element).collect()
}

const VARYINGS: &str = "
struct Varyings
{
    float4 position : SV_Position;
    float2x3 frame : FRAME;
    float2 pairs[3] : PAIRS;
    float weight : WEIGHT;
    nointerpolation bool is_lit : LIT;
    float planes[2] : SV_ClipDistance;
};
";

#[test]
fn values_between_stages_share_registers_as_the_runtime_expects() {
    let vertex = format!(
        "{VARYINGS}
Varyings main(float3 place : PLACE, float3x2 m[2] : M, uint id : SV_VertexID)
{{
    Varyings v;
    v.position = float4(place, 1);
    v.frame = transpose(m[1]);
    v.pairs = {{ m[id & 1][0], 1, 2 }};
    v.weight = 1;
    v.is_lit = id > 3;
    v.planes = {{ 1, 2 }};
    return v;
}}"
    );
    // Vertex buffers fill one register for each column of a matrix.
    assert_eq!(
        signature(&vertex, Stage::Vertex, false),
        [
            "PLACE0 0 7",
            "M0 1 7",
            "M1 2 7",
            "M2 3 7",
            "M3 4 7",
            "SV_VertexID0 5 1"
        ]
    );
    let passed = [
        "SV_Position0 0 f",
        "FRAME0 1 3",
        "PAIRS0 1 c",
        "FRAME1 2 3",
        "PAIRS1 2 c",
        "FRAME2 3 3",
        "PAIRS2 3 c",
        "WEIGHT0 4 1",
        "LIT0 5 1",
        "SV_ClipDistance0 6 1",
        "SV_ClipDistance1 7 1",
    ];
    assert_eq!(signature(&vertex, Stage::Vertex, true), passed);
    let fragment = format!(
        "{VARYINGS}
struct Result {{ float4 colors[2] : SV_Target1; float depth : SV_Depth; }};
Result main(Varyings v, bool is_front : SV_IsFrontFace)
{{
    Result r;
    r.colors = {{ float4(v.frame[1], v.weight), is_front && v.is_lit ? v.pairs[2].xyxy : 0 }};
    r.depth = v.planes[1];
    return r;
}}"
    );
    let mut inputs = signature(&fragment, Stage::Fragment, false);
    // What the stage makes itself only fills a gap, so the other registers stay as they are.
    assert_eq!(inputs.remove(9), "SV_IsFrontFace0 5 2");
    assert_eq!(inputs, passed);
    assert_eq!(
        signature(&fragment, Stage::Fragment, true),
        ["SV_Target1 1 f", "SV_Target2 2 f", "SV_Depth0 - 1"]
    );
}

#[test]
fn inputs_are_evaluated_at_other_places() {
    let source = "
float4 main(float3 n : NORMAL, float2x3 frame : FRAME, nointerpolation float2 flat : FLAT,
    nointerpolation int s : S) : SV_Target
{
    float3 v = EvaluateAttributeAtCentroid(n) + EvaluateAttributeSnapped(n, int2(3, -4));
    v += EvaluateAttributeAtSample(frame, uint(s))[1];
    return float4(v, GetAttributeAtVertex(flat, 2).y);
}
";
    let (text, _) = accepted(source, Stage::Fragment, None);
    // The values at a vertex came with shader model 6.1.
    assert_eq!(model(&text), "!{!\"ps\", i32 6, i32 1}");
    let has = |call: &str| {
        text.lines()
            .any(|l| l.contains("= call") && l.contains(call))
    };
    // The element, the row and the column, and then the place.
    assert!(has("@dx.op.evalCentroid.f32(i32 89, i32 0, i32 0, i8 2)"));
    assert!(has(
        "@dx.op.evalSnapped.f32(i32 87, i32 0, i32 0, i8 2, i32 3, i32 -4)"
    ));
    // The second row of the matrix is the second component of its columns.
    assert!(has(
        "@dx.op.evalSampleIndex.f32(i32 88, i32 1, i32 2, i8 1, i32 "
    ));
    assert!(has(
        "@dx.op.attributeAtVertex.f32(i32 137, i32 2, i32 0, i8 1, i8 2)"
    ));
}

#[test]
fn code_without_an_effect_asks_for_nothing() {
    let source = "
RWStructuredBuffer<uint> output;
RWStructuredBuffer<uint64_t> wide;
RWTexture2D<float4> image;
static double kept;
[numthreads(1, 1, 1)]
void main(uint3 id : SV_DispatchThreadID)
{
    kept = double(wide[id.x]) * image[id.xy].x;
    output[id.x] = 1;
}
";
    let (text, features) = accepted(source, Stage::Compute, None);
    assert_eq!(features, 0);
    assert!(
        text.contains("!\"output\"") && !text.contains("!\"wide\"") && !text.contains("!\"image\"")
    );
}

#[test]
fn what_direct3d_does_not_allow_is_reported() {
    let refused = |source: &str, stage| {
        let answer = compile(source, stage, None);
        let messages = answer.messages.iter();
        let mut messages = messages.map(|m| (m.code.to_string(), m.place.line, m.page.to_string()));
        let (code, line, page) = messages.next().unwrap();
        assert_eq!(messages.next(), None);
        assert!(page.contains("help: "), "{page}");
        (code, line)
    };
    let limit = |line| ("E55204".to_string(), line);
    let twice =
        "float4 main(float2 a : UV, float2 b : uv0) : SV_Target { return a.xyxy + b.xyxy; }";
    assert_eq!(refused(twice, Stage::Fragment), limit(1));
    let nowhere = "float4 main() { return 1; }";
    assert_eq!(refused(nowhere, Stage::Fragment), limit(1));
    let far = "float4 main() : SV_Target8 { return 1; }";
    assert_eq!(refused(far, Stage::Fragment), limit(1));
    let long = "float4 main(float4 a[33] : A) : SV_Target { return a[32]; }";
    assert_eq!(refused(long, Stage::Fragment), limit(1));
    let endless =
        "RWBuffer<uint> b;\n[numthreads(1, 1, 1)] void main()\n{\n  for (;;)\n    b[0] = 1;\n}";
    assert_eq!(refused(endless, Stage::Compute), limit(4));
    let ordered = "RasterizerOrderedStructuredBuffer<uint> b;\n[numthreads(1, 1, 1)] void main() { b[0] = 1; }";
    assert_eq!(refused(ordered, Stage::Compute), limit(1));
}

#[test]
fn a_shader_says_how_many_lanes_its_waves_have() {
    let source = "
RWStructuredBuffer<uint> output;
[WaveSize(32)]
[numthreads(64, 1, 1)]
void main(uint3 id : SV_DispatchThreadID) { output[id.x] = WaveActiveSum(id.x); }
";
    let lanes = |minor| {
        let (text, _) = accepted(source, Stage::Compute, minor);
        let properties = text.lines().find(|l| l.contains(", i32 4, !")).unwrap();
        let mut parts = properties.trim_end_matches('}').rsplit(", ");
        let node = format!("{} = ", parts.next().unwrap());
        let tag = parts.next().unwrap().to_string();
        let node = text.lines().find_map(|l| l.strip_prefix(&node)).unwrap();
        (model(&text).to_string(), tag, node.to_string())
    };
    let wanted = |minor, tag: &str, node: &str| {
        let model = format!("!{{!\"cs\", i32 6, i32 {minor}}}");
        (model, tag.to_string(), node.to_string())
    };
    assert_eq!(lanes(None), wanted(6, "i32 11", "!{i32 32}"));
    assert_eq!(
        lanes(Some(8)),
        wanted(8, "i32 23", "!{i32 32, i32 0, i32 0}")
    );
    let old = compile(source, Stage::Compute, Some(5));
    assert_eq!(old.messages[0].code.to_string(), "E41013");
}

#[test]
fn a_second_program_tells_about_the_source_without_changing_the_first() {
    let source = "
struct Light { float3 color; float power; };
StructuredBuffer<Light> lights;
RWStructuredBuffer<float4> outs;
float3 shade(float3 base, float strength)
{
    float3 lit = base * strength;
    return lit + 1;
}
[numthreads(4, 1, 1)]
void main(uint3 id : SV_DispatchThreadID)
{
    float weights[4];
    for (int step = 0; step < 4; step++)
        weights[step] = lights[step].power;
    outs[id.x] = float4(shade(lights[id.y].color, weights[id.x & 3]), 1);
}
";
    let container = |lines| {
        let answer = compile_with(source, Stage::Compute, None, lines);
        let [Code::Dxil(container)] = &answer.outputs[0].code[..] else {
            panic!("{}", common::pages(&answer));
        };
        container.to_vec()
    };
    let (plain, told) = (container(Lines::None), container(Lines::Full));
    let mut parts = dxil::container::unpack(&told).unwrap();
    assert_eq!(parts.pop().unwrap().0, *b"ILDB");
    assert_eq!(parts, dxil::container::unpack(&plain).unwrap());

    let read = |bytes: &[u8]| {
        let module = dxil::read(dxil::container::bitcode(bytes).unwrap()).unwrap();
        dxil::print(&module).to_string()
    };
    let (plain, told) = (read(&plain), read(&told));
    assert!(!plain.contains("!DI") && !plain.contains("lit"));
    assert!(told.contains("!DIFile(filename: \"main.slang\""));
    // The function that is written into its caller keeps its own lines, and its variables their names.
    let at = told.lines().find(|l| l.contains("%lit.i0 = fmul")).unwrap();
    let node = at.split("!dbg ").nth(1).unwrap().split(' ').next().unwrap();
    assert!(told.contains(&format!("{node} = !DILocation(line: 7, column: 23")));
    for variable in ["id", "lit", "weights", "step", "strength"] {
        let name = format!("!DILocalVariable(tag: DW_TAG_auto_variable, name: \"{variable}\"");
        assert!(told.contains(&name), "{variable}\n{told}");
    }
    assert!(told.contains("call void @llvm.dbg.declare(metadata [4 x float]* %weights"));
    assert!(told.contains("!DIBasicType(name: \"float\", size: 32"));
}
