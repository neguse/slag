//! What a container with DXIL says about its shader, and which shaders Direct3D cannot have.

use slag::base::Text;
use slag::emit::dxil;
use slag::ir::{Lang, Platform, Stage};
use slag::{Answer, Code, CodeTarget, EntryRequest, Lines, Profile, Target};

/// Compiles the function `main` for a shader model `6.minor`, or for the oldest one that is enough.
fn compile(source: &str, stage: Stage, minor: Option<u8>) -> Answer {
    compile_with(source, stage, minor, Lines::None)
}

fn compile_with(source: &str, stage: Stage, minor: Option<u8>, lines: Lines) -> Answer {
    let mut request = crate::common::request("main.slang");
    request.entries.push(EntryRequest {
        module: 0,
        name: Text::from("main"),
        stage: Some(stage),
        arguments: Default::default(),
    });
    let mut target = target(minor);
    target.lines = lines;
    request.targets = [Target::Code(target)].into();
    crate::common::session(&[("main.slang", source)]).compile(&request)
}

fn target(minor: Option<u8>) -> CodeTarget {
    let mut platform = Platform::new(Lang::Dxil);
    let mut profile = None;
    if let Some(minor) = minor {
        platform.version = (6, minor);
        profile = Profile::named(&format!("sm_6_{minor}"));
    }
    let mut target = CodeTarget::new(platform);
    target.profile = profile;
    target
}

/// The module as text, and the features of the hardware that the container asks for.
fn accepted(source: &str, stage: Stage, minor: Option<u8>) -> (String, u64) {
    let answer = compile(source, stage, minor);
    let [Code::Dxil(container)] = &answer.outputs[0].code[..] else {
        panic!("{}", crate::common::pages(&answer));
    };
    let module = dxil::read(dxil::container::bitcode(container).unwrap()).unwrap();
    let parts = dxil::container::unpack(container).unwrap();
    let features = parts.iter().find(|p| &p.0 == b"SFI0").unwrap().1;
    let features = u64::from_le_bytes(features.try_into().unwrap());
    (dxil::print(&module).to_string(), features)
}

fn model(assembly: &str) -> &str {
    let is_model = |l: &&str| l.contains("s\", i32 6, i32 ") || l.contains("lib\", i32 6, i32 ");
    let line = assembly.lines().find(is_model);
    line.unwrap().split(" = ").nth(1).unwrap()
}

/// The first shader models do not say which threads of a group form a quad.
#[test]
fn quads_with_names_need_a_shader_model_that_keeps_them() {
    let model_of = |fours: &str| {
        let source = format!(
            "RWStructuredBuffer<float> o;
[numthreads(4, 4, 1)] {fours}
void main(uint i : SV_GroupIndex) {{ o[i] = QuadReadAcrossY(float(i)); }}
"
        );
        model(&accepted(&source, Stage::Compute, None).0).to_string()
    };
    assert_eq!(model_of(""), "!{!\"cs\", i32 6, i32 0}");
    assert_eq!(
        model_of("[DerivativeGroupQuad]"),
        "!{!\"cs\", i32 6, i32 6}"
    );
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
    assert_eq!(crate::common::codes(&answer), ["E41013"]);
}

fn signature(source: &str, stage: Stage, output: bool) -> Vec<String> {
    elements(source, stage, if output { b"OSG1" } else { b"ISG1" })
}

