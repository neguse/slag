//! Programs that are written in GLSL, or that use its names.

mod common;

use common::*;
use slag::base::List;
use slag::ir::{Lang, Platform, Stage};
use slag::{Answer, Code, CodeTarget, EntryRequest, Status, Target};

/// Compiles the function `main` of a file for each of the languages.
fn compile(file: &str, source: &str, stage: Stage, langs: &[Lang]) -> Answer {
    let mut r = request(file);
    r.entries.push(EntryRequest {
        module: 0,
        name: text("main"),
        stage: Some(stage),
        arguments: List::new(),
    });
    let target = |l: &Lang| Target::Code(CodeTarget::new(Platform::new(*l)));
    r.targets = langs.iter().map(target).collect();
    session(&[(file, source)]).compile(&r)
}

/// The code for a language that is text.
fn code(file: &str, source: &str, stage: Stage, lang: Lang) -> String {
    let answer = compile(file, source, stage, &[lang]);
    assert_eq!(answer.status, Status::Ok, "{}", pages(&answer));
    match &answer.outputs[0].code[0] {
        Code::Text(t) => t.as_str().into(),
        Code::Spirv(_) => panic!("SPIR-V is not text"),
    }
}

/// Upstream's own version multiplies the numbers on targets without an instruction for it.
#[test]
fn a_sum_with_a_carry_is_a_sum() {
    let source = r#"
import glsl;
void main()
{
    uint carry, none;
    uint sum = uaddCarry(0xFFFFFFFF, 2, carry);
    uint other = uaddCarry(1, 3, none);
    printf("%u %u %u %u\n", sum, carry, other, none);
}
"#;
    assert_eq!(run_source(source), "1 1 4 0\n");
}

#[test]
fn textures_are_read_with_the_functions_of_glsl() {
    let source = r#"
import glsl;
layout(binding = 0) sampler2D image;
layout(binding = 1) sampler2DShadow shadow;
[shader("fragment")]
vec4 main(vec2 place : PLACE, vec4 far : FAR) : SV_Target
{
    ivec2 offsets[4] = { ivec2(0, 0), ivec2(1, 0), ivec2(0, 1), ivec2(1, 1) };
    return texture(image, place, 1.5) + textureProj(image, far) + texelFetch(image, ivec2(place), 3)
        + texture(shadow, far.xyz) + textureGatherOffsets(image, place, offsets, 2);
}
"#;
    let glsl = code("a.slang", source, Stage::Fragment, Lang::Glsl);
    for part in [
        "texture(image_0, place_0, 1.5)",
        "texture(image_0, far_0.xy / far_0.w)",
        "texelFetch(image_0, ivec2(place_0), 3)",
        "texture(shadow_0, far_0.xyz)",
        "textureGatherOffsets(image_0, place_0, ivec2[4](ivec2(0), ivec2(1, 0), ivec2(0, 1), ivec2(1)), 2)",
    ] {
        assert!(glsl.contains(part), "{part} is not in\n{glsl}");
    }
    let hlsl = code("a.slang", source, Stage::Fragment, Lang::Hlsl);
    assert!(
        hlsl.contains("SampleCmp(shadow_sampler_0, far_0.xy, far_0.z)"),
        "{hlsl}"
    );
}

/// A texel has four components for these functions, although the type of the image names one number.
#[test]
fn images_are_read_and_written_with_four_components() {
    let source = r#"
import glsl;
layout(binding = 0, rgba8) image2D from;
layout(binding = 1, r32ui) uimage2D counts;
layout(binding = 2) imageCubeArray sides;
[shader("compute")] [numthreads(1, 1, 1)]
void main()
{
    vec4 texel = imageLoad(from, ivec2(0, 1));
    imageStore(from, ivec2(1, 0), texel.wzyx);
    imageAtomicAdd(counts, ivec2(0, 0), 2u);
    imageStore(sides, ivec3(0, 0, 7), imageLoad(sides, ivec3(0, 0, 8)));
}
"#;
    let glsl = code("a.slang", source, Stage::Compute, Lang::Glsl);
    for part in [
        "imageLoad(from_0, ivec2(0, 1))",
        ".wzyx);",
        "imageAtomicAdd(counts_0, ivec2(0), 2U);",
        "imageLoad(sides_0, ivec3(0, 0, 8))",
    ] {
        assert!(glsl.contains(part), "{part} is not in\n{glsl}");
    }
    let answer = compile("a.slang", source, Stage::Compute, &[Lang::Spirv]);
    assert_eq!(answer.status, Status::Ok, "{}", pages(&answer));
}

/// The module costs nothing until it is imported, and its names are not there before.
#[test]
fn names_of_glsl_need_the_import() {
    let source = "void main() { vec4 a = vec4(1.0); }";
    let answer = session(&[("a.slang", source)]).compile(&request_to_run("a.slang"));
    assert_eq!(answer.status, Status::Failed);
    assert!(codes(&answer).contains(&"E30015"), "{}", pages(&answer));
}

/// A file of GLSL has the names of GLSL without asking for them, whether its name or its first line says what it is.
#[test]
fn a_file_of_glsl_needs_no_import() {
    let source = "#version 450
layout(local_size_x = 1) in;
layout(binding = 0, r32f) uniform image2D target;
void main() { imageStore(target, ivec2(0, 0), vec4(1.0)); }
";
    for file in ["fill.comp", "fill.slang"] {
        let code = code(file, source, Stage::Compute, Lang::Glsl);
        assert!(code.contains("imageStore(target_0"), "{code}");
    }
}

/// Only GLSL and SPIR-V have memory in which an array without a length follows other members.
#[test]
fn members_before_an_open_array_need_a_block() {
    let source = "#version 450
layout(binding = 0) buffer Numbers { int count; int list[]; } numbers;
void main() { numbers.list[1] = numbers.count; }
";
    for lang in [Lang::Glsl, Lang::Spirv] {
        let answer = compile("a.comp", source, Stage::Compute, &[lang]);
        assert_eq!(answer.status, Status::Ok, "{}", pages(&answer));
    }
    for lang in [Lang::Hlsl, Lang::Metal, Lang::Wgsl] {
        let answer = compile("a.comp", source, Stage::Compute, &[lang]);
        assert_eq!(answer.status, Status::Failed);
        assert_eq!(codes(&answer), ["E58002"], "{}", pages(&answer));
    }
}
