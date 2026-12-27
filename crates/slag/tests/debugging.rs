//! What a debugger learns about the variables of the source.

mod common;

use common::*;
use slag::base::List;
use slag::emit::dxil;
use slag::emit::spirv;
use slag::ir::{Lang, Platform, Stage};
use slag::{Answer, Code, CodeTarget, EntryRequest, Lines, Status, Target};
use std::collections::HashMap;

/// Compiles the function `main` for several targets.
fn compile(source: &str, targets: &[(Lang, Lines)]) -> Answer {
    let mut request = request("main.slang");
    request.entries.push(EntryRequest {
        module: 0,
        name: text("main"),
        stage: Some(Stage::Compute),
        arguments: List::new(),
    });
    let target = |&(lang, lines): &(Lang, Lines)| {
        let mut target = CodeTarget::new(Platform::new(lang));
        target.lines = lines;
        Target::Code(target)
    };
    request.targets = targets.iter().map(target).collect();
    session(&[("main.slang", source)]).compile(&request)
}

fn code(answer: &Answer, target: usize) -> String {
    assert_eq!(answer.status, Status::Ok, "{}", pages(answer));
    match &answer.outputs[target].code[0] {
        Code::Text(t) => t.to_string(),
        Code::Spirv(words) => {
            let text = spirv::disassemble(words, spirv::TextOptions::default());
            text.unwrap().to_string()
        }
        Code::Dxil(bytes) => {
            let bitcode = dxil::container::bitcode(bytes).unwrap();
            dxil::print(&dxil::read(bitcode).unwrap()).to_string()
        }
    }
}

/// What a constant has by default is found without running code, whether or not a debugger shows the variables of that code.
#[test]
fn constants_stay_known() {
    let source = "
bool is_large(int n) { return n > 16; }
[[vk::constant_id(0)]] const int count = 4;
[[vk::constant_id(1)]] const bool has_many = is_large(count) || count == 7;
RWStructuredBuffer<int> result;
[numthreads(1, 1, 1)] void main() { result[0] = has_many ? 1 : 2; }";
    for lines in [Lines::None, Lines::Full] {
        let a = compile(source, &[(Lang::Dxil, lines)]);
        assert_eq!(a.status, Status::Ok, "{}", pages(&a));
    }
}

/// Every value or place that SPIR-V tells for a variable, in the order of the code, with the line that a debugger shows for it.
///
/// A place in memory stands behind `in`, and `_` is a value without a name. A line that the block has not told yet is `-`.
fn told_in_spirv(source: &str) -> Vec<String> {
    let code = code(&compile(source, &[(Lang::Spirv, Lines::Full)]), 0);
    let mut texts = HashMap::new();
    let mut names = HashMap::new();
    let mut line = "-";
    let mut told = Vec::new();
    for l in code.lines() {
        let words: Vec<&str> = l.split_whitespace().collect();
        match words[..] {
            [id, "=", "OpString", text, ..] => {
                texts.insert(id, text.trim_matches('"').to_string());
            }
            [_, "=", "OpLabel", ..] => line = "-",
            [id, "=", "OpExtInst", _, _, what, ref rest @ ..] => match what {
                "DebugLocalVariable" => {
                    names.insert(id, texts[rest[0]].clone());
                }
                "DebugLine" => line = rest[1].trim_start_matches("%uint_"),
                "DebugValue" | "DebugDeclare" => {
                    let steps = rest[3..].iter().take_while(|w| **w != ";");
                    let steps = steps.map(|s| format!("[{}]", s.trim_start_matches("%int_")));
                    let how = if what == "DebugValue" { "=" } else { "in" };
                    let name = &names[rest[0]];
                    let way: String = steps.collect();
                    let value = rest[1].trim_start_matches('%');
                    let has_name = value.contains(|c: char| !c.is_ascii_digit());
                    let value = if has_name { value } else { "_" };
                    told.push(format!("{line}: {name}{way} {how} {value}"));
                }
                _ => {}
            },
            _ => {}
        }
    }
    told
}