/// The elements of a signature: the semantic with its number, the register, and the mask of the components.
fn elements(source: &str, stage: Stage, name: &[u8; 4]) -> Vec<String> {
    let answer = compile(source, stage, None);
    let [Code::Dxil(container)] = &answer.outputs[0].code[..] else {
        panic!("{}", crate::common::pages(&answer));
    };
    let parts = dxil::container::unpack(container).unwrap();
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
    column_major float2x3 frame : FRAME;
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
Varyings main(float3 place : PLACE, column_major float3x2 m[2] : M, row_major float3x2 r : R,
    uint id : SV_VertexID)
{{
    Varyings v;
    v.position = float4(place, 1);
    v.frame = transpose(m[1]);
    v.pairs = {{ m[id & 1][0], 1, 2 }};
    v.weight = r[2].y;
    v.is_lit = id > 3;
    v.planes = {{ 1, 2 }};
    return v;
}}"
    );
    // Vertex buffers fill one register for each column of a matrix, or for each row.
    assert_eq!(
        signature(&vertex, Stage::Vertex, false),
        [
            "PLACE0 0 7",
            "M0 1 7",
            "M1 2 7",
            "M2 3 7",
            "M3 4 7",
            "R0 5 3",
            "R1 6 3",
            "R2 7 3",
            "SV_VertexID0 8 1"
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

/// Programs for other systems name no semantics, and the first output of a fragment shader still is the first color.
#[test]
fn what_a_fragment_shader_gives_without_a_semantic_goes_to_render_targets() {
    let given = |source: &str| elements(source, Stage::Fragment, b"OSG1");
    assert_eq!(given("float4 main() { return 1; }"), ["SV_Target0 0 f"]);
    let several = "struct O { float4 a; float2 b; float d : SV_Depth; float c : GLOW; };
O main() { O o = {}; return o; }";
    assert_eq!(
        given(several),
        [
            "SV_Target0 0 f",
            "SV_Target1 1 3",
            "SV_Target2 2 1",
            "SV_Depth0 - 1"
        ]
    );
}

/// The validator takes a number that is known only when the code runs for an array, but not for a single resource.
#[test]
fn an_array_of_one_resource_stays_an_array() {
    let source = "RWStructuredBuffer<uint> many[1];
RWStructuredBuffer<uint> alone;
[numthreads(1, 1, 1)]
void main(uint3 id : SV_DispatchThreadID) { many[id.y][0] = 1; alone[0] = 2; }";
    let (text, _) = accepted(source, Stage::Compute, None);
    let type_of = |name: &str| {
        let line = text.lines().find(|l| l.contains(&format!("!\"{name}\"")));
        line.unwrap().split(", ").nth(1).unwrap().to_string()
    };
    assert_eq!(
        type_of("many"),
        "[1 x %\"class.RWStructuredBuffer<unsigned int>\"]* undef"
    );
    assert_eq!(
        type_of("alone"),
        "%\"class.RWStructuredBuffer<unsigned int>\"* undef"
    );
}

#[test]
fn inputs_are_evaluated_at_other_places() {
    let source = "
float4 main(float3 n : NORMAL, column_major float2x3 frame : FRAME, nointerpolation float2 flat : FLAT,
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

/// The sizes of variables and buffers depend on what the module says about numbers with 16 bits, even if nobody reads one.
#[test]
fn small_numbers_in_memory_are_announced() {
    let list = "
RWStructuredBuffer<uint> output;
StructuredBuffer<uint16_t> small;
[numthreads(1, 1, 1)]
void main()
{
    uint count, size;
    small.GetDimensions(count, size);
    output[0] = count + size;
}
";
    let shared = "
groupshared half tiles[64];
ByteAddressBuffer given;
RWByteAddressBuffer output;
typealias Tile = linalg::CoopMat<half, MemoryScope.Subgroup, 4, 4, linalg::CoopMatMatrixUse.MatrixAccumulator>;
[numthreads(32, 1, 1)]
void main()
{
    let first = Tile.Load<linalg::CoopMatMatrixLayout.RowMajor>(given, 0, 4);
    first.Store<linalg::CoopMatMatrixLayout.RowMajor>(tiles, 0, 4);
    GroupMemoryBarrierWithGroupSync();
    let second = Tile.Load<linalg::CoopMatMatrixLayout.RowMajor>(tiles, 0, 4);
    second.Store<linalg::CoopMatMatrixLayout.RowMajor>(output, 0, 4);
}
";
    for source in [list, shared] {
        let (text, _) = accepted(source, Stage::Compute, None);
        // Its data layout tells how many bytes such numbers have in memory.
        let layout = text.lines().find(|l| l.contains("datalayout")).unwrap();
        assert!(layout.contains("f16:16"), "{layout}");
    }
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
    // Numbers that come back from a wide type unchanged do not need it either.
    let source = "
RWStructuredBuffer<uint> output;
[numthreads(1, 1, 1)]
void main(uint3 id : SV_DispatchThreadID)
{
    output[id.x] = uint(uint64_t(id.y)) + uint(int64_t(int(id.z)));
    output[id.y] = uint(uint64_t(id.x > 3));
}
";
    let (text, features) = accepted(source, Stage::Compute, None);
    assert_eq!(features, 0, "{text}");
    assert!(text.contains("zext i1") && !text.contains("sext"), "{text}");
}

/// A hull shader for `quad` whose function for the patch gives `Factors`.
fn hull(factors: &str, points: u32) -> String {
    format!(
        r#"
struct Factors {{ {factors} }};
Factors divide() {{ return {{}}; }}
[domain("quad")] [partitioning("integer")] [outputtopology("triangle_cw")]
[outputcontrolpoints({points})] [patchconstantfunc("divide")]
float4 main(InputPatch<float4, 4> from : PLACE, uint i : SV_OutputControlPointID) : PLACE {{ return from[i % 4]; }}"#
    )
}

const FACTORS: &str = "float edges[4] : SV_TessFactor; float inside[2] : SV_InsideTessFactor;";

#[test]
fn factors_of_tessellation_stand_in_the_last_column() {
    let more = "float3 a[2] : A; float2 b : B; float2 c : C; column_major float4x2 d : D;";
    let source = hull(&format!("{FACTORS} {more}"), 4);
    // Values beside an array of factors must not go on in a register where the array does not.
    let expected = [
        "SV_TessFactor0 0 8",
        "A0 0 7",
        "SV_TessFactor1 1 8",
        "A1 1 7",
        "SV_TessFactor2 2 8",
        "B0 2 3",
        "SV_TessFactor3 3 8",
        "C0 3 3",
        "SV_InsideTessFactor0 4 8",
        "SV_InsideTessFactor1 5 8",
        "D0 6 f",
        "D1 7 f",
    ];
    assert_eq!(elements(&source, Stage::Hull, b"PSG1"), expected);
    let vector = hull(
        "float4 edges : SV_TessFactor; float2 inside : SV_InsideTessFactor;",
        4,
    );
    assert_eq!(
        elements(&vector, Stage::Hull, b"PSG1"),
        [0, 2, 4, 6, 8, 9].map(|k| expected[k])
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
    let far = "float4 main() : SV_Target8 { return 1; }";
    assert_eq!(refused(far, Stage::Fragment), limit(1));
    let long = "float4 main(float4 a[33] : A) : SV_Target { return a[32]; }";
    assert_eq!(refused(long, Stage::Fragment), limit(1));
    let endless =
        "RWBuffer<uint> b;\n[numthreads(1, 1, 1)] void main()\n{\n  for (;;)\n    b[0] = 1;\n}";
    assert_eq!(refused(endless, Stage::Compute), limit(4));
    let ordered = "RasterizerOrderedStructuredBuffer<uint> b;\n[numthreads(1, 1, 1)] void main() { b[0] = 1; }";
    assert_eq!(refused(ordered, Stage::Compute), limit(1));
    let few = "float edges[3] : SV_TessFactor; float inside[2] : SV_InsideTessFactor;";
    assert_eq!(refused(&hull(few, 4), Stage::Hull), limit(6));
    assert_eq!(refused(&hull(FACTORS, 33), Stage::Hull), limit(6));
    let geometry = |count: u32, streams: &str| {
        format!(
            "struct V {{ float4 a : A; float4 b : SV_Position; }};
[maxvertexcount({count})]
void main(point V v[1], {streams}) {{ s.Append(v[0]); }}"
        )
    };
    let one = "inout TriangleStream<V> s";
    assert_eq!(refused(&geometry(129, one), Stage::Geometry), limit(3));
    let two = "inout TriangleStream<V> s, inout PointStream<V> t";
    assert_eq!(refused(&geometry(8, two), Stage::Geometry), limit(3));
    let mesh = |threads: u32, vertices: u32, body: &str| {
        format!(
            "struct V {{ float4 a[4] : A; float4 b : SV_Position; }};
[outputtopology(\"triangle\")] [numthreads({threads}, 1, 1)]
void main(uint i : SV_GroupIndex, out vertices V v[{vertices}], out indices uint3 n[1])
{{
  {body}
}}"
        )
    };
    let give = "V o = {}; v[i] = o; n[0] = 0;";
    let counts = "SetMeshOutputCounts(3, 1);";
    let whole = format!("{counts} {give}");
    accepted(&mesh(128, 256, &whole), Stage::Mesh, None);
    assert_eq!(refused(&mesh(129, 3, &whole), Stage::Mesh), limit(3));
    assert_eq!(refused(&mesh(1, 257, &whole), Stage::Mesh), limit(3));
    let late = format!("{give} {counts}");
    assert_eq!(refused(&mesh(1, 3, &late), Stage::Mesh), limit(5));
    let sometimes = format!("if (i == 0) {counts} {give}");
    assert_eq!(refused(&mesh(1, 3, &sometimes), Stage::Mesh), limit(5));
    let twice = format!("{counts}\n  {counts} {give}");
    assert_eq!(refused(&mesh(1, 3, &twice), Stage::Mesh), limit(6));
    let nowhere = format!("{counts} v[i].a[0] = 1; n[0] = 0;");
    assert_eq!(refused(&mesh(1, 3, &nowhere), Stage::Mesh), limit(3));
    // Only what the hardware reads has to be written.
    let half = format!("{counts} v[i].b = 1; n[0] = 0;");
    accepted(&mesh(1, 3, &half), Stage::Mesh, None);
    let start = |body: &str| {
        format!(
            "struct T {{ uint a[4096]; }}; groupshared T t;
[numthreads(1, 1, 1)]
void main(uint i : SV_GroupIndex)
{{
  {body}
}}"
        )
    };
    let send = "DispatchMesh(1, 1, 1, t);";
    accepted(&start(send), Stage::Amplification, None);
    let sometimes = format!("if (i == 0) {{ {send} }}");
    let start = |body: &str| refused(&start(body), Stage::Amplification);
    assert_eq!(start(&sometimes), limit(5));
    assert_eq!(start("t.a[0] = 1;"), limit(3));
}

#[test]
fn absurd_sizes_are_reported() {
    let refused = |source: &str, stage| {
        let answer = compile(source, stage, None);
        assert!(answer.outputs.iter().all(|o| o.code.is_empty()));
        assert!(!crate::common::codes(&answer).is_empty(), "{source}");
    };
    for n in [1u64 << 20, 1 << 28, 1 << 30, (1 << 31) - 1] {
        let geometry = format!(
            "struct V {{ float4 a[{n}] : A; float4 p : SV_Position; }};
[maxvertexcount(3)]
void main(point V v[1], inout PointStream<V> s) {{ s.Append(v[0]); }}"
        );
        refused(&geometry, Stage::Geometry);
        let mesh = format!(
            "struct V {{ float4 a[{n}] : A; float4 p : SV_Position; }};
[outputtopology(\"triangle\")] [numthreads(1, 1, 1)]
void main(uint i : SV_GroupIndex, out vertices V v[3], out indices uint3 n[1])
{{ SetMeshOutputCounts(3, 1); v[i].p = 1; v[0].a[i] = 1; v[0].a[7][i] = 1; n[0] = 0; }}"
        );
        refused(&mesh, Stage::Mesh);
        let payload = format!(
            "struct T {{ double d; uint a[{n}]; float4 b[{n}]; }}; groupshared T t;
[numthreads(1, 1, 1)]
void main(uint i : SV_GroupIndex) {{ t.a[i] = 1; DispatchMesh(1, 1, 1, t); }}"
        );
        refused(&payload, Stage::Amplification);
    }
    for factors in [
        "float edges[1073741824] : SV_TessFactor;",
        "float a[2147483647] : A;",
    ] {
        refused(&hull(factors, 4), Stage::Hull);
    }
    let points = hull(FACTORS, 4).replace("float4, 4>", "float4, 1073741824>");
    refused(&points, Stage::Hull);
    let vertices = "[maxvertexcount(3)] void main(point float4 v[1073741824] : A, inout PointStream<float4> s) {}";
    refused(vertices, Stage::Geometry);
    for inputs in [
        "float4 a[1073741824] : A",
        "pervertex float4 a[1073741824] : A",
    ] {
        let source = format!("float4 main({inputs}) : SV_Target {{ return a[1]; }}");
        refused(&source, Stage::Fragment);
    }
    let targets = "struct O { float4 a[1073741824]; };\nvoid main(out O o) { o.a[1] = 1; }";
    refused(targets, Stage::Fragment);
}

#[test]
fn a_shader_says_how_many_lanes_its_waves_have() {
    let source = "
RWStructuredBuffer<uint> output;
[WaveSize(32)]
[numthreads(64, 1, 1)]
void main(uint3 id : SV_DispatchThreadID) { output[id.x] = WaveActiveSum(id.x); }
";
    let lanes = |source: &str, minor| {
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
    assert_eq!(lanes(source, None), wanted(6, "i32 11", "!{i32 32}"));
    assert_eq!(
        lanes(source, Some(8)),
        wanted(8, "i32 23", "!{i32 32, i32 0, i32 0}")
    );
    let old = compile(source, Stage::Compute, Some(5));
    assert_eq!(old.messages[0].code.to_string(), "E41013");
    for (range, node) in [
        ("8, 64", "!{i32 8, i32 64, i32 0}"),
        ("8, 64, 32", "!{i32 8, i32 64, i32 32}"),
    ] {
        let source = source.replace("32", range);
        assert_eq!(lanes(&source, None), wanted(8, "i32 23", node));
        let old = compile(&source, Stage::Compute, Some(7));
        assert_eq!(old.messages[0].code.to_string(), "E41013");
    }
}

/// The hardware adds no more than this, and Direct3D refuses a constant beyond it.
#[test]
fn a_constant_bias_stays_in_its_range() {
    let source = "
Texture2D image;
SamplerState smooth;
float4 main(float2 at : AT) : SV_Target
{
    return image.SampleBias(smooth, at, 40) + image.SampleBias(smooth, at, -40)
        + image.SampleBias(smooth, at, 2) + image.SampleBias(smooth, at, at.x);
}
";
    let (text, _) = accepted(source, Stage::Fragment, None);
    let calls = text
        .lines()
        .filter(|l| l.contains("call") && l.contains("@dx.op.sampleBias"));
    let bias = |l: &str| l.split(", float ").nth(5).unwrap().to_string();
    let all: Vec<String> = calls.map(bias).collect();
    assert_eq!(
        all,
        ["0x402FFAE140000000", "-1.600000e+01", "2.000000e+00", "%3"]
    );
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
            panic!("{}", crate::common::pages(&answer));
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

const LIBRARY: &str = "
cbuffer Settings : register(b2, space1) { float4 tint; };
Texture2D<float4> maps[4] : register(t3);
SamplerState smooth;
globallycoherent RWStructuredBuffer<uint> counts;
RWStructuredBuffer<uint> unused;
groupshared uint sums[4];
static const uint weights[4] = { 3, 1, 4, 1 };

[shader(\"compute\")]
[numthreads(4, 1, 1)]
void sum(uint3 id : SV_DispatchThreadID, uint lane : SV_GroupIndex)
{
    sums[lane] = weights[id.x & 3];
    GroupMemoryBarrierWithGroupSync();
    counts[id.x] = sums[id.y & 3];
}
[shader(\"compute\")]
[numthreads(8, 2, 1)]
void clear(uint3 id : SV_DispatchThreadID)
{
    counts[id.x] = weights[id.y & 3] * WaveGetLaneCount();
}
[shader(\"fragment\")]
float4 shade(float4 at : SV_Position, nointerpolation uint map : MAP) : SV_Target
{
    return maps[NonUniformResourceIndex(map)].Sample(smooth, at.xy) * tint;
}
";

/// The name of a resource, and its numbers.
type Resource = (String, Vec<u32>);
/// The name of a function, the names of its resources, and its numbers.
type Function = (String, Vec<String>, Vec<u32>);

/// What the runtime data says: the tables of resources and functions, with texts and lists instead of their places.
fn runtime_data(part: &[u8]) -> (Vec<Resource>, Vec<Function>) {
    let word = |b: &[u8], n: usize| u32::from_le_bytes(b[n * 4..n * 4 + 4].try_into().unwrap());
    let mut parts = std::collections::BTreeMap::new();
    for k in 0..word(part, 1) as usize {
        let part = &part[word(part, 2 + k) as usize..];
        let size = word(part, 1) as usize;
        parts.insert(word(part, 0), &part[8..8 + size]);
    }
    let texts = parts[&1];
    let text = |at: u32| {
        let text = texts[at as usize..].split(|&b| b == 0).next().unwrap();
        String::from_utf8(text.to_vec()).unwrap()
    };
    let rows = |table: &[u8]| -> Vec<Vec<u32>> {
        let words = word(table, 1) as usize / 4;
        let row = |k| (0..words).map(|n| word(table, 2 + k * words + n)).collect();
        (0..word(table, 0) as usize).map(row).collect()
    };
    let resources = rows(parts[&3]).into_iter().map(|r| {
        let name = text(r[6]);
        (name, [&r[..6], &r[7..]].concat())
    });
    let resources: Vec<_> = resources.collect();
    let functions = rows(parts[&4]).into_iter().map(|r| {
        assert_eq!(r[0], r[1]);
        let at = r[2] as usize;
        let count = word(parts[&2], at) as usize;
        let used = (at + 1..=at + count).map(|n| word(parts[&2], n) as usize);
        let used = used.map(|n| resources[n].0.clone()).collect();
        (text(r[0]), used, r[3..].to_vec())
    });
    let functions = functions.collect();
    (resources, functions)
}

#[test]
fn a_library_has_all_entry_points_in_one_program() {
    let compile = |minor, separate| {
        let mut request = crate::common::request("main.slang");
        let mut target = target(minor);
        target.separate = separate;
        request.targets = [Target::Code(target)].into();
        crate::common::session(&[("main.slang", LIBRARY)]).compile(&request)
    };
    let answer = compile(None, false);
    let [Code::Dxil(container)] = &answer.outputs[0].code[..] else {
        panic!("{}", crate::common::pages(&answer));
    };
    let module = dxil::read(dxil::container::bitcode(container).unwrap()).unwrap();
    let text = dxil::print(&module).to_string();
    assert_eq!(model(&text), "!{!\"lib\", i32 6, i32 3}");
    for name in ["sum", "clear", "shade"] {
        assert!(text.contains(&format!("define void @{name}()")), "{text}");
    }
    // Both functions read the same table, and nobody needs the buffer that no function uses.
    assert_eq!(text.matches("constant [4 x i32]").count(), 1);
    assert!(!text.contains("unused"));

    // A library has no signatures, because its entry points do not have to fit to each other.
    let parts = dxil::container::unpack(container).unwrap();
    let names: Vec<_> = parts.iter().map(|p| p.0).collect();
    assert_eq!(names, [*b"SFI0", *b"RDAT", *b"HASH", *b"DXIL"]);
    let (resources, functions) = runtime_data(parts[1].1);
    // The class, the kind, the number in its class, the space, the first and the last register, and the flags.
    const COHERENT: u32 = 1;
    let known = |name: &str| resources.iter().find(|r| r.0 == name).unwrap().1.clone();
    assert_eq!(resources.len(), 4);
    assert_eq!(known("Settings"), [2, 13, 0, 1, 2, 2, 0]);
    assert_eq!(known("maps"), [0, 2, 0, 0, 3, 6, 0]);
    assert_eq!(known("counts")[..3], [1, 12, 0]);
    assert_eq!(known("counts")[6], COHERENT);

    const WAVES: u32 = 0x4000;
    const COMPARES: u32 = 0x100;
    const IN_GROUP: u32 = 0x200;
    let facts: Vec<_> = functions
        .iter()
        .map(|(name, used, words)| {
            // The features of the hardware, those that only functions have, and the lowest shader model.
            (
                name.as_str(),
                used.join(" "),
                [words[4], words[5], words[7]],
            )
        })
        .collect();
    let expected = [
        ("sum", "counts", [0, IN_GROUP, 0x5_0060]),
        ("clear", "counts", [WAVES, 0, 0x5_0060]),
        ("shade", "Settings smooth maps", [0, COMPARES, 0x60]),
    ];
    let expected = expected.map(|(name, used, words)| (name, used.to_string(), words));
    assert_eq!(facts, expected);

    // Libraries came with shader model 6.3, and a program for one entry point works with all.
    let old = compile(Some(1), false);
    let page = crate::common::pages(&old);
    assert!(page.contains("error[E41013]"), "{page}");
    assert!(page.contains("needs shader model 6.3"), "{page}");
    let separate = compile(Some(1), true);
    assert_eq!(separate.outputs[0].code.len(), 3);
}

#[test]
fn the_entry_points_of_a_library_have_different_names() {
    let source = "
namespace a { [shader(\"compute\")] [numthreads(1, 1, 1)] void main() {} }
namespace b { [shader(\"compute\")] [numthreads(1, 1, 1)] void main() {} }
";
    let mut request = crate::common::request("main.slang");
    request.targets = [Target::Code(target(None))].into();
    let page =
        crate::common::pages(&crate::common::session(&[("main.slang", source)]).compile(&request));
    assert!(page.contains("error[E55204]"), "{page}");
    assert!(
        page.contains("two entry points with the name 'main'"),
        "{page}"
    );
}

#[test]
fn a_program_without_an_entry_point_is_reported() {
    let mut request = crate::common::request("main.slang");
    request.targets = [Target::Code(target(None))].into();
    let source = "float half(float x) { return x / 2; }";
    let page =
        crate::common::pages(&crate::common::session(&[("main.slang", source)]).compile(&request));
    assert!(page.contains("error[E55204]"), "{page}");
    assert!(page.contains("without an entry point"), "{page}");
}
