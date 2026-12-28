//! How the code is written: the names, the order of the words, and where parentheses stand.

mod common;

use common::*;
use slag::base::List;
use slag::ir::{Lang, Platform, Stage};
use slag::{Code, CodeTarget, EntryRequest, Language, Status, Target};

/// The code for one entry point, `main`.
fn code(source: &str, stage: Stage, lang: Lang) -> String {
    code_for(source, stage, Platform::new(lang))
}

fn code_for(source: &str, stage: Stage, platform: Platform) -> String {
    let mut r = request("m.slang");
    r.entries.push(EntryRequest {
        module: 0,
        name: text("main"),
        stage: Some(stage),
        arguments: List::new(),
    });
    r.targets = List::from([Target::Code(CodeTarget::new(platform))]);
    let answer = session(&[("m.slang", source)]).compile(&r);
    assert_eq!(answer.status, Status::Ok, "{}", pages(&answer));
    match &answer.outputs[0].code[0] {
        Code::Text(text) => text.as_str().into(),
        Code::Spirv(words) => {
            let options = slag::emit::spirv::TextOptions::default();
            let text = slag::emit::spirv::disassemble(words, options);
            text.unwrap().as_str().into()
        }
        Code::Dxil(container) => {
            let code = slag::emit::dxil::container::bitcode(container).unwrap();
            let module = slag::emit::dxil::read(code).unwrap();
            slag::emit::dxil::print(&module).as_str().into()
        }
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
    o[5] = b + c < a ? 1 : 2;
    o[6] = a + b + c * 2;
    o[7] = a | b | c;
}";
    for lang in [Lang::Hlsl, Lang::Glsl, Lang::Metal, Lang::Wgsl] {
        let two = if lang == Lang::Wgsl { "u32(2)" } else { "2U" };
        has(
            &code(source, Stage::Compute, lang),
            &[
                "(a_0 & b_0) | c_0",
                "(b_0 + c_0) < a_0",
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

/// Who writes `[branch]` wants the skipped side not to run, so it does not become a selection between two values.
#[test]
fn a_demanded_branch_stays_a_branch() {
    let source = "cbuffer C { uint k; float4 a; } RWStructuredBuffer<float4> o;
[shader(\"compute\")] [numthreads(1, 1, 1)] void main()
{
    float4 x = a;
    [branch] if (k > 3) x = a * 2; else x = a + 1;
    uint y = 1;
    if (k > 4) y = 2;
    o[0] = x; o[1] = y;
}";
    let hlsl = code(source, Stage::Compute, Lang::Hlsl);
    has(&hlsl, &["[branch]\n    if(C_0.k_0 > 3U)", "k_0 > 4U ?"]);
    let spirv = code(source, Stage::Compute, Lang::Spirv);
    has(&spirv, &["DontFlatten", "OpSelect"]);
}

/// Another invocation writes what a shader reads, so the word matters for a buffer without a store as well.
#[test]
fn a_coherent_buffer_that_is_only_read_stays_coherent() {
    let source = "globallycoherent RWStructuredBuffer<uint> shared; RWStructuredBuffer<uint> o;
[shader(\"compute\")] [numthreads(1, 1, 1)] void main() { o[0] = shared[1]; }";
    let glsl = code(source, Stage::Compute, Lang::Glsl);
    has(&glsl, &["coherent layout(std430, binding = 0)"]);
    let spirv = code(source, Stage::Compute, Lang::Spirv);
    has(&spirv, &["OpDecorate %shared Coherent"]);
}

/// GLSL reads an image only if its format is known, so the format follows the type of the texels.
#[test]
fn images_of_small_integers_have_a_format() {
    let source = "RWTexture2D<uint8_t4> bytes; RWTexture2D<int16_t2> pairs;
[shader(\"compute\")] [numthreads(1, 1, 1)] void main(uint2 i : SV_DispatchThreadID)
{ bytes[i] = bytes[i + 1]; pairs[i] = pairs[i + 1]; }";
    let glsl = code(source, Stage::Compute, Lang::Glsl);
    has(&glsl, &["rgba8ui", "rg16i"]);
}

/// `textureQueryLevels` without the extension takes a combined sampler, so programs with one need no extension.
#[test]
fn combined_samplers_need_no_extension_for_their_levels() {
    let source = |ty: &str| {
        format!(
            "{ty} t; RWStructuredBuffer<uint> o;
[shader(\"compute\")] [numthreads(1, 1, 1)] void main()
{{ uint w, h, n; t.GetDimensions(0, w, h, n); o[0] = w + n; }}"
        )
    };
    const NAME: &str = "GL_EXT_samplerless_texture_functions";
    let combined = code(&source("Sampler2D"), Stage::Compute, Lang::Glsl);
    has(&combined, &["textureQueryLevels(t_0)"]);
    assert!(!combined.contains(NAME), "{combined}");
    let plain = code(&source("Texture2D"), Stage::Compute, Lang::Glsl);
    has(&plain, &["textureQueryLevels(", NAME]);
}

/// `mod` has the sign of its second argument and `fmod` that of the first, and SPIR-V has an instruction for each.
#[test]
fn the_remainders_of_glsl_and_hlsl_stay_apart() {
    let source = "import glsl; RWStructuredBuffer<float3> o;
[shader(\"compute\")] [numthreads(1, 1, 1)] void main()
{ o[0] = mod(o[1], o[2]) + mod(o[3], o[4].x); o[1] = fmod(o[1], o[2]); }";
    let spirv = code(source, Stage::Compute, Lang::Spirv);
    assert_eq!(spirv.matches("OpFMod %v3float").count(), 2, "{spirv}");
    assert_eq!(spirv.matches("OpFRem %v3float").count(), 1, "{spirv}");
}

/// The parameters of a library function say nothing about the values of the user.
#[test]
fn values_have_the_names_of_the_users_variables() {
    let source = "uniform int* q; RWStructuredBuffer<int64_t> o;
[shader(\"compute\")] [numthreads(1, 1, 1)] void main()
{ int64_t place = int64_t(q); int* back = (int*)(place + 8); o[0] = place; o[1] = back[1]; }";
    let spirv = code(source, Stage::Compute, Lang::Spirv);
    has(&spirv, &["%place = OpBitcast %long"]);
    assert!(!spirv.contains("%this"), "{spirv}");
}

/// The host fills the buffer with these offsets, so a layout that a GLSL file asks for may not get lost.
#[test]
fn a_glsl_file_chooses_the_layout_of_its_constant_buffers() {
    let source = "layout(std430) cbuffer A { float a[4]; float b; }
cbuffer B { float c[4]; float d; } RWStructuredBuffer<float> o;
[shader(\"compute\")] [numthreads(1, 1, 1)] void main() { o[0] = a[1] + b + c[1] + d; }";
    let mut r = request("m.slang");
    r.targets = List::from([Target::Code(CodeTarget::new(Platform::new(Lang::Glsl)))]);
    let texts = [Some(Language::Glsl), None].map(|language| {
        r.modules[0].language = language;
        let answer = session(&[("m.slang", source)]).compile(&r);
        assert_eq!(answer.status, Status::Ok, "{}", pages(&answer));
        match &answer.outputs[0].code[0] {
            Code::Text(text) => String::from(text.as_str()),
            _ => panic!("GLSL is a text"),
        }
    });
    let count = |text: &String| text.matches("layout(std430) uniform").count();
    assert_eq!(texts.each_ref().map(count), [1, 0], "{texts:?}");
}

/// Somebody else calls what a library exports, so it has to be there although nothing here calls it.
#[test]
fn a_library_has_what_it_exports() {
    let source = "RWStructuredBuffer<int> seen; int add(int x, int y) { return x + y; }
int unused(int x) { return x; }
export int twice(int x) { return add(x, x); }
export void note(int x) { seen[0] = x; }
export T any<T>(T x) { return x; }";
    let of = |lang| {
        let mut r = request("m.slang");
        let mut target = CodeTarget::new(Platform::new(lang));
        target.library = true;
        if lang == Lang::Hlsl {
            // Earlier libraries have no word for it.
            target.layout.platform.version = (6, 3);
        }
        r.targets = List::from([Target::Code(target)]);
        session(&[("m.slang", source)]).compile(&r)
    };
    let text = |lang| {
        let answer = of(lang);
        assert_eq!(answer.status, Status::Ok, "{}", pages(&answer));
        let Code::Text(text) = &answer.outputs[0].code[0] else {
            panic!("it is a text")
        };
        assert!(!text.contains("unused") && !text.contains("any"), "{text}");
        (String::from(text.as_str()), pages(&answer))
    };
    let (hlsl, said) = text(Lang::Hlsl);
    has(
        &hlsl,
        &["export\nint twice(int x_", "export\nvoid note(int x_"],
    );
    assert_eq!(said, "");
    // Only an entry point gets a buffer in Metal, so whoever calls the function has to pass it.
    let (msl, said) = text(Lang::Metal);
    has(&msl, &["\nvoid note(int x_2, int device* seen_0)\n"]);
    assert!(said.contains("S0602") && said.contains("'seen'"), "{said}");
}

/// A function calculates the default value of a constant, and without an entry point nobody calls that.
#[test]
fn a_file_with_only_constants_of_the_host_is_no_mistake() {
    let source = "[vk::constant_id(0)] const int COUNT = 3 * 2;
[vk::constant_id(1)] const int MANY = COUNT << 40;";
    for lang in [Lang::Metal, Lang::Glsl, Lang::Hlsl, Lang::Wgsl] {
        let mut r = request("m.slang");
        r.targets = List::from([Target::Code(CodeTarget::new(Platform::new(lang)))]);
        let answer = session(&[("m.slang", source)]).compile(&r);
        assert_eq!(answer.status, Status::Ok, "{}", pages(&answer));
        // What is wrong with the calculation is told all the same.
        assert!(pages(&answer).contains("COUNT << 40"), "{}", pages(&answer));
    }
}

/// The instructions of DXIL promise that no number is infinite, so an infinite one may only be a constant.
#[test]
fn infinite_numbers_are_constants_in_dxil() {
    let source = "RWByteAddressBuffer o;
[shader(\"compute\")] [numthreads(1, 1, 1)] void main()
{ o.Store(0, 1.0 / 0.0); o.Store(8, double(-1.0 / 0.0)); o.Store(16, 0.0 / 0.0); }";
    let dxil = code(source, Stage::Compute, Lang::Dxil);
    has(
        &dxil,
        &[
            "float 0x7FF0000000000000,",
            "double 0xFFF0000000000000",
            "float 0x7FF8000000000000,",
        ],
    );
    assert!(!dxil.contains("fdiv"), "{dxil}");
}

/// The offset of a raw buffer is a multiple of four, and a pointer to a longer number would promise more to the compiler.
#[test]
fn long_numbers_in_raw_buffers_are_read_as_words_in_msl() {
    let source = "RWByteAddressBuffer b;
[shader(\"compute\")] [numthreads(1, 1, 1)] void main(uint3 t : SV_DispatchThreadID)
{
    b.Store(t.x * 4, b.Load<uint64_t>(4) + 1);
    b.Store(64, b.Load<vector<int64_t, 3>>(t.y * 4));
}";
    let msl = code(source, Stage::Compute, Lang::Metal);
    has(
        &msl,
        &[
            "as_type<ulong>(uint2(*(packed_uint2 device*)((uchar device*)b_0 + 4U)))",
            "*(packed_uint2 device*)((uchar device*)b_0 + t_0.x * 4U) = as_type<uint2>(",
            "long3(as_type<long2>(uint4(*(packed_uint4 device*)((uchar device*)b_0 + t_0.y * 4U)))",
            "as_type<long>(uint2(*(packed_uint2 device*)((uchar device*)b_0 + (t_0.y * 4U + 16U))))",
            "*(packed_uint4 device*)((uchar device*)b_0 + 64U) = as_type<uint4>(",
            "*(packed_uint2 device*)((uchar device*)b_0 + 80U) = as_type<uint2>(",
        ],
    );
    assert!(!msl.contains("long device*"), "{msl}");
}

/// Only the tiles of Metal can be read while something is drawn to them.
#[test]
fn a_shader_reads_the_color_that_it_changes_in_msl() {
    let source = "[shader(\"pixel\")] void main(float2 uv : UV, inout float4 a : SV_Target0, inout half4 b : SV_Target2)
{ a.x += uv.x; b = half4(a) + b; }";
    let msl = code(source, Stage::Fragment, Lang::Metal);
    has(
        &msl,
        &[
            "    float4 a_1 [[color(0)]];",
            "    half4 b_1 [[color(2)]];",
            "float4 a_0 [[color(0)]], half4 b_0 [[color(2)]])",
        ],
    );
}

/// The log of Metal compares the format with the types of what is printed.
#[test]
fn metal_prints_into_its_log() {
    let source = "RWStructuredBuffer<int64_t> b;
[shader(\"compute\")] [numthreads(1, 1, 1)] void main(uint3 t : SV_DispatchThreadID)
{
    printf(\"start\\n\");
    printf(\"%d of %lld\", int(t.x), b[0]);
    printf(\"at %v3u: %.1v2f\", t, float2(b[1], b[2]));
}";
    let platform = Platform {
        version: (3, 2),
        ..Platform::new(Lang::Metal)
    };
    let msl = code_for(source, Stage::Compute, platform);
    has(
        &msl,
        &[
            "#include <metal_logging>",
            "os_log_default.log(\"start\\n\");",
            "os_log_default.log(\"%d of %ld\", int(t_0.x), b_0[int(0)]);",
            "os_log_default.log(\"at %v3hlu: %.1v2hlf\", t_0, ",
        ],
    );
}

/// A way through 32 bits could change the bits of what is no number.
#[test]
fn halves_in_raw_buffers_keep_their_bits_in_wgsl() {
    let source = "RWByteAddressBuffer b;
[shader(\"compute\")] [numthreads(1, 1, 1)] void main(uint3 t : SV_DispatchThreadID)
{
    b.Store(0, float(b.Load<half>(6)) + float(b.Load<half>(t.x * 2)));
}";
    let wgsl = code(source, Stage::Compute, Lang::Wgsl);
    has(
        &wgsl,
        &[
            "f32(bitcast<vec2<f16>>(b_0[u32(1)]).y)",
            "f32(bitcast<vec2<f16>>(b_0[_S2 / u32(4)])[_S2 / u32(2) % u32(2)])",
        ],
    );
    assert!(!wgsl.contains("unpack2x16float"), "{wgsl}");
}

/// Only an extension of one vendor tells in GLSL whether a triangle covers the whole pixel.
#[test]
fn glsl_tells_whether_a_pixel_is_covered_completely() {
    let source = "[shader(\"pixel\")] float4 main(uint inner : SV_InnerCoverage) : SV_Target
{ return inner != 0 ? 1.0 : 0.5; }";
    let glsl = code(source, Stage::Fragment, Lang::Glsl);
    has(
        &glsl,
        &[
            "#extension GL_NV_conservative_raster_underestimation : require",
            "uint(gl_FragFullyCoveredNV)",
        ],
    );
}

/// The derivative asks a variable whether the loop goes on, and nobody can count its rounds then.
#[test]
fn a_loop_that_ends_early_stays_a_loop_in_a_derivative() {
    let source = "[Differentiable] float f(float x)
{
    float y = 0;
    [ForceUnroll] for (int i = 0; i < 2; i++) { y += x; BREAK y += x; }
    return y;
}
RWStructuredBuffer<float> to;
[numthreads(1, 1, 1)] void main() { var p = diffPair(to[0]); bwd_diff(f)(p, 1.0); to[1] = p.d; }";
    let loops = |stop: &str| {
        let source = source.replace("BREAK", stop);
        let hlsl = code_for(&source, Stage::Compute, Platform::new(Lang::Hlsl));
        hlsl.matches("for(;;)").count()
    };
    assert_eq!(loops("if (x == 1) break;"), 2);
    // Only the way back is a loop here.
    assert_eq!(loops(""), 1);
}

/// A derivative stops the program for the same reason as the function itself, with the same numbers.
#[test]
fn a_derivative_aborts_with_the_message_of_its_function() {
    let source = "[Differentiable] float f(float x)
{ if (x > 4) abort(\"too large: %f\", x); return x * x; }
RWStructuredBuffer<float> to;
[numthreads(1, 1, 1)] void main()
{ to[0] = fwd_diff(f)(diffPair(to[1], 1.0)).d; }";
    let spirv = code(source, Stage::Compute, Lang::Spirv);
    assert_eq!(spirv.matches("OpAbortKHR %AbortMessage").count(), 1);
}

/// The pointer is indexed, and not the number that it points to.
#[test]
fn a_pointer_in_a_constant_buffer_is_indexed() {
    let source = "ConstantBuffer<int*> numbers;
[numthreads(1, 1, 1)] void main(int3 i : SV_DispatchThreadID) { numbers[i.x] = numbers[123ll]; }";
    let spirv = code(source, Stage::Compute, Lang::Spirv);
    has(
        &spirv,
        &["OpPtrAccessChain %_ptr_PhysicalStorageBuffer_int"],
    );
    assert!(spirv.contains(" %long_123\n"), "{spirv}");
}

/// Loading a descriptor again for each use only makes the module longer.
#[test]
fn a_descriptor_is_loaded_once_in_a_block() {
    let source = "Texture2D pages[8]; SamplerState smooth; RWStructuredBuffer<float4> to;
[numthreads(1, 1, 1)] void main(uint3 i : SV_DispatchThreadID)
{
    uint page = i.y;
    to[0] = pages[page].SampleLevel(smooth, 0.0, 0) + pages[page].SampleLevel(smooth, 0.5, 0);
    if (i.x > 4) to[1] = pages[page].SampleLevel(smooth, 1.0, 0);
}";
    let spirv = code(source, Stage::Compute, Lang::Spirv);
    let loads = |line: &&str| line.contains("OpAccessChain") && line.contains("%pages");
    assert_eq!(spirv.lines().filter(loads).count(), 2, "{spirv}");
    assert_eq!(spirv.matches("OpImageSampleExplicitLod").count(), 3);
}

/// Targets have no `$` in names, and the field `base` of the program is still another one.
#[test]
fn an_inherited_part_is_called_base() {
    let source = "#pragma warning(disable: 30816)
struct Light { float4 color; };
struct Lamp : Light { float base; };
RWStructuredBuffer<Lamp> lamps;
[numthreads(1, 1, 1)] void main() { lamps[0].color = lamps[1].color * lamps[1].base; }";
    let hlsl = code(source, Stage::Compute, Lang::Hlsl);
    has(
        &hlsl,
        &[
            "Light_0 base_0;",
            "float base_1;",
            ".base_0.color_0 * ",
            ".base_1",
        ],
    );
    let spirv = code(source, Stage::Compute, Lang::Spirv);
    has(&spirv, &["OpMemberName %Lamp_std430 0 \"base\""]);
}

/// Addresses read an index as a signed number, so 40000 in 16 bits would lead to the memory before the first element.
#[test]
fn a_short_index_is_widened_before_it_is_part_of_an_address() {
    let source = "RWStructuredBuffer<int> to; Texture2D<float> pages[]; ConstantBuffer<int*> far;
groupshared int near[60000];
[numthreads(1, 1, 1)] void main(uint3 i : SV_DispatchThreadID)
{
    let u = uint16_t(i.x);
    let s = int8_t(i.y);
    near[s] = 1;
    to[u] = near[u] + far[u] + int(pages[NonUniformResourceIndex(u)][uint2(0)]);
}";
    let spirv = code(source, Stage::Compute, Lang::Spirv);
    let mut narrow = Vec::new();
    for line in spirv.lines() {
        let mut words = line.split_whitespace();
        let id = words.next().unwrap_or_default();
        let kind = words.next().zip(words.next()).zip(words.next());
        if let Some((_, "%ushort" | "%char")) = kind {
            narrow.push(id);
        }
    }
    let is_chain = |line: &&str| line.contains("AccessChain");
    let chains: Vec<&str> = spirv.lines().filter(is_chain).collect();
    assert_eq!((narrow.len() >= 2, chains.len()), (true, 6), "{spirv}");
    for line in chains {
        let mut words = line.split_whitespace();
        assert!(!words.any(|word| narrow.contains(&word)), "{line}\n{spirv}");
    }
    has(&spirv, &[" = OpSConvert %int %s", " = OpUConvert %uint %u"]);
}