/// The variables that SPIR-V describes for a debugger, with their types as the source writes them.
fn described_in_spirv(source: &str) -> Vec<String> {
    let code = code(&compile(source, &[(Lang::Spirv, Lines::Full)]), 0);
    let mut texts = HashMap::new();
    let mut variables = Vec::new();
    for l in code.lines() {
        let words: Vec<&str> = l.split_whitespace().collect();
        match words[..] {
            [id, "=", "OpString", text, ..] => {
                texts.insert(id, text.trim_matches('"').to_string());
            }
            [id, "=", "OpExtInst", _, _, what, name, ty, ..] => {
                let count = ty.trim_start_matches("%uint_");
                let text = match what {
                    "DebugTypeBasic" => texts[name].clone(),
                    "DebugTypeVector" => format!("{}{count}", texts[name]),
                    "DebugTypeArray" => format!("{}[{count}]", texts[name]),
                    "DebugLocalVariable" => {
                        variables.push(format!("{}: {}", texts[name], texts[ty]));
                        continue;
                    }
                    _ => continue,
                };
                texts.insert(id, text);
            }
            _ => {}
        }
    }
    variables
}

/// The same for DXIL. The part of a variable is named by its bits.
fn told_in_dxil(source: &str) -> Vec<String> {
    told_in(&code(&compile(source, &[(Lang::Dxil, Lines::Full)]), 0))
}
fn told_in(code: &str) -> Vec<String> {
    let nodes: HashMap<&str, &str> = code
        .lines()
        .filter_map(|l| l.split_once(" = !DI"))
        .collect();
    let within = |text: &str, from: &str, to: char| {
        let (_, rest) = text.split_once(from)?;
        Some(rest.split(to).next().unwrap().to_string())
    };
    let mut told = Vec::new();
    for l in code.lines() {
        let Some((_, call)) = l.split_once("@llvm.dbg.") else {
            continue;
        };
        let (Some((what, args)), Some((_, place))) = (call.split_once('('), l.split_once("!dbg "))
        else {
            continue;
        };
        let args: Vec<&str> = args.split("metadata ").skip(1).collect();
        let node = |word: &str| nodes[word.trim_end_matches([',', ' ', ')'])];
        let node_of = |word: &str| node(word.split([',', ')']).next().unwrap());
        let name = within(node_of(args[1]), "name: \"", '"').unwrap();
        let bits = within(node_of(args[2]), "piece, ", ')').unwrap_or_default();
        let bits = bits.split(", ").next().unwrap();
        let part = if bits.is_empty() {
            String::new()
        } else {
            format!("[{bits}]")
        };
        let line = within(node(place.split(' ').next().unwrap()), "line: ", ',').unwrap();
        let how = if what == "value" { "=" } else { "in" };
        // The type may have spaces, and the value has none.
        let value = args[0].split(',').next().unwrap();
        let value = value.split(' ').next_back().unwrap();
        told.push(format!("{line}: {name}{part} {how} {value}"));
    }
    told
}

/// With a struct whose first field has no data, and names that hide others.
const PROGRAM: &str = "struct Mark {};
struct Pair { Mark mark; float a; int b[2]; };
RWStructuredBuffer<float> outs;

float twice(inout float v, const float unused)
{
    v = v * 2;
    return v;
}

[numthreads(1, 1, 1)]
void main(uint3 id : SV_DispatchThreadID)
{
    Mark nothing;
    Pair p = { nothing, 3, { 4, 5 } };
    p.b[1] = 6;
    const int seven = 7;
    float weights[4] = { 1, 2, 3, 4 };
    float v = twice(p.a, 8) + weights[id.y & 3];
    float sums[4] = { 1, 2, 3, 4 };
    sums[id.y & 3] = v;
    v = sums[id.z & 3];
    if (id.x == 1)
    {
        int v = p.b[1];
        p.b[0] = v;
    }
    outs[0] = v + p.b[0];
}
";

#[test]
fn spirv_tells_what_each_variable_is() {
    let expected = [
        "5: v in v",
        "5: unused = unused",
        "12: id = id",
        "15: p = _",
        "16: p[1][1] = int_6",
        "17: seven = int_7",
        "18: weights = _",
        "19: p[0] = p",
        "19: v = v_0",
        // Its elements are found by an index, so it lies in a struct, which the source does not have.
        "20: sums = _",
        "21: sums = _",
        "22: v = v_1",
        "25: v = int_6",
        "26: p[1][0] = int_6",
        "-: p[1][0] = int_4",
        "-: p[1][0] = p_0",
    ];
    assert_eq!(told_in_spirv(PROGRAM), expected);
}

