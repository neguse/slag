//! How the code is written: the names, the order of the words, and where parentheses stand.

mod common;

use common::*;
use slag::base::List;
use slag::ir::{Lang, Platform, Stage};
use slag::{Code, CodeTarget, EntryRequest, Status, Target};

/// The code for one entry point, `main`.
fn code(source: &str, stage: Stage, lang: Lang) -> String {
    let mut r = request("m.slang");
    r.entries.push(EntryRequest {
        module: 0,
        name: text("main"),
        stage: Some(stage),
        arguments: List::new(),
    });
    r.targets = List::from([Target::Code(CodeTarget::new(Platform::new(lang)))]);
    let answer = session(&[("m.slang", source)]).compile(&r);
    assert_eq!(answer.status, Status::Ok, "{}", pages(&answer));
    match &answer.outputs[0].code[0] {
        Code::Text(text) => text.as_str().into(),
        Code::Spirv(words) => {
            let options = slag::emit::spirv::TextOptions::default();
            let text = slag::emit::spirv::disassemble(words, options);
            text.unwrap().as_str().into()
        }
        Code::Dxil(_) => panic!("this helper does not read DXIL"),
    }
}

/// Fails unless the code has every part.
fn has(code: &str, parts: &[&str]) {
    for part in parts {
        assert!(code.contains(part), "{part} is not in\n{code}");
    }
}

