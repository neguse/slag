//! What `slagc` does with a command line: what it prints, what it writes, and how it ends.

mod common;

use common::{folder, slagc};

const TWO_STAGES: &str = r#"
struct V { float4 at : SV_Position; float2 uv : UV; }
[shader("vertex")] V vs(float2 p : P) { V v; v.at = float4(p, 0, 1); v.uv = p; return v; }
[shader("fragment")] float4 fs(V v) : SV_Target { return v.uv.xyxy; }
"#;

#[test]
fn the_ending_of_a_file_chooses_the_target() {
    let dir = folder("ending", &[("a.slang", TWO_STAGES)]);
    let done = slagc(
        &dir,
        &[
            "a.slang", "-entry", "fs", "-stage", "fragment", "-o", "a.spv", "-o", "a.wgsl",
        ],
    );
    assert_eq!((done.code, done.out.as_str()), (0, ""), "{}", done.err);
    let words = std::fs::read(dir.join("a.spv")).unwrap();
    assert_eq!(words[..4], 0x0723_0203u32.to_le_bytes());
    let text = std::fs::read_to_string(dir.join("a.wgsl")).unwrap();
    assert!(text.contains("@fragment") && !text.contains("@vertex"));
}

#[test]
fn hlsl_without_a_profile_has_new_functions_and_old_registers() {
    let shader = r#"
RWTexture2D<float4> image;
Texture2D<float> depth;
SamplerComparisonState compare;
[shader("fragment")] float4 main(float2 uv : UV) : SV_Target
{
    image[uint2(0)] = 1;
    return depth.SampleCmpBias(compare, uv, 0.5, 1);
}
"#;
    let dir = folder("no_profile", &[("a.slang", shader)]);
    let with = |more: &[&str]| {
        let args = ["a.slang", "-target", "hlsl", "-entry", "main"];
        slagc(&dir, &[&args, more].concat())
    };
    let done = with(&[]);
    assert_eq!(done.code, 0, "{}", done.err);
    // The color takes the first register, as before shader model 5.1.
    assert!(done.out.contains("image_0 : register(u1)"), "{}", done.out);
    let done = with(&["-profile", "sm_6_8"]);
    assert_eq!(done.code, 0, "{}", done.err);
    assert!(done.out.contains("image_0 : register(u0)"), "{}", done.out);
    assert_ne!(with(&["-profile", "sm_6_7"]).code, 0);
}

#[test]
fn all_entry_points_share_a_file_unless_they_are_named() {
    let dir = folder("entries", &[("a.slang", TWO_STAGES)]);
    let all = slagc(&dir, &["a.slang", "-target", "spirv-asm"]);
    let names = |t: &str| -> Vec<String> {
        let points = t.lines().filter(|l| l.contains("OpEntryPoint"));
        points
            .map(|l| l.split('"').nth(1).unwrap().into())
            .collect()
    };
    assert_eq!(names(&all.out), ["vs", "fs"]);
    let one = ["a.slang", "-target", "spirv-asm", "-entry", "fs"];
    assert_eq!(names(&slagc(&dir, &one).out), ["main"]);
    let kept = [&one[..], &["-fvk-use-entrypoint-name"]].concat();
    assert_eq!(names(&slagc(&dir, &kept).out), ["fs"]);
    let both = [&one[..], &["-entry", "vs"]].concat();
    let both = slagc(&dir, &both);
    assert_eq!(names(&both.out), ["fs", "vs"]);
    assert_eq!(both.out.matches("OpMemoryModel").count(), 1);
}

#[test]
fn a_program_with_mistakes_ends_with_2_and_a_wrong_command_line_with_1() {
    let dir = folder("codes", &[("a.slang", "int f() { return x; }")]);
    let done = slagc(&dir, &["a.slang", "-target", "metal"]);
    assert_eq!((done.code, done.out.as_str()), (2, ""));
    assert!(done.err.contains("error[E30015]"));
    assert_eq!(slagc(&dir, &["a.slang", "-target"]).code, 1);
    assert_eq!(slagc(&dir, &["a.slang", "-target", "ptx"]).code, 77);
}

