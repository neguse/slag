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
        Code::Spirv(_) | Code::Dxil(_) => panic!("the code is not text"),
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

/// Without neighbours the largest level is meant, so the threads need no order for it.
#[test]
fn compute_shaders_sample_the_largest_level() {
    let source = r#"#version 450
layout(local_size_x = 3) in;
layout(binding = 0) uniform sampler2D image;
layout(binding = 1) buffer Result { vec4 result; };
void main()
{
    result = texture(image, vec2(0.5)) + texture(image, vec2(0.5), 2.0);
}
"#;
    let glsl = code("a.comp", source, Stage::Compute, Lang::Glsl);
    assert!(
        glsl.contains("textureLod(image_0, vec2(0.5), 0.0)"),
        "{glsl}"
    );
    assert!(!glsl.contains("derivative_group"), "{glsl}");
}

#[test]
fn threads_are_ordered_for_derivatives_as_the_file_says() {
    for (word, x) in [("quads", 2), ("linear", 4)] {
        let source = format!(
            "#version 450
layout(local_size_x = {x}, local_size_y = 2) in;
layout(derivative_group_{word}NV) in;
layout(binding = 0) buffer Result {{ float result; }};
void main()
{{
    result = dFdx(float(gl_LocalInvocationIndex));
}}
"
        );
        let glsl = code("a.comp", &source, Stage::Compute, Lang::Glsl);
        let line = format!("layout(derivative_group_{word}NV) in;");
        assert!(glsl.contains(&line), "{line} is not in\n{glsl}");
    }
}

/// An input stands outside of the functions that use it.
/// The function belongs to the library, but the mistake is where it is called.
#[test]
fn printed_values_have_to_fit_the_format() {
    let source = r#"
#extension GL_EXT_debug_printf : enable
layout(location = 0) in vec4 color;
void main()
{
    debugPrintfEXT("%v4f", color);
    debugPrintfEXT("%f", color);
}
"#;
    let a = compile("a.frag", source, Stage::Fragment, &[Lang::Glsl]);
    assert_eq!(a.status, Status::Ok);
    let said = pages(&a);
    let what = "warning[S0513]: '%f' in the format does not fit a value of type 'float4'";
    assert_eq!(said.matches("S0513").count(), 1, "{said}");
    assert!(
        said.contains(what) && said.contains("a.frag:7:19"),
        "{said}"
    );
}

#[test]
fn inputs_are_computed_for_another_place() {
    let source = r#"#version 450
layout(location = 0) in vec4 color;
layout(location = 1) in Block { flat int number; vec2 place; } more;
layout(location = 0) out vec4 result;
vec2 moved()
{
    return interpolateAtOffset(more.place, vec2(0.25));
}
void main()
{
    result = color + interpolateAtCentroid(color) + interpolateAtSample(color.xyxy, more.number) + moved().xyxy;
}
"#;
    let glsl = code("a.frag", source, Stage::Fragment, Lang::Glsl);
    for part in [
        "interpolateAtCentroid(color",
        "interpolateAtSample(color",
        "interpolateAtOffset(",
    ] {
        assert!(glsl.contains(part), "{part} is not in\n{glsl}");
    }
    let answer = compile(
        "a.frag",
        &source.replace("AtCentroid(color)", "AtCentroid(1.0)"),
        Stage::Fragment,
        &[Lang::Spirv],
    );
    assert!(pages(&answer).contains("E31208"), "{}", pages(&answer));
}

const PASSING: &str = "
#version 450
layout(location = 0) in vec3 position;
layout(location = 2) in vec2 place;
layout(location = 0) out vec3 normal;
layout(location = 3) out vec2 uv;
layout(location = 1) flat out uint number;
void main()
{
    normal = position;
    uv = place;
    number = 7;
    gl_Position = vec4(position, 1);
}
";
const RECEIVING: &str = "
#version 450
in vec3 normal;
layout(location = 3) in vec2 uv;
layout(location = 1) flat in uint number;
in vec4 unknown;
out vec4 unused;
out vec4 color;
void main() { color = vec4(uv, number, unknown.x); }
";

/// A fragment shader that ignores some values must not get those in the place of the others.
#[test]
fn stages_find_the_values_of_each_other_by_their_locations() {
    let vertex = |lang| code("a.vert", PASSING, Stage::Vertex, lang);
    let fragment = |lang| code("a.frag", RECEIVING, Stage::Fragment, lang);
    let (a, b) = (vertex(Lang::Glsl), fragment(Lang::Glsl));
    for line in [
        "layout(location = 3)\nout vec2 ",
        "flat layout(location = 1)\nout uint ",
    ] {
        assert!(a.contains(line), "{a}");
    }
    for line in [
        "layout(location = 3)\nin vec2 ",
        "flat layout(location = 1)\nin uint ",
        "layout(location = 2)\nin vec4 ",
        "layout(location = 1)\nout vec4 ",
    ] {
        assert!(b.contains(line), "{b}");
    }
    let (a, b) = (vertex(Lang::Hlsl), fragment(Lang::Hlsl));
    // The host knows the values of the vertices by their numbers in the reflection.
    for part in [": VERTEX_IN_,", ": VERTEX_IN_1)", ": COLOR3;", ": COLOR1;"] {
        assert!(a.contains(part), "{part} {a}");
    }
    for part in [": COLOR3", ": COLOR1", ": COLOR2"] {
        assert!(b.contains(part), "{part} {b}");
    }
    let (a, b) = (vertex(Lang::Metal), fragment(Lang::Metal));
    for part in ["[[user(COLOR_3)]]", "[[user(COLOR_1)]]"] {
        assert!(a.contains(part) && b.contains(part), "{a}{b}");
    }
}

