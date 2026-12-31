//! What only later versions of a language have is refused for the versions before.

use crate::common::*;
use slag_base::Diags;
use slag_ir::*;

/// The program with a buffer in the place of the variable `@x`.
///
/// What only a variable gets has no use at the end of the program, and then nobody needs what computes it.
fn with_a_result(text: &str) -> String {
    let mut out = String::new();
    let mut of = "";
    for line in text.lines() {
        let ty = line
            .strip_prefix("static @x: ")
            .and_then(|l| l.strip_suffix(" in private"));
        if let Some(ty) = ty {
            of = ty;
            out += &format!("param @x: structured<{of}, rw, std430> in handle\n");
        } else if let Some(value) = line.strip_prefix("store @x, ") {
            out += &format!(
                "%90 = load @x : structured<{of}, rw, std430>
%91 = buf_ptr %90, uint(0) : ptr<storage, {of}>
store %91, {value}
"
            );
        } else {
            out += &format!("{line}\n");
        }
    }
    out
}

/// What all passes say about the program when the devices of a target take only this version.
fn said(lang: Lang, version: (u8, u8), text: &str) -> Vec<String> {
    let (m, mut names) = read(text);
    let platform = Platform {
        version,
        ..Platform::new(lang)
    };
    let mut diags = Diags::new();
    let made = prepared(m, &platform, &mut names, &mut diags);
    assert_eq!(made.is_none(), diags.errors() > 0);
    let shown = diags.iter().map(|d| format!("{} {}", d.code, d.message));
    shown.collect()
}

/// A fragment shader with these declarations before it and this code in it.
fn fragment(globals: &str, params: &str, body: &str) -> String {
    format!(
        "{globals}
fn main({params}) -> float4 sys(SV_Target 0) {{
{body}
return zero<float4>
}}
entry fragment \"main\" main
"
    )
}

fn compute(globals: &str, body: &str, setup: &str) -> String {
    format!(
        "{globals}
fn main() -> void {{
{body}
return
}}
entry compute \"main\" main threads 4 4 1 {setup}
"
    )
}

fn stage(entry: &str) -> String {
    format!("fn main() -> void {{\nreturn\n}}\nentry {entry}\n")
}

/// The first version that has something, the languages, what a message calls it, and a program that has it.
type Row = ((u8, u8), &'static str, &'static str, String);