/// `slangc` says nothing at all, so scripts may rely on the exit code.
#[test]
fn nothing_is_compiled_without_a_file() {
    let dir = folder("no_file", &[]);
    let asked = ["-target", "hlsl", "-stage", "compute", "-entry", "main"];
    for words in [&asked[..], &[]] {
        let done = slagc(&dir, words);
        assert_eq!((done.code, done.out.as_str()), (0, ""));
        assert!(done.err.contains("warning[S0903]"), "{}", done.err);
    }
    assert!(!slagc(&dir, &["-v"]).err.contains("S0903"));
}

/// A build that looks only at the exit code must not go on with an old file.
#[test]
fn code_that_cannot_be_written_ends_with_2() {
    let source = "[numthreads(1, 1, 1)] void main() {}";
    let dir = folder("unwritten", &[("a.slang", source)]);
    let done = slagc(&dir, &["a.slang", "-target", "metal", "-o", "none/a.metal"]);
    assert_eq!(done.code, 2);
    assert!(done.err.contains("error[E00004]"), "{}", done.err);
}

#[test]
fn a_capability_does_not_raise_the_version_that_the_profile_names() {
    let source = "[shader(\"compute\")] [numthreads(1, 1, 1)] void cs() {}";
    let dir = folder("profile", &[("a.slang", source)]);
    let with = |more: &[&str]| slagc(&dir, &[&["a.slang", "-target", "hlsl"], more].concat());
    let done = with(&["-capability", "atomic64", "-profile", "sm_6_0"]);
    assert_eq!(done.code, 1);
    assert!(done.err.starts_with("error[E00046]: "), "{}", done.err);
    assert!(done.err.contains("choose the profile 'sm_6_6'"));
    let done = with(&[
        "-profile",
        "nothing",
        "-enable-machine-readable-diagnostics",
    ]);
    assert_eq!(done.code, 1);
    assert!(done.err.starts_with("E00014\terror\t\t0\t"), "{}", done.err);
    assert_eq!(with(&["-profile", "sm_6_6+atomic64"]).code, 0);
}

#[test]
fn a_target_that_works_is_written_even_when_another_fails() {
    let source = "RWStructuredBuffer<double> b;\n[shader(\"compute\")] [numthreads(1, 1, 1)] void cs() { b[0] += 1; }";
    let dir = folder("partly", &[("a.slang", source)]);
    let args = [
        "a.slang", "-target", "wgsl", "-o", "a.wgsl", "-target", "hlsl", "-o", "a.hlsl",
    ];
    let done = slagc(&dir, &args);
    assert_eq!(done.code, 2);
    assert!(done.err.contains("only for wgsl"), "{}", done.err);
    assert!(dir.join("a.hlsl").exists() && !dir.join("a.wgsl").exists());
}

#[test]
fn main_runs_in_the_interpreter() {
    let source = "int main() { printf(\"%d\\n\", 6 * 7); return 3; }";
    let dir = folder("main", &[("a.slang", source)]);
    // There is no target that the mode for numbers could belong to, and a run does not need one.
    for more in [&[][..], &["-fp-mode", "precise"]] {
        let done = slagc(&dir, &[&["a.slang", "-run-main"], more].concat());
        assert_eq!((done.code, done.out.as_str()), (0, "42\n"), "{}", done.err);
    }
}

#[test]
fn main_is_given_the_name_of_the_file() {
    let source = "int main(int count, NativeString* texts) \
        { printf(\"%d %s\\n\", count, texts[0]); return 0; }";
    let dir = folder("main_with_texts", &[("a.slang", source)]);
    let done = slagc(&dir, &["a.slang", "-run-main"]);
    assert_eq!(
        (done.code, done.out.as_str()),
        (0, "1 a.slang\n"),
        "{}",
        done.err
    );
}

const JOB_SOURCE: &str = r#"
struct Item { float2 at; int n; }
struct Inner { int by; Texture2D<float> image; }
ParameterBlock<Inner> block;
StructuredBuffer<Item> items;
RWStructuredBuffer<float> result;
RWBuffer<int> typed;
SamplerState s;
[shader("compute")] [numthreads(2, 1, 1)]
void cs<T : __BuiltinArithmeticType>(uint3 id : SV_DispatchThreadID, uniform int more[2])
{
    result[id.x] = items[id.x].at.y * items[id.x].n * block.by + more[1];
    typed[id.x] = int(block.image.SampleLevel(s, float2(0.25 + 0.5 * id.x, 0.25), 0)) + sizeof(T);
    printf("%d", id.x);
}
"#;