/// The variables of a stage belong to the program, and the built-in ones are not listed.
#[test]
fn the_reflection_lists_variables_between_stages() {
    // Upstream finds the outputs that are used only in SPIR-V and GLSL.
    for (lang, output) in [(Lang::Spirv, 1), (Lang::Wgsl, 0)] {
        check_variables_between_stages(lang, output);
    }
}

fn check_variables_between_stages(lang: Lang, output: u32) {
    let mut r = request("a.frag");
    r.entries.push(EntryRequest {
        module: 0,
        name: text("main"),
        stage: Some(Stage::Fragment),
        arguments: List::new(),
    });
    let target = CodeTarget::new(Platform::new(lang));
    r.targets = [Target::Code(target)].into_iter().collect();
    let source = RECEIVING.replace("unknown.x", "gl_FragCoord.x");
    let answer = session(&[("a.frag", &source)]).compile(&r);
    assert_eq!(answer.status, Status::Ok, "{}", pages(&answer));
    let json = answer.outputs[0]
        .reflection
        .as_ref()
        .unwrap()
        .json()
        .unwrap();
    let json: String = json.split_whitespace().collect();
    let bindings = json.split("\"bindings\":").nth(1).unwrap();
    let place = |name: &str, kind: &str, index: u32, used: u32| {
        format!(
            "{{\"name\":\"{name}\",\"binding\":{{\"kind\":\"{kind}\",\"index\":{index},\"used\":{used}}}}}"
        )
    };
    for row in [
        place("normal", "varyingInput", 0, 0),
        place("uv", "varyingInput", 3, 1),
        place("number", "varyingInput", 1, 1),
        place("unknown", "varyingInput", 2, 0),
        place("unused", "varyingOutput", 0, 0),
        place("color", "varyingOutput", 1, output),
    ] {
        assert!(bindings.contains(&row), "{row}\n{bindings}");
    }
    assert!(
        json.contains("\"scope\":{\"kind\":\"none\",\"parameters\":[]}"),
        "{json}"
    );
    assert!(!json.contains("gl_FragCoord"), "{json}");
}

/// A file that a module takes in is read like the first one of the module, and no line in it can change that.
#[test]
fn the_parts_of_a_module_are_in_one_language() {
    let first = "#version 450\nmodule a;\n__include b;\nvoid main() { twice(1.0); }\n";
    // `mat2 * vec2` multiplies components of the same place in Slang.
    let part =
        "implementing a;\nfloat twice(float x) { return (mat2(x, x, x, x) * vec2(1.0)).x; }\n";
    let answer = session(&[("a.slang", first), ("b.slang", part)]).compile(&request("a.slang"));
    assert_eq!(answer.status, Status::Ok, "{}", pages(&answer));

    let part = format!("#version 450\n{part}");
    for (first, code) in [
        ("module a;\n__include b;\n", "error[E00123]"),
        (
            "#lang slang 2025\nmodule a;\n__include b;\n",
            "error[E00121]",
        ),
    ] {
        let answer =
            session(&[("a.slang", first), ("b.slang", &part)]).compile(&request("a.slang"));
        let found = pages(&answer);
        assert!(found.starts_with(code), "{found}");
        assert!(found.contains("b.slang:1:2"), "{found}");
    }
}

/// Another place for the word is no other meaning.
#[test]
fn outputs_are_said_to_be_invariant_later() {
    let position = |said: &str, light: &str| {
        let source = format!(
            "#version 450
layout(location = 0) in vec4 at;
layout(location = 0) {light} vec3 light;
{said}
void main() {{ gl_Position = at * 2.0; light = at.xyz; }}"
        );
        code("a.vert", &source, Stage::Vertex, Lang::Glsl)
    };
    let both = position("invariant gl_Position;", "invariant out");
    assert!(both.contains("invariant gl_Position;"), "{both}");
    assert!(
        both.contains("invariant layout(location = 0)\nout"),
        "{both}"
    );
    assert_eq!(position("invariant gl_Position, light;", "out"), both);
    let block = "out gl_PerVertex { invariant vec4 gl_Position; float gl_PointSize; };";
    assert_eq!(position(block, "invariant out"), both);
    let none = position("out gl_PerVertex { vec4 gl_Position; };", "out");
    assert!(!none.contains("invariant"), "{none}");
}
