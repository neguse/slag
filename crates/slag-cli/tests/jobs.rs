//! What the interpreter does with a job for each target that it stands in for, and with inputs of all kinds.

use crate::common::{Done, folder, slagc};

/// Runs a job for the function `cs`. The text of the job is what follows the size of the dispatch.
fn run(name: &str, source: &str, job: &str, options: &[&str]) -> Done {
    let job = format!("slag-job 1\nentry cs\ndispatch 1 1 1\n{job}");
    let dir = folder(name, &[("a.slang", source), ("job.txt", &job)]);
    let mut args = vec!["a.slang", "-entry", "cs", "-stage", "compute"];
    args.extend(options);
    args.extend(["-run", "job.txt"]);
    slagc(&dir, &args)
}

fn output(name: &str, source: &str, job: &str, options: &[&str]) -> String {
    let done = run(name, source, job, options);
    assert_eq!(done.code, 0, "{options:?}: {}", done.err);
    done.out
}

#[test]
fn memory_and_branches_are_those_of_the_target() {
    // The next vector of three numbers in an array starts after 16 bytes for Vulkan and WebGPU, and after 12 elsewhere.
    let source = r#"
struct Item { float3 a[2]; uint b; }
StructuredBuffer<Item> items;
RWStructuredBuffer<uint> result;
[shader("compute")] [numthreads(1, 1, 1)] void cs()
{
    result[0] = items[1].b;
    __target_switch
    {
    case metal: result[1] = 1; break;
    case spirv: result[1] = 2; break;
    case hlsl: result[1] = 3; break;
    default: result[1] = 4; break;
    }
}
"#;
    // Each word of the buffer is its own number.
    let words: Vec<String> = (0..24).map(|n| format!("{n:x}")).collect();
    let words = words.join(" ");
    let job = format!("buffer items 0 24 - - in {words}\nbuffer result 4 2 - - out 0 0\n");
    for (target, expected) in [
        ("metal", "d 1"),
        ("spirv", "14 2"),
        ("hlsl", "d 3"),
        ("wgsl", "14 4"),
    ] {
        let out = output("job-targets", source, &job, &["-target", target]);
        assert_eq!(
            out,
            format!("output result uint32_t {expected}\n"),
            "{target}"
        );
    }
}

#[test]
fn a_target_without_a_case_is_named() {
    let source = r#"
RWStructuredBuffer<uint> result;
[shader("compute")] [numthreads(1, 1, 1)] void cs()
{
    __target_switch { case metal: result[0] = 1; break; }
}
"#;
    let job = "buffer result 4 1 - - out 0\n";
    let done = run("job-case", source, job, &["-target", "wgsl"]);
    assert_eq!(done.code, 1);
    assert!(done.err.contains("'wgsl'"), "{}", done.err);
}

#[test]
fn a_block_of_glsl_can_end_with_an_open_list() {
    let source = r#"
buffer Block { int count; int rest[]; } block;
[shader("compute")] [numthreads(4, 1, 1)] void cs(uint3 id : SV_DispatchThreadID)
{
    if (id.x < block.count) block.rest[id.x] += block.rest.length();
}
"#;
    let whole = "buffer block 0 5 - - out 3 a b c d\n";
    // The host names the elements, and they have to be where the program reads them.
    let named = "buffer block 0 5 - - out 0 0 0 0 0\ndata block[0].count 1\n\
        data block[0].rest[0] 20\ndata block[0].rest[3] 7\n";
    for target in [&[][..], &["-target", "spirv"], &["-target", "glsl"]] {
        let options = [&["-allow-glsl"], target].concat();
        let out = output("job-tail", source, whole, &options);
        assert_eq!(out, "output block - 3 e f 10 d\n", "{target:?}");
        let out = output("job-tail-named", source, named, &options);
        assert_eq!(out, "output block - 1 24 0 0 7\n", "{target:?}");
    }
}

#[test]
fn data_that_nobody_sets_is_zero() {
    let source = r#"
cbuffer Block { int set; int unset; }
uniform float2 more;
RWStructuredBuffer<float> result;
[shader("compute")] [numthreads(1, 1, 1)] void cs(uniform int last)
{
    result[0] = set + unset + more.y + last;
}
"#;
    let job = "data Block.set 2\nbuffer result 4 1 - - out 3f800000\n";
    let out = output("job-unset", source, job, &[]);
    assert_eq!(out, "output result float 40000000\n");
}

#[test]
fn an_address_can_be_kept_as_a_number() {
    let source = r#"
struct Places { uint64_t number; int* pointer; }
ConstantBuffer<Places> places;
RWStructuredBuffer<int> result;
[shader("compute")] [numthreads(1, 1, 1)] void cs()
{
    result[0] = ((int*)places.number)[1] + places.pointer[2];
}
"#;
    let job = "buffer places.number 4 2 - - in 1 20\nbuffer places.pointer 4 3 - - in 1 2 300\n\
        buffer result 4 1 - - out 0\n";
    let out = output("job-address", source, job, &[]);
    assert_eq!(out, "output result int32_t 320\n");
}

#[test]
fn all_samples_of_a_texel_get_its_number() {
    let source = r#"
Texture2DMS<uint> t;
RWStructuredBuffer<uint> result;
[shader("compute")] [numthreads(4, 1, 1)] void cs(uint3 id : SV_DispatchThreadID)
{
    result[id.x] = t.Load(int2(1, 0), id.x);
}
"#;
    let job = "texture t 2d read - 2 1 4 R32Uint plain\ntexels t 0 0 1 2 3 4\n\
        buffer result 4 4 - - out 0 0 0 0\n";
    let out = output("job-samples", source, job, &[]);
    assert_eq!(out, "output result uint32_t 2 2 2 2\n");
}