/// Everything is in one function there, so a variable of `twice` is told together with the one of `main` that it changes.
#[test]
fn dxil_tells_what_each_variable_is() {
    let expected = [
        "12: id[0] = %id.i0",
        "12: id[32] = %id.i1",
        "12: id[64] = %id.i2",
        "15: p[0] = 3.000000e+00",
        "15: p[32] = 4",
        "15: p[64] = 5",
        "16: p[64] = 6",
        "17: seven = 7",
        "18: weights[0] = 1.000000e+00",
        "18: weights[32] = 2.000000e+00",
        "18: weights[64] = 3.000000e+00",
        "18: weights[96] = 4.000000e+00",
        "0: v = 3.000000e+00",
        "5: unused = 8.000000e+00",
        "7: v = 6.000000e+00",
        "19: p[0] = 6.000000e+00",
        "19: v = %v",
        "20: sums in %sums",
        "22: v = %v.1",
        "25: v = 6",
        "26: p[32] = 6",
        "0: p[32] = 4",
        "0: p[32] = %p",
    ];
    assert_eq!(told_in_dxil(PROGRAM), expected);
}

/// What a caller gives is known only inside of the function, so the metadata of the whole module cannot name it.
#[test]
fn dxil_tells_what_an_exported_function_takes() {
    let source = "
export float scale(float by, int2 at, bool is_on, inout float sum)
{
    float twice = by * 2;
    sum += twice;
    return is_on ? twice + at.y : by;
}";
    let mut request = request("main.slang");
    let mut target = CodeTarget::new(Platform::new(Lang::Dxil));
    target.lines = Lines::Full;
    target.library = true;
    request.targets = List::from([Target::Code(target)]);
    let answer = session(&[("main.slang", source)]).compile(&request);
    let expected = [
        "0: sum in %sum",
        "2: by = %0",
        "2: at[32] = %at.i1",
        "2: is_on = %2",
        "4: twice = %twice",
    ];
    assert_eq!(told_in(&code(&answer, 0)), expected);
}

#[test]
fn a_loop_tells_its_variables_anew() {
    let source = "RWStructuredBuffer<int> outs;
[numthreads(1, 1, 1)]
void main()
{
    int sum = 0;
    for (int i = 0; i < 4; i++)
    {
        if (outs[i] == 0)
            continue;
        int next = sum + i;
        sum = next;
    }
    outs[0] = sum;
}
";
    let expected = [
        "5: sum = int_0",
        "6: i = int_0",
        "-: sum = _",
        "-: i = _",
        "10: next = next",
        "11: sum = next",
        "-: sum = _",
        "-: i = _",
        "6: i = i",
        "-: sum = _",
        "-: i = _",
    ];
    assert_eq!(told_in_spirv(source), expected);
}

/// Other compilers read some lists wrongly, so the code has other types, or a table and no list at all.
#[test]
fn a_list_shows_as_the_source_has_it() {
    let source = "RWStructuredBuffer<uint> outs;
[numthreads(1, 1, 1)]
void main(uint3 id : SV_DispatchThreadID)
{
    bool seen[3] = { false, true, false };
    seen[id.x] = true;
    float3 ways[2] = { float3(0, 1, 0), float3(0, 0, 1) };
    ways[id.y] = float3(id);
    int2 steps[2];
    steps[0] = int2(4, 5);
    steps[1].y = 6;
    steps[1].x = 7;
    outs[0] = uint(seen[id.z]) + uint(ways[id.z].x) + steps[id.z].x;
}
";
    let types = [
        "id: uint3",
        "seen: bool[3]",
        "ways: float3[2]",
        "steps: int2[2]",
    ];
    assert_eq!(described_in_spirv(source), types);
    let told = [
        "3: id = id",
        "5: seen = _",
        "5: seen = _",
        "6: seen = _",
        "7: ways = _",
        "7: ways = _",
        "8: ways = _",
        "10: steps[0] = _",
        "11: steps[1][1] = int_6",
        "12: steps[1][0] = int_7",
    ];
    assert_eq!(told_in_spirv(source), told);
}

