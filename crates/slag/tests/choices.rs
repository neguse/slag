//! What a host can choose about the code for a target.

mod common;

use common::*;
use slag::emit::text::Files;
use slag::ir::{Denormal, Lang, Platform, Rules};
use slag::{Code, CodeTarget, Language, Lines, Request, Status, Target};

/// Compiles a source for one language, with what `choose` changes about the target.
fn code(source: &str, lang: Lang, choose: impl Fn(&mut CodeTarget)) -> String {
    code_with(source, lang, |_| {}, choose)
}
fn code_with(
    source: &str,
    lang: Lang,
    ask: impl Fn(&mut Request),
    choose: impl Fn(&mut CodeTarget),
) -> String {
    let mut t = CodeTarget::new(Platform::new(lang));
    choose(&mut t);
    let mut r = request("a.slang");
    r.targets = [Target::Code(t)].into_iter().collect();
    ask(&mut r);
    let answer = session(&[("a.slang", source)]).compile(&r);
    assert_eq!(answer.status, Status::Ok, "{}", pages(&answer));
    match &answer.outputs[0].code[0] {
        Code::Text(t) => t.as_str().into(),
        Code::Spirv(words) => {
            let options = slag::emit::spirv::TextOptions::default();
            let text = slag::emit::spirv::disassemble(words, options);
            text.unwrap().as_str().into()
        }
        Code::Dxil(bytes) => {
            let bitcode = slag::emit::dxil::container::bitcode(bytes).unwrap();
            let module = slag::emit::dxil::read(bitcode).unwrap();
            slag::emit::dxil::print(&module).as_str().into()
        }
    }
}
fn has(text: &str, part: &str) {
    assert!(text.contains(part), "no '{part}' in\n{text}");
}
fn lacks(text: &str, part: &str) {
    assert!(!text.contains(part), "'{part}' in\n{text}");
}