const JOB: &str = "\
slag-job 1
entry cs
dispatch 1 1 1
entry-type int16_t
data block.by a
texture block.image 2d read - 2 1 1 R32Float plain
texels block.image 0 0 3f800000 40000000 0 0
buffer #1 c 2 - - in 3f800000 40000000 2 0 3f000000 3
buffer result 4 2 - - out 0 0
buffer typed 4 2 - R32Sint out 0 0
sampler s point plain
data #5 1 2
";

#[test]
fn a_job_runs_with_its_inputs_and_prints_the_outputs() {
    let dir = folder("job", &[("a.slang", JOB_SOURCE), ("job.txt", JOB)]);
    let args = [
        "a.slang", "-entry", "cs", "-stage", "compute", "-run", "job.txt",
    ];
    let done = slagc(&dir, &args);
    assert_eq!(done.code, 0, "{}", done.err);
    // 2.0 * 2 * 10 + 2, and 0.5 * 3 * 10 + 2.
    let expected = "01\noutput result float 42280000 41880000\noutput typed int32_t 3 4\n";
    assert_eq!(done.out, expected);
}

#[test]
fn a_job_that_does_not_fit_the_shader_fails() {
    let wrong = JOB.replace("data block.by", "data block.of");
    let dir = folder("wrong-job", &[("a.slang", JOB_SOURCE), ("job.txt", &wrong)]);
    let args = [
        "a.slang", "-entry", "cs", "-stage", "compute", "-run", "job.txt",
    ];
    let done = slagc(&dir, &args);
    assert_eq!(done.code, 1);
    assert!(done.err.contains("block.of"), "{}", done.err);
}

const SHARING_SOURCE: &str = r#"
groupshared int parts[4];
groupshared int hits;
RWStructuredBuffer<int> result;
[noinline] void fill(inout int all[4], int i)
{
    all[i] = i + 1;
    GroupMemoryBarrierWithGroupSync();
}
[noinline] void count(inout int n)
{
    InterlockedAdd(n, 1);
    AllMemoryBarrierWithGroupSync();
}
[shader("compute")] [numthreads(4, 1, 1)]
void cs(int i : SV_GroupIndex)
{
    if (i == 0) hits = 0;
    fill(parts, i);
    count(hits);
    count(result[5]);
    result[i] = parts[i];
    if (i == 0) result[4] = hits;
}
"#;

const SHARING: &str = "\
slag-job 1
entry cs
dispatch 1 1 1
buffer result 4 6 - - out 0 0 0 0 0 0
";

#[test]
fn threads_see_what_others_change_through_a_parameter() {
    let files = [("a.slang", SHARING_SOURCE), ("job.txt", SHARING)];
    let dir = folder("sharing-job", &files);
    let args = [
        "a.slang", "-entry", "cs", "-stage", "compute", "-run", "job.txt",
    ];
    let done = slagc(&dir, &args);
    assert_eq!(done.code, 0, "{}", done.err);
    assert_eq!(done.out, "output result int32_t 1 2 3 4 4 4\n");
}

const TABLES_SOURCE: &str = r#"
interface IRows { float at(uint i); }
struct Rows : IRows
{
    StructuredBuffer<float> rows[];
    __init(StructuredBuffer<float> rows[]) { this.rows = rows; }
    float at(uint i) { return rows[NonUniformResourceIndex(i)][i]; }
}
float use<T : IRows>(T rows, uint i) { return rows.at(i) + 10 * rows.at(i + 1); }
float pass(StructuredBuffer<float> rows[], uint i) { return use(Rows(rows), i); }

StructuredBuffer<float> table[LENGTH];
RWStructuredBuffer<float> result;
[shader("compute")] [numthreads(2, 1, 1)]
void cs(uint3 id : SV_DispatchThreadID)
{
    let all = table;
    result[id.x] = pass(all, id.x);
    result[2 + id.x] = all[id.x * 2][0];
}
"#;

