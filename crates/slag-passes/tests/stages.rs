//! Instructions that only one stage has.

mod common;

use common::*;
use slag_base::Diags;
use slag_ir::*;
use slag_layout::assign;
use slag_passes::{Wishes, legalize};

/// The program for a target, or what stands in its way.
fn legal(lang: Lang, text: &str) -> String {
    let (mut m, mut names) = read(text);
    let platform = older(lang);
    let mut diags = Diags::new();
    let layouts = assign(&mut m, &platform, &names, &mut diags);
    match legalize(
        m,
        &layouts,
        &platform,
        &Wishes::NONE,
        &mut Room::unlimited(),
        &mut names,
        &mut diags,
    ) {
        Some(m) => print(&m, &names).to_string(),
        None => diags
            .iter()
            .map(|d| format!("{}: {}\n", d.code, d.message))
            .collect(),
    }
}

/// The matrix of the source is three inputs for some targets, and each needs an instruction of its own.
#[test]
fn an_input_is_named_by_its_global_or_parameter() {
    let text = r#"
fn main(%0/n: float3 io(NORMAL 0), %1/m: float2x2 io(MAT 0)) -> float4 sys(SV_Target 0) {
  %2 = swizzle.zx %0 : float2
  %3 = attribute.snapped %2, const<int2>{int(3), int(-8)} : float2
  %4 = attribute.centroid %1 : float2x2
  %5 = elem %4, uint(1) : float2
  %6 = make %3, %5 : float4
  return %6
}
entry fragment "main" main
"#;
    expect(
        &legal(Lang::Spirv, text),
        r#"
        input @n: float3 in input io(NORMAL 0 loc 0) entry 0
        input @m.1: float2 in input io(MAT 1 loc 2) entry 0
        output @entryPointParam_main: float4 in output sys(SV_Target 0 loc 0) entry 0
        fn main() -> void {
          %0 = attribute.snapped @n, const<float2>{float(0.1875), float(-0.5)} : float3
          %1 = swizzle.zx %0 : float2
          %2 = attribute.centroid @m.1 : float2
          %3 = make %1, %2 : float4
          store @entryPointParam_main, %3
          return
        }
        entry fragment "main" main
        "#,
    );
    expect(
        &legal(Lang::Hlsl, text),
        r#"
        fn main(%0/n: float3 io(NORMAL 0 loc 0), %1/m: float2x2 io(MAT 0 loc 1)) -> float4 sys(SV_Target 0 loc 0) {
          %2 = attribute.snapped %0, const<int2>{int(3), int(-8)} : float3
          %3 = swizzle.zx %2 : float2
          %4 = attribute.centroid %1 : float2x2
          %5 = elem %4, uint(1) : float2
          %6 = make %3, %5 : float4
          return %6
        }
        entry fragment "main" main
        "#,
    );
}

#[test]
fn an_input_with_a_value_for_each_vertex_is_an_array() {
    let text = r#"
fn main(%0/c: float3 io(COLOR 0 flat), %1/k: uint io(K 0)) -> float4 sys(SV_Target 0) {
  %2 = attribute.vertex %0, %1 : float3
  %3 = make %2, float(1) : float4
  return %3
}
entry fragment "main" main
"#;
    expect(
        &legal(Lang::Glsl, text),
        r#"
        input @c: float3[3] in input io(COLOR 0 loc 0 pervertex) entry 0
        input @k: uint in input io(K 0 loc 1 flat) entry 0
        output @entryPointParam_main: float4 in output sys(SV_Target 0 loc 0) entry 0
        fn main() -> void {
          %0/k = load @k : uint
          %1 = elem_ptr @c, %0 : ptr<input, float3>
          %2 = load %1 : float3
          %3 = make %2, float(1.0) : float4
          store @entryPointParam_main, %3
          return
        }
        entry fragment "main" main
        "#,
    );
    expect(
        &legal(Lang::Hlsl, text),
        r#"
        fn main(%0/c: float3 io(COLOR 0 loc 0 flat), %1/k: uint io(K 0 loc 1 flat)) -> float4 sys(SV_Target 0 loc 0) {
          %2 = attribute.vertex %0, %1 : float3
          %3 = make %2, float(1.0) : float4
          return %3
        }
        entry fragment "main" main
        "#,
    );
}

/// A value that is not an input, one that is computed between the vertices, and one that is needed in both forms.
#[test]
fn only_inputs_have_other_places() {
    let of = |value: &str, op: &str, used: &str| text(value, op, used);
    expect(
        &legal(Lang::Hlsl, &of("%0", "vertex %2, uint(1)", "%2")),
        r#"
        E39027: 'GetAttributeAtVertex' must reference a vertex input directly, and the vertex input must be decorated with 'pervertex' or 'nointerpolation'.
        "#,
    );
    expect(
        &legal(Lang::Glsl, &of("%1", "vertex %2, uint(1)", "%2")),
        r#"
        S0001: slag does not support reading an input that has a value for each vertex as one value for glsl yet
        "#,
    );
    expect(
        &legal(Lang::Glsl, &of("%0", "centroid %3", "%2")),
        r#"
        S0001: slag does not support computing something that is not an input for another place yet
        "#,
    );
}