/// A texture has no bits that a debugger could read, but the numbers beside it have.
#[test]
fn a_struct_with_a_texture_shows_its_data() {
    let source = "struct Material { Texture2D<float4> map; float3 color; float scale[4]; };
Texture2D<float4> images[2];
RWStructuredBuffer<float4> outs;
float4 shade(Material m)
{
    m.color *= 2;
    return m.map[uint2(1, 2)] * float4(m.color, 1);
}
[numthreads(1, 1, 1)]
void main(uint3 id : SV_DispatchThreadID)
{
    Material own;
    own.map = images[0];
    own.color = float3(1, 2, 3);
    own.scale[id.x] = 5;
    if (id.y == 1)
        own.map = images[1];
    Texture2D<float4> only = own.map;
    outs[0] = shade(own) * own.scale[id.z];
}
";
    let expected = [
        "4: m[0] = m_0",
        "4: m[1] = _",
        "6: m[0] = m_2",
        "10: id = id",
        "12: own[1] = _",
        "14: own[0] = _",
        "15: own[1] = _",
    ];
    assert_eq!(told_in_spirv(source), expected);
    let expected = [
        "10: id[0] = %id.i0",
        "10: id[32] = %id.i1",
        "10: id[64] = %id.i2",
        "12: own[96] in %own",
        "14: own[0] = 1.000000e+00",
        "14: own[32] = 2.000000e+00",
        "14: own[64] = 3.000000e+00",
        "4: m[0] = 1.000000e+00",
        "4: m[32] = 2.000000e+00",
        "4: m[64] = 3.000000e+00",
        "6: m[0] = 2.000000e+00",
        "6: m[32] = 4.000000e+00",
        "6: m[64] = 6.000000e+00",
    ];
    assert_eq!(told_in_dxil(source), expected);
}

/// Without the variables these programs are fine, and with them they are too.
#[test]
fn what_a_debugger_shows_is_no_reason_to_refuse_a_program() {
    // Vulkan has one block of push constants, and the value of the parameter would come from a second one.
    let blocks = "struct Push { float4 a; };
[[vk::push_constant]] uniform Push push;
RWStructuredBuffer<float> outs;
[numthreads(1, 1, 1)] void main(uniform float unused) { outs[0] = push.a.y; }
";
    // Direct3D has no pointers.
    let pointer = "RWStructuredBuffer<int> outs;
[numthreads(1, 1, 1)] void main(uniform int* p) { let next = p[1]; outs[0] = 1; }
";
    for (lang, source) in [
        (Lang::Spirv, blocks),
        (Lang::Spirv, pointer),
        (Lang::Dxil, pointer),
    ] {
        let answer = compile(source, &[(lang, Lines::Full)]);
        assert_eq!(answer.status, Status::Ok, "{}", pages(&answer));
        assert_eq!(codes(&answer), [""; 0]);
    }
}

/// The program is lowered once for all targets of a request.
#[test]
fn other_targets_do_not_change() {
    let source = "RWStructuredBuffer<float> outs;
float change(inout float v) { v += 1; return v; }
[numthreads(1, 1, 1)]
void main(uint3 id : SV_DispatchThreadID)
{
    float unset;
    let named = change(outs[id.x]);
    float all[3] = { named, unset, 1 };
    outs[id.y] = all[id.z % 3];
}
";
    let others = [Lang::Metal, Lang::Spirv, Lang::Dxil, Lang::Hlsl].map(|l| (l, Lines::Lines));
    let alone = compile(source, &others);
    let mut all = Vec::from([(Lang::Spirv, Lines::Full)]);
    all.extend(others);
    let together = compile(source, &all);
    assert_eq!(codes(&alone), ["E40100", "E41016"]);
    assert_eq!(pages(&alone), pages(&together));
    for k in 0..others.len() {
        assert_eq!(code(&alone, k), code(&together, k + 1));
    }
}