const TABLES: &str = "\
slag-job 1
entry cs
dispatch 1 1 1
buffer table[0] 4 3 - - in 3f800000 0 0
buffer table[1] 4 3 - - in 40000000 40400000 0
buffer table[2] 4 3 - - in 40800000 0 40a00000
buffer result 4 4 - - out 0 0 0 0
";

#[test]
fn arrays_of_buffers_can_forget_their_length() {
    for length in ["3", ""] {
        let source = TABLES_SOURCE.replace("LENGTH", length);
        let dir = folder("tables-job", &[("a.slang", &source), ("job.txt", TABLES)]);
        let args = [
            "a.slang", "-entry", "cs", "-stage", "compute", "-run", "job.txt",
        ];
        let done = slagc(&dir, &args);
        assert_eq!(done.code, 0, "{}", done.err);
        // 1 + 10 * 3 and 3 + 10 * 5, then the first numbers of the first and the last buffer.
        let expected = "output result float 41f80000 42540000 3f800000 40800000\n";
        assert_eq!(done.out, expected);
    }
}

const CONSTANTS_SOURCE: &str = r#"
[[vk::constant_id(0)]] const int count = 2;
[[vk::constant_id(1)]] const bool is_doubled = false;
[[vk::constant_id(2)]] const int size = is_doubled ? count * 2 : count;
static const float scale = 1.0 / size;
RWStructuredBuffer<float> result;
[shader("compute")] [numthreads(count, 1, 1)]
void cs(uint3 id : SV_DispatchThreadID) { result[id.x] = size + scale; }
"#;

const CONSTANTS: &str = "\
slag-job 1
entry cs
dispatch 1 1 1
buffer result 4 4 - - out 0 0 0 0
";

#[test]
fn a_job_sets_constants_as_a_pipeline_does() {
    let result = |more: &str| {
        let job = format!("{CONSTANTS}{more}");
        let files = [("a.slang", CONSTANTS_SOURCE), ("job.txt", &job)];
        let dir = folder("constants-job", &files);
        let args = [
            "a.slang", "-entry", "cs", "-stage", "compute", "-run", "job.txt",
        ];
        let done = slagc(&dir, &args);
        assert_eq!(done.code, 0, "{}", done.err);
        done.out
            .strip_prefix("output result float ")
            .unwrap()
            .trim()
            .to_string()
    };
    // Two threads write 2 + 1 / 2.
    assert_eq!(result(""), "40200000 40200000 0 0");
    // Three threads write 6 + 1 / 6, because the third constant follows the others.
    let three = "data count 3\ndata is_doubled 1\n";
    assert_eq!(result(three), "40c55555 40c55555 40c55555 0");
    // One thread writes 4 + 1 / 4.
    let four = "data count 1\ndata is_doubled 1\ndata size 4\n";
    assert_eq!(result(four), "40880000 0 0 0");
}

const FILLED_SOURCE: &str = r#"
cbuffer Block { float4 v; }
TextureCube<float> sky;
SamplerState s;
RWStructuredBuffer<Atomic<int>> counters;
RWByteAddressBuffer raw;
RWStructuredBuffer<float> result;
[NumThreads(4)]
void cs(uint3 id : SV_DispatchThreadID)
{
    counters[0].add(2);
    counters[1].max(int(id.x));
    raw.Store<bool4>(16, bool4(true, false, true, true), 4);
    result[id.x] = v[id.x] + sky.SampleLevel(s, float3(0, 0, -1), 0);
}
"#;

const FILLED: &str = "\
slag-job 1
entry cs
dispatch 1 1 1
data Block.v.#0 3f800000
data Block.v.#2 40000000
texture sky cube read - 1 1 1 R32Float plain
texels sky 5 0 40400000
sampler s point plain
buffer counters 4 2 - - out 0 0
buffer raw 4 8 - - out 0 0 0 0 0 0 0 0
buffer result 4 4 - - out 0 0 0 0
";