fn rows() -> Vec<Row> {
    const D3D: &str = "hlsl dxil";
    let texture = "param @t: tex<2d, float4> in handle\nparam @s: sampler in handle";
    let compared = "param @t: tex<2d, float> in handle\nparam @s: sampler_cmp in handle\nstatic @x: float in private";
    let sampled = |op: &str| {
        format!(
            "%0 = load @t : tex<2d, float>
%1 = load @s : sampler_cmp
%2 = {op} : float
store @x, %2"
        )
    };
    let query = |flags: u32| {
        compute(
            "param @t: accel in handle\nstatic @x: bool in private",
            &format!(
                "%0 = load @t : accel
%1 = var : ptr<local, rayquery<{flags}>>
ray_query.trace %1, %0, uint(0), uint(255), zero<float3>, float(0.0), zero<float3>, float(1.0)
%2 = ray_query.proceed %1 : bool
store @x, %2"
            ),
            "",
        )
    };
    vec![
        (
            (3, 0),
            "metal",
            "a mesh shader",
            stage(
                "mesh \"main\" main threads 1 1 1 setup(gives triangle, vertices 3, primitives 1)",
            ),
        ),
        (
            (3, 0),
            "metal",
            "an amplification shader",
            stage("amplification \"main\" main threads 1 1 1"),
        ),
        (
            (6, 5),
            D3D,
            "a mesh shader",
            stage(
                "mesh \"main\" main threads 1 1 1 setup(gives triangle, vertices 3, primitives 1)",
            ),
        ),
        (
            (6, 5),
            D3D,
            "an amplification shader",
            stage("amplification \"main\" main threads 1 1 1"),
        ),
        (
            (6, 3),
            D3D,
            "a raygeneration shader",
            stage("raygeneration \"main\" main"),
        ),
        (
            (4, 60),
            "glsl",
            "a raygeneration shader",
            stage("raygeneration \"main\" main"),
        ),
        (
            (6, 1),
            D3D,
            "'SV_ViewID'",
            fragment("", "%0/v: uint sys(SV_ViewID 0)", ""),
        ),
        (
            (6, 1),
            D3D,
            "'SV_Barycentrics'",
            fragment("", "%0/v: float3 sys(SV_Barycentrics 0)", ""),
        ),
        (
            (6, 4),
            D3D,
            "'SV_ShadingRate'",
            fragment("", "%0/v: uint sys(SV_ShadingRate 0)", ""),
        ),
        (
            (2, 3),
            "metal",
            "the question whether a pixel is a helper",
            fragment(
                "static @x: bool in private",
                "",
                "%0 = is_helper : bool\nstore @x, %0",
            ),
        ),
        (
            (3, 2),
            "metal",
            "'printf'",
            fragment("", "", "printf \"a\""),
        ),
        (
            (6, 6),
            D3D,
            "a derivative in a compute shader",
            compute(
                "static @x: float in private",
                "%0 = ddx float(1.0) : float\nstore @x, %0",
                "",
            ),
        ),
        (
            (6, 6),
            D3D,
            "choosing the threads of a quad in a compute shader",
            compute(
                "static @x: float in private",
                "%0 = wave.quad_read_x float(1.0) : float\nstore @x, %0",
                "setup(fours quads)",
            ),
        ),
        (
            (6, 6),
            D3D,
            "finding the level of a texture in a compute shader",
            compute(
                &format!("{texture}\nstatic @x: float4 in private"),
                "%0 = load @t : tex<2d, float4>\n%1 = load @s : sampler\n%2 = tex_sample %0, %1, zero<float2> : float4\nstore @x, %2",
                "",
            ),
        ),
        (
            (6, 6),
            D3D,
            "a number of lanes for each wave",
            compute("", "", "setup(lanes 16)"),
        ),
        (
            (6, 8),
            D3D,
            "a range for the number of lanes",
            compute("", "", "setup(lanes 16 to 64)"),
        ),
        (
            (6, 7),
            D3D,
            "comparing with a level other than zero",
            fragment(
                compared,
                "",
                &sampled("tex_sample.level.compare %0, %1, zero<float2>, float(0.5), float(1.0)"),
            ),
        ),
        (
            (6, 8),
            D3D,
            "comparing with a bias or a gradient",
            fragment(
                compared,
                "",
                &sampled("tex_sample.bias.compare %0, %1, zero<float2>, float(0.5), float(1.0)"),
            ),
        ),
        (
            (6, 8),
            D3D,
            "the level of a texture for a sampler that compares",
            fragment(compared, "", &sampled("tex_lod %0, %1, zero<float2>")),
        ),
        (
            (6, 7),
            D3D,
            "a multisampled texture that shaders write to",
            fragment(
                "param @t: tex<2d, float4, rw, ms> in handle",
                "",
                "%0 = load @t : tex<2d, float4, rw, ms>\ntex_store %0, zero<uint2>, uint(0), zero<float4>\ntex_store %0, zero<uint2>, uint(1), zero<float4>",
            ),
        ),
        (
            (6, 2),
            "hlsl",
            "the bits of a number with 16 bits",
            compute(
                "static @x: uint in private\nparam @n: float in uniform",
                "%0 = load @n : float\n%1 = cast %0 : half\n%2 = cast %0 : half\n%3 = make %1, %2 : half2\n%4 = bitcast %3 : uint\nstore @x, %4",
                "",
            ),
        ),
        (
            (6, 2),
            D3D,
            "a type with 16 bits",
            compute(
                "static @x: uint16_t in private\nparam @n: uint in uniform",
                "%0 = load @n : uint\n%1 = cast %0 : uint16_t\nstore @x, %1",
                "",
            ),
        ),
        (
            (6, 2),
            "dxil",
            "a type with 16 bits",
            compute(
                "static @x: half in private\nparam @n: uint in uniform",
                "%0 = load @n : uint\n%1 = cast %0 : half\nstore @x, %1",
                "",
            ),
        ),
        (
            (6, 2),
            "hlsl",
            "a number with 16 bits in memory that the host sees",
            compute(
                "param @x: structured<half, rw> in handle",
                "%0 = load @x : structured<half, rw>\n%1 = buf_ptr %0, uint(0) : ptr<storage, half>\nstore %1, half(1.0)",
                "",
            ),
        ),
        (
            (6, 2),
            "hlsl",
            "a number with 16 bits in memory that the host sees",
            compute(
                "param @x: bytes<rw> in handle",
                "%0 = load @x : bytes<rw>\nbyte_store %0, uint(0), half(1.0)",
                "",
            ),
        ),
        ((6, 8), D3D, "'SV_StartVertexLocation'", "fn main(%0/v: uint sys(SV_StartVertexLocation 0)) -> void {\nreturn\n}\nentry vertex \"main\" main\n".into()),
        ((6, 6), D3D, "a resource that a number names", compute("static @x: uint in private\nparam @n: uint in uniform", "%0 = load @n : uint\n%1 = descriptor_heap uint(2) : bytes<ro>[]\n%2 = elem %1, %0 : bytes<ro>\n%3 = byte_load %2, uint(0) : uint\nstore @x, %3", "")),
        ((6, 9), D3D, "a ray query with opacity micromaps", query(1024)),
        ((6, 5), D3D, "a ray query", query(0)),
        ((2, 4), "metal", "a ray query", query(0)),
        ((3, 0), "metal", "a matrix in 'groupshared' memory", compute("shared @m: float2x3 in shared\nstatic @x: float2x3 in private", "%0 = load @m : float2x3\nstore @x, %0", "")),
        ((3, 0), "metal", "a matrix in 'groupshared' memory", compute("struct Held { n: uint, m: float2x2[4] }\nshared @m: $Held in shared\nstatic @x: uint in private", "%0 = field_ptr.0 @m : ptr<shared, uint>\n%1 = load %0 : uint\nstore @x, %1", "")),
        ((6, 5), D3D, "the index of a geometry in a shader that a ray runs", "static @x: uint in private\nfn main() -> void {\n%0 = ray_get.geometry_index : uint\nstore @x, %0\nreturn\n}\nentry intersection \"main\" main\n".into()),
        ((4, 60), "glsl", "ray tracing", query(0)),
        ((6, 9), D3D, "putting threads into another order", "fn main() -> void {\nreorder_thread uint(1), uint(2)\nreturn\n}\nentry raygeneration \"main\" main\n".into()),
        ((4, 60), "glsl", "code that the program has written itself", compute("", "header.glsl_version \"460\"", "")),
        // A type of the text itself can bring such a line, too.
        ((4, 60), "glsl", "code that the program has written itself", compute("struct Hit native \"Hit\" glsl_version \"460\" { at: float }\nstatic @h: $Hit in private\nstatic @x: float in private", "%0 = load @h : $Hit\n%1 = field.0 %0 : float\nstore @x, %1", "")),
        (
            (6, 9),
            D3D,
            "a hit object",
            "static @x: uint in private
fn main() -> void {
%0 = var : ptr<local, hitobject>
hit_object.miss %0, uint(0), uint(1), zero<float3>, float(0.0), zero<float3>, float(1.0)
%1 = hit_object_get.record %0 : uint
store @x, %1
return
}
entry raygeneration \"main\" main
"
            .into(),
        ),
        (
            (6, 1),
            D3D,
            "the value of an input at a vertex",
            "fn main(%0/c: float4 io(COLOR 0 flat)) -> float4 sys(SV_Target 0) {
%1 = attribute.vertex %0, uint(1) : float4
return %1
}
entry fragment \"main\" main
"
            .into(),
        ),
        (
            (6, 5),
            D3D,
            "comparing the threads of a wave",
            compute(
                "static @x: uint4 in private\nparam @n: uint in uniform",
                "%0 = load @n : uint\n%1 = wave.match %0 : uint4\nstore @x, %1",
                "",
            ),
        ),
        (
            (6, 5),
            D3D,
            "an operation over some of the threads of a wave",
            compute(
                "static @x: uint in private\nparam @n: uint4 in uniform",
                "%0 = load @n : uint4\n%1 = swizzle.x %0 : uint\n%2 = wave.prefix_sum %1, %0 : uint\nstore @x, %2",
                "",
            ),
        ),
        ((6, 5), D3D, "sampler feedback", fragment(&format!("param @f: tex<2d, float4, min_mip> in handle\n{texture}"), "", "%0 = load @f : tex<2d, float4, min_mip>\n%1 = load @t : tex<2d, float4>\n%2 = load @s : sampler\ntex_feedback.level %0, %1, %2, zero<float2>, float(0.0)")),
        ((6, 7), D3D, "an offset that is not a constant", fragment(&format!("{texture}\nparam @n: int2 in uniform\nstatic @x: float4 in private"), "", "%0 = load @t : tex<2d, float4>\n%1 = load @s : sampler\n%2 = load @n : int2\n%3 = tex_sample.level.offset %0, %1, zero<float2>, float(0.0), %2 : float4\nstore @x, %3")),
        ((6, 3), D3D, "a function that other code calls", "fn twice(%0/x: float) -> float export 65535 {\n%1 = mul %0, float(2.0) : float\nreturn %1\n}\n".into()),
        ((6, 8), D3D, "a node shader", stage("node \"main\" main threads 1 1 1 setup(node thread)")),
    ]
}