const BUFFERS: &str = "struct M { float3 c; float r; };
cbuffer A : register(b3) { float x; M m; float2 ar[2]; }
ConstantBuffer<M> B; ConstantBuffer<M> C; ConstantBuffer<M> Whole;
RWStructuredBuffer<float> texture : register(u1);
RWStructuredBuffer<M> o;
[shader(\"compute\")] [numthreads(1, 1, 1)] void main()
{
    texture[0] = x + m.r + ar[1].y + B.r + C.r;
    M all[2] = { Whole, Whole };
    o[0].r = all[uint(x)].r;
}
";

#[test]
fn parameters_can_keep_their_names() {
    let keep = |t: &mut CodeTarget| t.keeps_names = true;
    let hlsl = code(BUFFERS, Lang::Hlsl, keep);
    has(&hlsl, "cbuffer A : register(b3)");
    has(&hlsl, "A.x + A.m.r");
    has(&hlsl, "RWStructuredBuffer<float> texture_0 : register(u1);");
    // A name that the language has for something else gets a number.
    let source = BUFFERS.replace("texture", "buffer");
    has(&code(&source, Lang::Hlsl, keep), "<float> buffer : ");
    has(&code(&source, Lang::Glsl, keep), "} buffer_0;");
    has(&code(&source, Lang::Metal, keep), "device* buffer [[");
    has(&code(BUFFERS, Lang::Hlsl, |_| {}), "cbuffer A_0 ");
}

#[test]
fn a_kept_name_gives_way_to_what_the_code_needs_of_the_language() {
    let source = "cbuffer A { float fmod; float mix; } RWBuffer<float> o;
[shader(\"compute\")] [numthreads(1, 1, 1)] void main() { o[0] = fmod % mix; }";
    let both = |t: &mut CodeTarget| (t.spreads_buffers, t.keeps_names) = (true, true);
    has(
        &code(source, Lang::Hlsl, both),
        "o[0U] = fmod(fmod_0, mix);",
    );
}

#[test]
fn constant_buffers_of_hlsl_can_have_their_members_without_a_struct() {
    let spread = |t: &mut CodeTarget| t.spreads_buffers = true;
    let hlsl = code(BUFFERS, Lang::Hlsl, spread);
    has(&hlsl, "register(b3)\n{\n    float x_0;\n");
    // Two buffers with the same struct cannot have the same names for its fields.
    has(&hlsl, "x_0 + m_0.r_0 + ar_0[1L].y + r_0 + r_1;");
    // The value of a whole buffer is made of its members.
    has(&hlsl, "{ { c_2, r_2 }, { c_2, r_2 } }");
    let both = |t: &mut CodeTarget| (t.spreads_buffers, t.keeps_names) = (true, true);
    let hlsl = code(BUFFERS, Lang::Hlsl, both);
    has(&hlsl, "register(b3)\n{\n    float x;\n");
    has(&hlsl, "x + m.r + ar[1L].y + r + r_0;");
}

#[test]
fn hlsl_can_leave_registers_to_its_compiler() {
    let open = |t: &mut CodeTarget| t.layout.only_named = true;
    let hlsl = code(BUFFERS, Lang::Hlsl, open);
    has(&hlsl, "cbuffer A_0 : register(b3)\n");
    has(&hlsl, "cbuffer B_0\n");
    has(&hlsl, " : register(u1);\n");
    has(&hlsl, "RWStructuredBuffer<M_1> o_0;\n");
    // Nobody can name the registers of the buffers for loose values.
    let loose = "uniform float all; RWStructuredBuffer<float> o : register(u2);
[shader(\"compute\")] [numthreads(1, 1, 1)] void main(uniform float own) { o[0] = all + own; }
";
    let hlsl = code(loose, Lang::Hlsl, open);
    has(&hlsl, "cbuffer globalParams_0\n");
    has(&hlsl, "cbuffer entryPointParams_0\n");
    has(&hlsl, " : register(u2);\n");
}

/// Blocks in a GLSL file lie as the language says, whatever the host chooses for other buffers.
#[test]
fn a_constant_buffer_in_a_glsl_file_keeps_its_layout() {
    let source = "cbuffer Data { float3 a; float b[2]; float c; }
[shader(\"vertex\")] float4 main() : SV_Position { return a.x + b[1] + c; }
";
    let offsets = |language| {
        let ask = |r: &mut Request| r.modules[0].language = Some(language);
        let choose = |t: &mut CodeTarget| {
            t.layout.platform.constant_rules = Some(slag::ir::Rules::Scalar);
        };
        let code = code_with(source, Lang::Spirv, ask, choose);
        let offsets = code.lines().filter_map(|l| l.split_once(" Offset "));
        offsets.map(|(_, n)| n.into()).collect::<Vec<String>>()
    };
    assert_eq!(offsets(Language::Hlsl), ["0", "12", "20"]);
    assert_eq!(offsets(Language::Glsl), ["0", "16", "48"]);
}

#[test]
fn lines_can_name_files_by_text_or_number() {
    let line = |lang, files| {
        code(BUFFERS, lang, |t| {
            (t.lines, t.files) = (Lines::Lines, files);
        })
    };
    has(&line(Lang::Hlsl, Files::Usual), "#line 8 \"a.slang\"\n");
    has(&line(Lang::Hlsl, Files::Numbers), "#line 8 0\n");
    has(&line(Lang::Glsl, Files::Usual), "#line 8 0\n");
    let glsl = line(Lang::Glsl, Files::Names);
    has(&glsl, "#line 8 \"a.slang\"\n");
    has(&glsl, "GL_GOOGLE_cpp_style_line_directive : require\n");
}

/// The compiler of the text counts on from this number, and there is none after it.
#[test]
fn a_line_can_have_the_largest_number() {
    let source = "RWStructuredBuffer<int> o;
[shader(\"compute\")] [numthreads(1, 1, 1)]
#line 4294967295
void main() { o[0] = 1;
o[1] = 2; }
";
    let text = code(source, Lang::Hlsl, |t| t.lines = Lines::Lines);
    has(&text, "#line 4294967295 \"a.slang\"\n");
    has(&text, "o_0[1L] = 2L;");
}

const IMAGES: &str = "struct Any<T : ITexelElement> { RWTexture2D<T> texels; };
[format(\"r16f\")] RWTexture2D<float> named; [format(\"unknown\")] RWTexture2D<int> open;
RWTexture2D<uint2> pairs; RWTexture2D<half4> halves; RWTexture2D<uint3> threes; RWTexture2D<float4> reals;
RWTexture2D<unorm float2> parts; ParameterBlock<Any<int4>> any; RWTexture2D<uint> counted;
[shader(\"compute\")] [numthreads(1, 1, 1)] void main()
{
    named[uint2(0)] = 1; open[uint2(0)] = 1; pairs[uint2(0)] = 1; halves[uint2(0)] = 1; threes[uint2(0)] = 1;
    reals[uint2(0)] = 1; parts[uint2(0)] = 1; any.texels[uint2(0)] = 1;
    InterlockedAdd(counted[uint2(0)], 1);
}
";

/// The formats of the images in the order of their declarations. SPIR-V declares images of the same type once.
fn formats(lang: Lang, leave_open: bool) -> String {
    let code = code_with(IMAGES, lang, |r| r.leave_formats_open = leave_open, |_| {});
    let mut out = Vec::new();
    let mut last = "";
    for line in code.lines() {
        if let Some((_, image)) = line.split_once("OpTypeImage ") {
            out.extend(image.split_whitespace().last());
        } else if line.contains("uniform ") && line.contains("image2D ") {
            let name = last.strip_prefix("layout(").and_then(|l| l.split_once(')'));
            out.push(name.map_or("-", |(name, _)| name));
        }
        // The line with the place of an image stands between the two.
        if !line.starts_with("layout(") || !line.contains("binding") {
            last = line;
        }
    }
    out.join(" ")
}

/// A shader that names no format needs a feature that some devices lack, so it names the only one that fits.
#[test]
fn images_have_the_format_that_fits() {
    let spirv = "R16f Unknown Rg32ui Rgba16f Unknown Unknown Rg8 R32ui";
    assert_eq!(formats(Lang::Spirv, false), spirv);
    let glsl = "r16f - rg32ui rgba16f rgba32ui rgba32f rg8 rgba32i r32ui";
    assert_eq!(formats(Lang::Glsl, false), glsl);
}

/// Atomic instructions need a format whatever the host asks for.
#[test]
fn images_can_have_no_format() {
    let spirv = "R16f Unknown Unknown Unknown Rg8 R32ui";
    assert_eq!(formats(Lang::Spirv, true), spirv);
    assert_eq!(formats(Lang::Glsl, true), "r16f - - - - - - - r32ui");
    let glsl = code_with(IMAGES, Lang::Glsl, |r| r.leave_formats_open = true, |_| {});
    has(&glsl, "GL_EXT_shader_image_load_formatted");
}

const SPARE: &str = "struct C { float4 a; }; ConstantBuffer<C> spare; Texture2D<float4> image;
uniform float loose; groupshared float shared[4];
RWStructuredBuffer<float> o;
[shader(\"compute\")] [numthreads(1, 1, 1)] void main(uniform float4 own) { o[0] = 1; }
";

/// Vulkan allows a shader one block of push constants, so an unused one stays only where it is alone.
#[test]
fn unused_push_constants_stay_only_without_others() {
    let source = "struct A { float4 a; }; struct B { float4 b; };
[[vk::push_constant]] uniform A first; [[vk::push_constant]] uniform B second;
RWStructuredBuffer<float> o;
[shader(\"compute\")] [numthreads(1, 1, 1)] void main() { o[0] = READ; }
";
    let blocks = |read: &str, lang| {
        let code = code(&source.replace("READ", read), lang, |t| {
            t.keeps_params = true
        });
        let word = match lang {
            Lang::Glsl => "layout(push_constant)",
            _ => "Variable %_ptr_PushConstant",
        };
        (code.matches(word).count(), code)
    };
    for lang in [Lang::Glsl, Lang::Spirv] {
        let (count, code) = blocks("second.b.x", lang);
        assert_eq!(count, 1, "{code}");
        has(&code, "second");
        lacks(&code, "first");
        let (count, code) = blocks("1", lang);
        assert_eq!(count, 1, "{code}");
        has(&code, "first");
    }
}

#[test]
fn parameters_that_nothing_uses_can_stay() {
    let keep = |t: &mut CodeTarget| t.keeps_params = true;
    let hlsl = code(SPARE, Lang::Hlsl, keep);
    has(&hlsl, "cbuffer spare_0 : register(b1)");
    has(&hlsl, "Texture2D<float4> image_0 : register(t0);");
    has(&hlsl, "float loose_0;");
    has(&hlsl, "float4 own_0;");
    lacks(&hlsl, "shared");
    lacks(&code(SPARE, Lang::Hlsl, |_| {}), "spare");
    has(
        &code(SPARE, Lang::Spirv, keep),
        "OpDecorate %image Binding 2",
    );
    has(&code(SPARE, Lang::Glsl, keep), "uniform texture2D image_0;");
    has(
        &code(SPARE, Lang::Wgsl, keep),
        "var image_0 : texture_2d<f32>;",
    );
    // Metal has no parameters outside of its functions.
    has(&code(SPARE, Lang::Metal, keep), "image_0 [[texture(0)]]");
}

/// No code can declare these without a use: on Metal an attachment arrives only where the shader reads it, and an untyped resource gets its type from its uses.
#[test]
fn parameters_that_only_a_use_can_declare_do_not_stay() {
    let keep = |t: &mut CodeTarget| t.keeps_params = true;
    let source = "[[vk::input_attachment_index(0)]] SubpassInput<float4> read;
[[vk::input_attachment_index(1)]] SubpassInput<float4> spare;
Texture2D<float4> image;
[shader(\"fragment\")] float4 main() : SV_Target { return read.SubpassLoad(); }
";
    let metal = code(source, Lang::Metal, keep);
    has(&metal, "float4 read_0 [[color(0)]]");
    has(&metal, "image_0 [[texture(");
    lacks(&metal, "spare");
    has(
        &code(source, Lang::Spirv, keep),
        "OpDecorate %spare InputAttachmentIndex 1",
    );
    let source = "[[vk::binding(0, 1)]] __DynamicResource<__DynamicResourceKind.Sampler> spare[];
Texture2D<float4> image;
RWStructuredBuffer<float> o;
[shader(\"compute\")] [numthreads(1, 1, 1)] void main() { o[0] = 1; }
";
    for lang in [Lang::Spirv, Lang::Glsl, Lang::Hlsl, Lang::Metal, Lang::Wgsl] {
        let code = code(source, lang, keep);
        has(&code, "image");
        lacks(&code, "spare");
    }
}

/// Direct3D has no pointers, but its rules can hold for Vulkan, which has them.
#[test]
fn a_pointer_has_its_room_with_the_layout_of_direct3d() {
    let source = "struct Row { float a; float b; };
struct Params { float d; Row* rows; float3 c; Row* list[2]; float e; };
ConstantBuffer<Params> p;
RWStructuredBuffer<float> o;
[shader(\"compute\")] [numthreads(1, 1, 1)] void main() { o[0] = p.rows.b + p.c.x + p.list[1].b + p.d + p.e; }
";
    let spirv = code(source, Lang::Spirv, |t| {
        t.layout.platform.constant_rules = Some(Rules::D3dConstant);
    });
    for (k, at) in [0, 8, 16, 32, 56].into_iter().enumerate() {
        has(
            &spirv,
            &format!("OpMemberDecorate %Params {k} Offset {at}\n"),
        );
    }
}

/// An ordinary and a comparison sampler stand for that of a combined texture, but only one of them can have its place.
#[test]
fn a_combined_texture_that_stays_has_one_sampler() {
    let source = "Sampler2D<float4> spare; Sampler2D<float4> plain; Sampler2DShadow dark;
RWStructuredBuffer<float4> o;
[shader(\"compute\")] [numthreads(1, 1, 1)] void main()
{
    o[0] = plain.SampleLevel(float2(0), 0) + dark.SampleCmpLevelZero(float2(0), 0.5);
}
";
    let keep = |t: &mut CodeTarget| t.keeps_params = true;
    let hlsl = code(source, Lang::Hlsl, keep);
    let metal = code(source, Lang::Metal, keep);
    for n in 0..3 {
        let count = hlsl.matches(&format!("register(s{n})")).count();
        assert_eq!(count, 1, "{hlsl}");
        let count = metal.matches(&format!("[[sampler({n})]]")).count();
        assert_eq!(count, 1, "{metal}");
    }
    has(&hlsl, "SamplerComparisonState dark");
}

/// What only an unused parameter needs belongs to the module as well, or tools refuse it.
#[test]
fn unused_parameters_bring_what_they_need_in_spirv() {
    let keep = |t: &mut CodeTarget| t.keeps_params = true;
    let with = |spare: &str| {
        let main = "RWStructuredBuffer<float> o;
[shader(\"compute\")] [numthreads(1, 1, 1)] void main() { o[0] = 1; }
";
        code(&format!("{spare}\n{main}"), Lang::Spirv, keep)
    };
    let scene = with("RaytracingAccelerationStructure scene;");
    has(&scene, "OpCapability RayQueryKHR");
    has(&scene, "OpExtension \"SPV_KHR_ray_query\"");
    // An array without a size raises the version, and from 1.4 on an entry point names all variables.
    let list = with("Texture2D list[];");
    has(&list, "; Version: 1.5");
    let entry = list.lines().find(|l| l.contains("OpEntryPoint")).unwrap();
    assert!(entry.contains("%o") && entry.contains("%list"), "{entry}");
}

#[test]
fn y_of_the_position_can_change_its_sign() {
    let turn = |t: &mut CodeTarget| t.turns_y = true;
    let source = "[shader(\"vertex\")] float4 main(float4 p : P) : SV_Position { return p; }";
    let glsl = code(source, Lang::Glsl, turn);
    has(&glsl, ".y = -p_0.y;\n");
    has(&code(source, Lang::Spirv, turn), "OpFNegate");
    // The other languages have the axis of Direct3D.
    for lang in [Lang::Hlsl, Lang::Metal, Lang::Wgsl] {
        assert_eq!(code(source, lang, turn), code(source, lang, |_| {}));
    }
    // The components of a vertex of a mesh are written one by one, and are read back.
    let source = "struct V { float4 p : SV_Position; };
[shader(\"mesh\")] [outputtopology(\"triangle\")] [numthreads(1, 1, 1)]
void main(uint i : SV_GroupIndex, out vertices V v[3], out indices uint3 t[1])
{
    SetMeshOutputCounts(3, 1);
    v[0].p = float4(1, 2, 3, 4);
    v[1].p.y = 5;
    v[2].p.xy = float2(6, 7);
    v[0].p[i] = 8;
    t[0] = uint3(0, 1, 2);
}
";
    let glsl = code(source, Lang::Glsl, turn);
    has(&glsl, "gl_Position = vec4(1.0, -2.0, 3.0, 4.0);");
    has(&glsl, "gl_Position.y = -5.0;");
    has(&glsl, "gl_Position.xy = vec2(6.0, -7.0);");
    has(&glsl, "= gl_LocalInvocationIndex == 1U ? -8.0 : 8.0;");
}

#[test]
fn w_of_the_position_can_be_that_of_direct3d() {
    let source =
        "[shader(\"fragment\")] float4 main(float4 p : SV_Position) : SV_Target { return p.w; }";
    let glsl = code(source, Lang::Glsl, |t| t.inverts_w = true);
    has(&glsl, "1.0 / gl_FragCoord.w");
    lacks(&code(source, Lang::Glsl, |_| {}), "1.0 /");
}

#[test]
fn denormal_numbers_have_the_mode_that_the_host_wants() {
    let source = "RWStructuredBuffer<float> o;
[shader(\"compute\")] [numthreads(1, 1, 1)] void main() { o[1] = o[0] / 10; }
";
    let ask = |d: Denormal| {
        move |r: &mut Request| {
            r.denormals.f32 = d;
        }
    };
    let spirv = code_with(source, Lang::Spirv, ask(Denormal::Preserve), |_| {});
    has(&spirv, "OpExecutionMode %main DenormPreserve 32");
    let dxil = code_with(source, Lang::Dxil, ask(Denormal::Flush), |_| {});
    has(&dxil, "attributes #0 = { \"fp32-denorm-mode\"=\"ftz\" }");
    lacks(&code(source, Lang::Spirv, |_| {}), "Denorm");
    let program = "groupshared float s;
[shader(\"compute\")] [numthreads(1, 1, 1)] void main()
{
    s = asfloat(0x00800000);
    float small = -s / 10;
    printf(\"%x %x %d\\n\", asuint(small), asuint(small * 4), int(small < 0));
}
";
    let printed = |d: Denormal| {
        let mut r = request_to_run("a.slang");
        ask(d)(&mut r);
        run(&session(&[("a.slang", program)]).compile(&r))
    };
    assert_eq!(printed(Denormal::Any), "800ccccd 80333334 1\n");
    assert_eq!(printed(Denormal::Flush), "80000000 80000000 0\n");
}

#[test]
fn spirv_can_name_the_types_of_parameters() {
    let source = "struct S { float4 a; };
Texture2D<float4> image : COLORS; StructuredBuffer<S> list : LIST07; ConstantBuffer<S> one; Texture2D several[4];
AppendStructuredBuffer<float> out_list; uniform float loose;
[shader(\"compute\")] [numthreads(1, 1, 1)] void main(uniform Texture2D own : OWN0)
{
    float4 c = own.Load(int3(0)) + image.Load(int3(0)) + list[0].a + one.a + several[1].Load(int3(0));
    out_list.Append(c.x + loose);
}
";
    let spirv = code(source, Lang::Spirv, |t| t.tells_types = true);
    for told in [
        "%image UserTypeGOOGLE \"texture2d\"",
        "%image UserSemantic \"COLORS\"",
        "%list UserSemantic \"LIST07\"",
        "%entryPointParams_own UserSemantic \"OWN0\"",
        "%list UserTypeGOOGLE \"structuredbuffer:<S>\"",
        "%one UserTypeGOOGLE \"cbuffer:<S>\"",
        "%several UserTypeGOOGLE \"array:<Texture2D,4>\"",
        "%out_list_elements UserTypeGOOGLE \"appendstructuredbuffer:<float>\"",
        "%out_list_counter UserTypeGOOGLE \"appendstructuredbuffer:<float>\"",
        "%globalParams UserTypeGOOGLE \"cbuffer:<GlobalParams>\"",
    ] {
        has(&spirv, &format!("OpDecorateString {told}"));
    }
    has(
        &spirv,
        "OpDecorateId %out_list_elements CounterBuffer %out_list_counter",
    );
    has(&spirv, "OpExtension \"SPV_GOOGLE_hlsl_functionality1\"");
    lacks(&code(source, Lang::Spirv, |_| {}), "UserType");
}

#[test]
fn spirv_can_have_the_source_beside_its_lines() {
    let with_source = |t: &mut CodeTarget| (t.lines, t.has_sources) = (Lines::Lines, true);
    let short = code(SPARE, Lang::Spirv, with_source);
    has(&short, "OpSource Slang 1 %");
    has(&short, "ConstantBuffer<C> spare;");
    lacks(&short, "DebugSource");
    // No instruction has room for more than a part of such a text. A letter is never cut.
    let long = format!("{SPARE}//{}é", "x".repeat(65535 - SPARE.len() - 3));
    has(
        &code(&long, Lang::Spirv, with_source),
        "OpSourceContinued \"é\"",
    );
}

#[test]
fn what_spirv_tells_about_its_source_can_be_a_second_module() {
    let mut t = CodeTarget::new(Platform::new(Lang::Spirv));
    (t.lines, t.separates_debug) = (Lines::Full, true);
    let mut r = request("a.slang");
    r.targets = [Target::Code(t)].into_iter().collect();
    let answer = session(&[("a.slang", SPARE)]).compile(&r);
    assert_eq!(answer.status, Status::Ok, "{}", pages(&answer));
    let o = &answer.outputs[0];
    let [program, full] = [&o.code[0], &o.descriptions[0]].map(|c| match c {
        Code::Spirv(words) => {
            let options = slag::emit::spirv::TextOptions::default();
            slag::emit::spirv::disassemble(words, options).unwrap()
        }
        _ => panic!("this is no SPIR-V"),
    });
    lacks(&program, "OpName");
    lacks(&program, "a.slang");
    lacks(&program, "DebugFunction");
    has(&full, "DebugFunction");
    let identity = |text: &str| {
        let used = text.lines().find(|l| l.contains("DebugBuildIdentifier"));
        let id = used.unwrap().split_whitespace().nth(6).unwrap();
        let line = text
            .lines()
            .find(|l| l.contains("OpString") && l.trim().starts_with(&format!("{id} =")));
        line.unwrap().split('"').nth(1).unwrap().to_string()
    };
    assert_eq!(identity(&program), identity(&full));
    assert_ne!(identity(&full), "0".repeat(40));
}

#[test]
fn names_of_the_source_can_be_hidden() {
    let hide = |t: &mut CodeTarget| (t.hides_names, t.lines) = (true, Lines::Full);
    let source = "struct Secret { float amount; }; ConstantBuffer<Secret> hidden;
float helper(float x) { float local = x * 2; return local + 1; }
[shader(\"vertex\")] float4 main(float4 place : PLACE) : SV_Position { return place * helper(hidden.amount); }
";
    for lang in [
        Lang::Hlsl,
        Lang::Glsl,
        Lang::Metal,
        Lang::Wgsl,
        Lang::Spirv,
        Lang::Dxil,
    ] {
        let text = code(source, lang, hide);
        for word in ["Secret", "amount", "hidden", "helper", "local", "a.slang"] {
            lacks(&text, word);
        }
        assert_eq!(text, code(source, lang, hide));
    }
    let hlsl = code(source, Lang::Hlsl, hide);
    has(&hlsl, ": PLACE");
    has(&hlsl, " main(");
}