#[test]
fn a_job_fills_components_and_the_faces_of_a_cube() {
    let files = [("a.slang", FILLED_SOURCE), ("job.txt", FILLED)];
    let dir = folder("filled-job", &files);
    let args = [
        "a.slang", "-entry", "cs", "-stage", "compute", "-run", "job.txt",
    ];
    let done = slagc(&dir, &args);
    assert_eq!(done.code, 0, "{}", done.err);
    let expected = "output counters int32_t 8 3\noutput raw - 0 0 0 0 1 0 1 1\n\
        output result float 40800000 40400000 40a00000 40400000\n";
    assert_eq!(done.out, expected);
}

const SHAPES_SOURCE: &str = r#"
[anyValueSize(12)] interface IShape { float area(); }
struct Square : IShape { float side; float area() { return side * side; } }
struct Box : IShape { bool flat; column_major float2x1 size; float area() { return flat ? 0 : size[0][0] * size[1][0]; } }
namespace more { export struct Dot : IShape { float area() { return -1; } }; }
interface IScale { float of(float x); }
struct Twice : IScale { float of(float x) { return 2 * x; } }
struct By : IScale { float n; float of(float x) { return n * x; } }
struct Scene { float bias; IScale scale; }
ConstantBuffer<Scene> scene;
StructuredBuffer<IShape> shapes;
RWStructuredBuffer<float> result;
[shader("compute")] [numthreads(4, 1, 1)]
void cs(uint3 id : SV_DispatchThreadID, uniform IScale last)
{
    result[id.x] = last.of(scene.scale.of(shapes[id.x].area()) + scene.bias);
}
"#;

const SHAPES: &str = "\
slag-job 1
entry cs
dispatch 1 1 1
global-type By
entry-type Twice
conformance Square IShape 5
conformance Box IShape -
data scene.bias 3f800000
object scene.scale By
data scene.scale.n 40400000
object last Twice
object shapes StructuredBuffer<IShape>
object shapes[0] Square
data shapes[0].side 40000000
object shapes[1] Box
data shapes[1].size 40000000 40a00000
object shapes[2] more::Dot
object shapes[3] Square
buffer result 4 4 - - out 0 0 0 0
";

#[test]
fn a_job_puts_objects_into_values_of_interfaces() {
    let files = [("a.slang", SHAPES_SOURCE), ("job.txt", SHAPES)];
    let dir = folder("object-job", &files);
    let args = [
        "a.slang", "-entry", "cs", "-stage", "compute", "-run", "job.txt",
    ];
    let done = slagc(&dir, &args);
    assert_eq!(done.code, 0, "{}", done.err);
    // 2 * (3 * 4 + 1), 2 * (3 * 10 + 1), 2 * (3 * -1 + 1) and 2 * (3 * 0 + 1).
    let expected = "output result float 41d00000 42780000 c0800000 40000000\n";
    assert_eq!(done.out, expected);
    let bytes = SHAPES.replace(
        "object shapes StructuredBuffer<IShape>",
        "buffer shapes 28 4 - - in 0 0 5 0 40400000 0 0 0 0 0 0 0 40000000 41000000 0 0 1 0 0 0 0 0 0 5 0 41200000 0 0",
    );
    let bytes: Vec<&str> = bytes.lines().filter(|l| !l.contains(" shapes[")).collect();
    std::fs::write(dir.join("job.txt"), bytes.join("\n")).unwrap();
    let done = slagc(&dir, &args);
    // 2 * (3 * 9 + 1), 2 * (3 * 16 + 1), 2 * (3 * -1 + 1) and 2 * (3 * 100 + 1).
    let expected = "output result float 42600000 42c40000 c0800000 44168000\n";
    assert_eq!(done.out, expected, "{}", done.err);
}

#[test]
fn types_that_the_command_line_names_have_to_fit() {
    let dir = folder("inside", &[("a.slang", SHAPES_SOURCE)]);
    let message = |more: &[&str]| {
        let start = ["a.slang", "-target", "hlsl", "-entry", "cs"];
        let done = slagc(&dir, &[&start[..], more].concat());
        let codes = done.err.lines().filter(|l| l.starts_with("error["));
        let codes: Vec<String> = codes.map(|l| l[6..12].into()).collect();
        (done.code, codes.join(" "))
    };
    let both = ["-specialize", "By", "-conformance", "Square:IShape=1"];
    assert_eq!(message(&both), (0, "".into()));
    let found = |more: &[&str]| message(more).1;
    assert_eq!(found(&["-specialize", "Square"]), "E38021");
    assert_eq!(found(&["-specialize", "By", ",", "By"]), "E38025");
    assert_eq!(found(&["-conformance", "Round:IShape"]), "E00072");
    assert_eq!(found(&["-conformance", "By:IShape"]), "E00073");
    let same = ["By:IScale", "Square:IShape=1", "Box:IShape=1"].map(|c| ["-conformance", c]);
    assert_eq!(found(&same.concat()), "E50105");
    assert_eq!(message(&["-conformance", "Square"]).0, 2);
}