#[test]
fn a_write_to_a_component_that_does_not_exist_changes_nothing() {
    let source = r#"
RWTexture2D<float4> image;
RWStructuredBuffer<float4> result;
[shader("compute")] [numthreads(1, 1, 1)] void cs(uniform uint last)
{
    image[uint2(0, 0)].yw = float2(1, 2);
    image[uint2(1, 0)][last] = 1;
    image[uint2(2, 0)][last + 1] = 1;
    for (uint i = 0; i < 3; i++)
        result[i] = image[uint2(i, 0)];
}
"#;
    let job = "texture image 2d read_write - 3 1 1 RGBA32Float plain\ndata last 3\n\
        buffer result 10 3 - - out 0 0 0 0 0 0 0 0 0 0 0 0\n";
    let out = output("job-components", source, job, &[]);
    let one = "0 3f800000 0 40000000 0 0 0 3f800000 0 0 0 0";
    assert_eq!(out, format!("output result float {one}\n"));
}

#[test]
fn threads_can_fill_an_array_together() {
    let source = r#"
groupshared int parts[4];
RWStructuredBuffer<int> result;
void fill(out int all[4], int i)
{
    all[i] = i + 1;
    GroupMemoryBarrierWithGroupSync();
}
[shader("compute")] [numthreads(4, 1, 1)] void cs(int i : SV_GroupIndex)
{
    fill(parts, i);
    result[i] = parts[3 - i];
}
"#;
    let job = "buffer result 4 4 - - out 0 0 0 0\n";
    let out = output("job-parts", source, job, &[]);
    assert_eq!(out, "output result int32_t 4 3 2 1\n");
}

#[test]
fn waves_know_truth_and_the_threads_before() {
    let source = r#"
RWStructuredBuffer<uint> result;
[shader("compute")] [numthreads(4, 1, 1)] void cs(uint i : SV_GroupIndex)
{
    uint r = WavePrefixCountBits(i != 1);
    r |= WaveActiveAllEqual(i < 4) ? 0x10 : 0;
    r |= WaveReadLaneAt(i == 2, 2) ? 0x100 : 0;
    r |= WaveReadLaneFirst(i == 2) ? 0x1000 : 0;
    result[i] = r;
}
"#;
    let job = "buffer result 4 4 - - out 0 0 0 0\n";
    let out = output("job-waves", source, job, &[]);
    assert_eq!(out, "output result uint32_t 110 111 111 112\n");
}

/// Two files, with three functions that can start. Only one of them says for which stage it is.
const FILES: [(&str, &str); 2] = [
    (
        "a.slang",
        "RWStructuredBuffer<uint> result;
[shader(\"compute\")] [numthreads(1, 1, 1)] void first() { result[0] = 1; }
[numthreads(1, 1, 1)] void second() { result[0] = 2; }
",
    ),
    (
        "b.hlsl",
        "RWStructuredBuffer<uint> other;
[numthreads(1, 1, 1)] void third() { other[0] = 3; }
",
    ),
];

/// Runs a job that has these lines about the function and its buffer.
fn run_one(name: &str, lines: &str, args: &[&str]) -> Done {
    let job = format!("slag-job 1\ndispatch 1 1 1\n{lines} 4 1 - - out 0\n");
    let dir = folder(name, &[FILES[0], FILES[1], ("job.txt", &job)]);
    slagc(&dir, &[args, &["-run", "job.txt"]].concat())
}

#[test]
fn the_function_of_the_job_runs() {
    let cases: [(&str, &str, &[&str]); 7] = [
        ("first", "1", &["a.slang"]),
        ("second", "2", &["a.slang"]),
        ("second", "2", &["a.slang", "-stage", "compute"]),
        ("second", "2", &["a.slang", "-target", "metal"]),
        ("second", "2", &["a.slang", "-entry", "second"]),
        (
            "second",
            "2",
            &["a.slang", "-entry", "first", "-entry", "second"],
        ),
        ("third", "3", &["a.slang", "b.hlsl", "-entry", "third"]),
    ];
    for (function, number, args) in cases {
        let buffer = if number == "3" { "other" } else { "result" };
        let lines = format!("entry {function}\nbuffer {buffer}");
        let done = run_one("job-function", &lines, args);
        let expected = format!("output {buffer} uint32_t {number}\n");
        assert_eq!(done.out, expected, "{function} {args:?}: {}", done.err);
    }
}

#[test]
fn a_job_whose_function_is_in_doubt_does_not_run() {
    let cases: [(&str, &[&str], &str); 3] = [
        (
            "entry second\nbuffer result",
            &["a.slang", "-entry", "first"],
            "the job runs 'second', but no '-entry' names it",
        ),
        (
            "entry third\nbuffer other",
            &["a.slang", "b.hlsl"],
            "write '-entry third' behind that file",
        ),
        (
            "buffer result",
            &["a.slang"],
            "add a line 'entry <function>'",
        ),
    ];
    for (lines, args, expected) in cases {
        let done = run_one("job-doubt", lines, args);
        assert_eq!((done.code, done.out.as_str()), (1, ""), "{args:?}");
        assert!(done.err.contains(expected), "{}", done.err);
    }
}