/// The version before this one that exists.
fn before((major, minor): (u8, u8)) -> (u8, u8) {
    match (major, minor) {
        (4, 60) => (4, 50),
        (3, 0) => (2, 4),
        _ => (major, minor - 1),
    }
}

#[test]
fn a_program_needs_the_version_that_has_what_it_uses() {
    for (since, langs, what, text) in rows() {
        let text = with_a_result(&text);
        for name in langs.split(' ') {
            let lang = Lang::ALL.into_iter().find(|l| l.name() == name).unwrap();
            let kind = match lang {
                Lang::Metal => "Metal",
                Lang::Glsl => "GLSL",
                _ => "shader model",
            };
            let old = before(since);
            let message = format!(
                "E41013 {what} needs {kind} {}.{}, but the target allows only {}.{}",
                since.0, since.1, old.0, old.1
            );
            assert_eq!(said(lang, old, &text), [message], "{name}: {text}");
            let later = said(lang, since, &text);
            let is_refused = later.iter().any(|m| m.starts_with("E41013"));
            assert!(!is_refused, "{name}: {later:?}\n{text}");
        }
    }
}

/// HLSL calculates with 32 bits there, as its compiler always has.
#[test]
fn small_numbers_in_calculations_are_for_every_shader_model() {
    let text = compute(
        "static @x: half in private\nparam @n: uint in uniform",
        "%0 = load @n : uint\n%1 = cast %0 : half\nstore @x, %1",
        "",
    );
    assert_eq!(said(Lang::Hlsl, (6, 0), &text), [""; 0]);
}