/// Several attributes have a second spelling with the same meaning.
#[test]
fn attributes_are_known_by_all_their_names() {
    let source = "
        [[gl::binding(3, 1)]] RWStructuredBuffer<int> a;
        [[vk_binding(4)]] RWStructuredBuffer<int> b;
        [Shader(\"compute\")] [NumThreads(2, 3)] void cs() { a[0] = b[0]; }";
    let dir = folder("attributes", &[("a.slang", source)]);
    let done = slagc(&dir, &["a.slang", "-target", "spirv-asm"]);
    assert_eq!(done.code, 0, "{}", done.err);
    for part in [
        "LocalSize 2 3 1",
        "Binding 3",
        "DescriptorSet 1",
        "Binding 4",
    ] {
        assert!(done.out.contains(part), "{part} in {}", done.out);
    }
}

/// The buffer that slag makes for loose parameters is a constant buffer like the others.
#[test]
fn a_shift_moves_the_buffer_of_loose_parameters() {
    let shader = "uniform float4 tint;
[shader(\"fragment\")] float4 fs() : SV_Target { return tint; }
";
    let dir = folder("shifted_globals", &[("a.slang", shader)]);
    let args = ["a.slang", "-target", "glsl", "-fvk-b-shift", "5", "0"];
    let done = slagc(&dir, &args);
    assert_eq!(done.code, 0, "{}", done.err);
    assert!(done.out.contains("layout(binding = 5)"), "{}", done.out);
}

#[test]
fn a_shift_can_move_registers_down_but_not_below_zero() {
    let shader = "cbuffer View : register(b2) { float4x4 view; }
cbuffer Scene : register(b1) { float4 tint; }
[shader(\"fragment\")] float4 fs() : SV_Target { return view[0] + tint; }
";
    let dir = folder("shifts", &[("a.slang", shader)]);
    let shifted = |by: &str| {
        slagc(
            &dir,
            &["a.slang", "-target", "glsl", "-fvk-b-shift", by, "0"],
        )
    };
    let done = shifted("-1");
    assert_eq!(done.code, 0, "{}", done.err);
    assert!(done.out.contains("binding = 1)") && done.out.contains("binding = 0)"));
    let done = shifted("-2");
    assert_eq!(done.code, 2);
    assert!(
        done.err.contains(
            "error[S0702]: 'Scene' has the register 1, which a shift by -2 moves below 0"
        ),
        "{}",
        done.err
    );
    assert!(!done.err.contains("'View'"), "{}", done.err);
}

#[test]
fn a_library_has_its_functions_in_every_language() {
    let source = "export float twice(float x) { return x * 2; }
[shader(\"compute\")] [numthreads(1, 1, 1)] void one() {}
[shader(\"compute\")] [numthreads(1, 1, 1)] void two() {}
";
    let alone = source.lines().next().unwrap();
    let files = [("all.slang", source), ("alone.slang", alone)];
    let dir = folder("libraries", &files);
    for target in ["glsl", "hlsl", "metal", "wgsl"] {
        for (file, _) in files {
            let done = slagc(&dir, &[file, "-target", target, "-whole-program"]);
            assert_eq!(done.code, 0, "{}", done.err);
            assert!(done.out.contains("twice("), "{file} {target}: {}", done.out);
        }
    }
}

/// Build scripts pass options on to the tools that `slangc` calls. slag calls none of them.
#[test]
fn options_for_other_tools_change_nothing() {
    let source = "[shader(\"compute\")] [numthreads(1, 1, 1)] void cs() {}";
    let dir = folder("foreign", &[("a.slang", source)]);
    let with = |more: &[&str]| slagc(&dir, &[&["a.slang", "-target", "hlsl"], more].concat());
    let plain = with(&[]);
    assert_eq!(plain.code, 0, "{}", plain.err);
    for more in [
        &["-Xdxc", "-Vd", "-Xmetal", "-target"][..],
        &[
            "-Xdxc...",
            "-I",
            "b.slang",
            "-Xspirv-opt...",
            "-O",
            "-X.",
            "-Zi",
            "-X.",
        ],
        &["-Xlinker...", "-o", "a.hlsl"],
    ] {
        let done = with(more);
        assert_eq!((done.code, &done.out), (0, &plain.out), "{}", done.err);
    }
    // Where the other compiler would have made the output, its options are missed.
    let dxil = |more: &[&str]| slagc(&dir, &[&["a.slang", "-target", "dxil"], more].concat());
    let done = dxil(&["-Xdxc", "-Vd", "-Xdxc", "-Zi"]);
    assert_eq!(
        (done.code, done.err.matches("S0902").count()),
        (0, 1),
        "{}",
        done.err
    );
    assert_eq!(dxil(&["-Xspirv-opt", "-O"]).err, "");
    for (more, code) in [
        (&["-Xslang", "-O0"][..], "E100000"),
        (&["-Xdxc"], "E100001"),
        (&["-Xdxc...", "-Xfxc...", "-O"], "E100002"),
        (&["-X."], "E100003"),
        (&["-X", "-O"], "E100004"),
    ] {
        let done = with(more);
        assert_eq!(done.code, 1);
        assert!(
            done.err.starts_with(&format!("error[{code}]: ")),
            "{}",
            done.err
        );
    }
}

#[test]
fn options_that_say_the_same_thing_twice_are_refused() {
    let source = "[shader(\"compute\")] [numthreads(1, 1, 1)] void cs() {}";
    let dir = folder("strides", &[("a.slang", source)]);
    let done = slagc(
        &dir,
        &[
            "a.slang",
            "-target",
            "spirv",
            "-spirv-resource-heap-stride",
            "8",
            "-spirv-unified-descriptor-heap-stride",
        ],
    );
    assert_eq!(done.code, 1);
    assert!(done.err.starts_with("error[E57006]: "), "{}", done.err);
}

#[test]
fn a_file_that_cannot_be_written_is_an_error() {
    let source = "[shader(\"compute\")] [numthreads(1, 1, 1)] void cs() {}";
    let dir = folder("unwritten", &[("a.slang", source)]);
    let done = slagc(&dir, &["a.slang", "-target", "hlsl", "-o", "none/a.hlsl"]);
    assert_eq!(done.code, 2);
    assert_eq!(done.err, "error[E00004]: cannot write 'none/a.hlsl'\n");
}

/// A stage is a capability, so a profile can bring it along with its version.
#[test]
fn a_profile_can_name_the_stage_behind_a_plus() {
    let source = "float4 main() : SV_Target { return 1; }";
    let dir = folder("stage_of_profile", &[("a.slang", source)]);
    let with = |profile: &str| {
        slagc(
            &dir,
            &[
                "a.slang", "-target", "glsl", "-entry", "main", "-profile", profile,
            ],
        )
    };
    let done = with("sm_6_0+fragment");
    assert_eq!(done.code, 0, "{}", done.err);
    assert!(done.out.contains("out vec4"), "{}", done.out);
    assert!(with("sm_6_0").err.contains("E38007"));
}

/// Without a version among the capabilities, the output has the one that it names by itself.
#[test]
fn an_extension_alone_keeps_the_version_of_glsl() {
    let source = "RWStructuredBuffer<int> o;
[shader(\"compute\")] [numthreads(1, 1, 1)] void main() { o[0] = 1; }";
    let dir = folder("extension_alone", &[("a.slang", source)]);
    let with = |capability: &str| {
        slagc(
            &dir,
            &["a.slang", "-target", "glsl", "-capability", capability],
        )
    };
    let done = with("GL_EXT_debug_printf");
    assert_eq!(done.code, 0, "{}", done.err);
    assert!(with("GLSL_130").err.contains("E41013"));
}