/// A reader who searches for a method finds it by the type that it belongs to.
#[test]
fn functions_have_the_names_of_their_types() {
    let source =
        "interface IShape { float area(); [noinline] float twice() { return area() * 2; } }
struct Square : IShape
{
    float side;
    [noinline] float area() { return side * side; }
    [noinline] __init(float s) { side = s; }
    __subscript(int i) -> float { [noinline] get { return side * i; } }
}
extension Square { [noinline] float edge() { return side * 4; } }
namespace tools { [noinline] float half(float x) { return x / 2; } }
struct Box<T> { T v; [noinline] T read() { return v; } }
RWStructuredBuffer<float> o;
[shader(\"compute\")] [numthreads(1, 1, 1)] void main(uint i : SV_GroupIndex)
{
    Square s = Square(o[i]);
    Box<float> b = { o[1] };
    o[0] = s.twice() + s[int(i)] + s.edge() + tools::half(o[2]) + b.read();
}";
    let names = [
        "Square_area_0(",
        "IShape_twicex24defaultImpl_0(",
        "Square_x24init_0(",
        "Square_edge_0(",
        "tools_half_0(",
        "Box_read_0(",
    ];
    for lang in [Lang::Hlsl, Lang::Glsl, Lang::Metal, Lang::Wgsl] {
        has(&code(source, Stage::Compute, lang), &names);
    }
    let spirv = code(source, Stage::Compute, Lang::Spirv);
    has(
        &spirv,
        &["\"Square.area\"", "\"tools.half\"", "\"Box.read\""],
    );
}

/// A struct has other offsets in a uniform buffer than in a storage buffer, and its name says which ones.
#[test]
fn types_in_memory_say_which_layout_they_have() {
    let source = "struct Item { float a; float b; int k[2]; }
ConstantBuffer<Item> u; StructuredBuffer<Item> s; RWStructuredBuffer<float> o;
[shader(\"compute\")] [numthreads(1, 1, 1)] void main(uint i : SV_GroupIndex)
{ o[i] = u.a + u.k[i] + s[i].b + s[i].k[1]; }";
    let spirv = code(source, Stage::Compute, Lang::Spirv);
    has(&spirv, &["OpName %Item_std140 ", "OpName %Item_std430 "]);
    let wgsl = code(source, Stage::Compute, Lang::Wgsl);
    has(&wgsl, &["struct Item_std140_0", "struct Item_std430_0"]);
    // In MSL this struct lies in memory as the source says it, so its name tells nothing else.
    let metal = code(source, Stage::Compute, Lang::Metal);
    assert!(!metal.contains("natural"), "{metal}");
}

/// The functions of the library are not the user's, so a short one does not stand between the user's code and its operations.
#[test]
fn short_functions_of_the_library_are_written_in_place() {
    let source = "[noinline] float mine(float x) { return x * 2; }
RWStructuredBuffer<float> o; RWByteAddressBuffer raw; Texture2D<float> t;
[shader(\"compute\")] [numthreads(1, 1, 1)] void main(uint3 i : SV_DispatchThreadID)
{ uint old; raw.InterlockedAdd(4, 1, old); o[0] = mine(o[1]) + t[i.xy] + old; }";
    let spirv = code(source, Stage::Compute, Lang::Spirv);
    assert_eq!(spirv.matches("OpFunctionCall").count(), 1, "{spirv}");
}

/// Many readers do not know which of these operators binds more, and WGSL does not even allow all of them side by side.
#[test]
fn mixed_operators_have_parentheses() {
    let source = "RWStructuredBuffer<uint> o; RWStructuredBuffer<float> f;
[shader(\"compute\")] [numthreads(1, 1, 1)] void main()
{
    uint a = o[0], b = o[1], c = o[2];
    o[3] = a & b | c;
    o[5] = a + b < c ? 1 : 2;
    o[6] = a + b + c * 2;
    o[7] = a | b | c;
}";
    for lang in [Lang::Hlsl, Lang::Glsl, Lang::Metal, Lang::Wgsl] {
        let two = if lang == Lang::Wgsl { "u32(2)" } else { "2U" };
        has(
            &code(source, Stage::Compute, lang),
            &[
                "(a_0 & b_0) | c_0",
                "(a_0 + b_0) < c_0",
                &format!("a_0 + b_0 + c_0 * {two};"),
                "a_0 | b_0 | c_0",
            ],
        );
    }
}

#[test]
fn a_texture_of_samples_keeps_their_number_in_hlsl() {
    let source = "Texture2DMS<float4, 8> many; Texture2DMS<float4> some;
[shader(\"fragment\")] float4 main(float4 at : SV_Position) : SV_Target
{ return many.Load(int2(at.xy), 1) + some.Load(int2(at.xy), 0); }";
    let hlsl = code(source, Stage::Fragment, Lang::Hlsl);
    has(
        &hlsl,
        &[
            "Texture2DMS<float4, 8> many_0",
            "Texture2DMS<float4> some_0",
        ],
    );
}

/// A case of WGSL ends by itself, and a `break` in the middle of one still leaves the `switch`.
#[test]
fn only_a_break_that_leaves_early_is_written_in_wgsl() {
    let source = "RWStructuredBuffer<int> o;
[shader(\"compute\")] [numthreads(1, 1, 1)] void main()
{
    switch (o[0])
    {
    case 0: o[1] = 1; break;
    case 1: if (o[2] > 0) { o[3] = 1; break; } o[4] = 1; break;
    default: o[5] = 1; break;
    }
}";
    let wgsl = code(source, Stage::Compute, Lang::Wgsl);
    assert!(wgsl.matches("break;").count() <= 1, "{wgsl}");
    let hlsl = code(source, Stage::Compute, Lang::Hlsl);
    assert!(hlsl.matches("break;").count() >= 3, "{hlsl}");
}

/// The rules of SPIR-V ask for one of two decorations at each variable that holds addresses.
#[test]
fn variables_with_addresses_may_share_their_targets() {
    let source = "static int* one; static int* many[2]; [[vk::push_constant]] int* from;
[shader(\"compute\")] [numthreads(1, 1, 1)] void main(uint i : SV_GroupIndex)
{ one = from; many[i] = from + i; many[1 - i] = from; use(i); }
[noinline] void use(uint i) { one[0] += many[i][1]; }";
    let spirv = code(source, Stage::Compute, Lang::Spirv);
    has(
        &spirv,
        &[
            "OpDecorate %one AliasedPointer",
            "OpDecorate %many AliasedPointer",
        ],
    );
}

#[test]
fn attachments_can_be_chosen_by_each_pixel() {
    let source =
        "[[vk::input_attachment_index(0)]] SubpassInput<float4> inputs[4]; cbuffer C { uint k; }
[shader(\"fragment\")] float4 main(nointerpolation uint i : I) : SV_Target
{ return inputs[NonUniformResourceIndex(i)].SubpassLoad() + inputs[k].SubpassLoad(); }";
    has(
        &code(source, Stage::Fragment, Lang::Spirv),
        &[
            "OpCapability InputAttachmentArrayDynamicIndexing",
            "OpCapability InputAttachmentArrayNonUniformIndexing",
        ],
    );
}