fn text(value: &str, op: &str, used: &str) -> String {
    format!(
        r#"
fn main(%0/n: float3 io(NORMAL 0), %1/c: float3 io(COLOR 0 flat)) -> float4 sys(SV_Target 0) {{
  %2 = swizzle.xyz {value} : float3
  %3 = mul %2, %2 : float3
  %4 = attribute.{op} : float3
  %5 = add %4, {used} : float3
  %6 = make %5, float(1) : float4
  return %6
}}
entry fragment "main" main
"#
    )
}

/// HLSL keeps the order of the primitives itself. GLSL has no function that does it only in some places.
#[test]
fn ordered_resources_bracket_the_whole_shader() {
    let text = r#"
param @t: tex<2d, float4, ordered> in handle
fn main(%0/p: float4 sys(SV_Position 0)) -> float4 sys(SV_Target 0) {
  %1 = swizzle.xy %0 : float2
  %2 = cast %1 : uint2
  %3 = load @t : tex<2d, float4, ordered>
  %4 = tex_load.zero %3, %2 : float4
  return %4
}
entry fragment "main" main
"#;
    expect(
        &legal(Lang::Glsl, text),
        r#"
        input @p: float4 in input sys(SV_Position 0) entry 0
        output @entryPointParam_main: float4 in output sys(SV_Target 0 loc 0) entry 0
        param @t: tex<2d, float4, ordered> in handle bind(descriptor 0 0)
        fn main() -> void {
          interlock.begin
          %0/p = load @p : float4
          %1 = swizzle.xy %0 : float2
          %2 = cast %1 : uint2
          %3 = load @t : tex<2d, float4, ordered>
          %4 = tex_load.zero %3, %2 : float4
          store @entryPointParam_main, %4
          interlock.end
          return
        }
        entry fragment "main" main
        "#,
    );
    expect(
        &legal(Lang::Hlsl, text),
        r#"
        param @t: tex<2d, float4, ordered> in handle bind(u 0 0)
        fn main(%0/p: float4 sys(SV_Position 0)) -> float4 sys(SV_Target 0 loc 0) {
          %1 = swizzle.xy %0 : float2
          %2 = cast %1 : uint2
          %3 = load @t : tex<2d, float4, ordered>
          %4 = tex_load.zero %3, %2 : float4
          return %4
        }
        entry fragment "main" main
        "#,
    );
}

/// Entry points with different groups use the same function, so it reads a variable.
#[test]
fn the_size_of_a_group_comes_from_the_entry_point() {
    let text = |second: &str| {
        format!(
            r#"
param @o: structured<uint, rw> in handle
fn size() -> uint noinline {{
  %0 = system_value.group_size : uint3
  %1 = swizzle.x %0 : uint
  return %1
}}
fn a() -> void {{
  %0 = call size() : uint
  %1 = load @o : structured<uint, rw>
  %2 = buf_ptr %1, uint(0) : ptr<storage, uint>
  store %2, %0
  return
}}
fn b() -> void {{
  %0 = call size() : uint
  %1 = load @o : structured<uint, rw>
  %2 = buf_ptr %1, uint(1) : ptr<storage, uint>
  store %2, %0
  return
}}
entry compute "a" a threads 4 1 1
entry compute "b" b threads {second} 1 1
"#
        )
    };
    expect(
        &legal(Lang::Spirv, &text("4")),
        r#"
        param @o: structured<uint, rw, std430> in handle bind(descriptor 0 0)
        fn size() -> uint noinline {
          return uint(4)
        }
        fn a() -> void {
          %0 = call size() : uint
          %1 = load @o : structured<uint, rw, std430>
          %2 = buf_ptr %1, uint(0) : ptr<storage, uint>
          store %2, %0
          return
        }
        fn b() -> void {
          %0 = call size() : uint
          %1 = load @o : structured<uint, rw, std430>
          %2 = buf_ptr %1, uint(1) : ptr<storage, uint>
          store %2, %0
          return
        }
        entry compute "a" a threads 4 1 1
        entry compute "b" b threads 4 1 1
        "#,
    );
    expect(
        &legal(Lang::Spirv, &text("8")),
        r#"
        static @group_size: uint3 in private
        param @o: structured<uint, rw, std430> in handle bind(descriptor 0 0)
        fn size() -> uint noinline {
          %0 = load @group_size : uint3
          %1 = swizzle.x %0 : uint
          return %1
        }
        fn a() -> void {
          store @group_size, const<uint3>{uint(4), uint(1), uint(1)}
          %0 = call size() : uint
          %1 = load @o : structured<uint, rw, std430>
          %2 = buf_ptr %1, uint(0) : ptr<storage, uint>
          store %2, %0
          return
        }
        fn b() -> void {
          store @group_size, const<uint3>{uint(8), uint(1), uint(1)}
          %0 = call size() : uint
          %1 = load @o : structured<uint, rw, std430>
          %2 = buf_ptr %1, uint(1) : ptr<storage, uint>
          store %2, %0
          return
        }
        entry compute "a" a threads 4 1 1
        entry compute "b" b threads 8 1 1
        "#,
    );
}

/// The text is part of the program, and the values are numbers.
#[test]
fn a_message_has_a_known_text_and_numbers() {
    let text = r#"
struct Pair { a: uint, b: uint }
fn main() -> void {
  %0 = make uint(1), uint(2) : $Pair
  abort "at %u", %0
  return
}
entry compute "main" main threads 1 1 1
"#;
    expect(
        &legal(Lang::Spirv, text),
        r#"
        E55211: an argument of this type is not supported in an abort message; only scalar and vector arguments are allowed.
        "#,
    );
}
