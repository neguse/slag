//! Entry points in the form of each target.

use crate::common::*;
use slag_base::{Diags, Names};
use slag_ir::*;
use slag_passes::*;

fn legal(lang: Lang, text: &str) -> Result<(Module<Mono>, Names), String> {
    legal_at(Platform::new(lang), text, |_, _, _| Box::new(entry::Given))
}

/// `places` says where the varyings are.
fn legal_at(
    platform: Platform,
    text: &str,
    places: fn(&mut Module<Mono>, &Platform, &mut Names) -> Box<dyn entry::Locations>,
) -> Result<(Module<Mono>, Names), String> {
    let (mut m, mut names) = read(text);
    let mut diags = Diags::new();
    let places = places(&mut m, &platform, &mut names);
    let done = entry::legalize_entries(&mut m, &platform, &mut names, &mut diags, &*places);
    if done.is_some() {
        let clean_all = |m: &mut Module<Mono>| {
            let (mut t, funcs) = split(m);
            for (_, f) in funcs.iter_mut() {
                clean(&mut f.body, &mut t);
            }
        };
        clean_all(&mut m);
        entry::settle_absent(&mut m, &platform, &mut diags);
        clean_all(&mut m);
    }
    if diags.errors() > 0 {
        return Err(diags
            .iter()
            .map(|d| format!("{}: {}\n", d.code, d.message))
            .collect());
    }
    let order = calls::callees_first(&m, &names, &mut diags).unwrap();
    let m: Module<Mono> = compact::compact(&m, &order);
    let problems = verify(&m, &names);
    assert!(problems.is_empty(), "{problems:#?}\n{}", print(&m, &names));
    Ok((m, names))
}

fn check(lang: Lang, text: &str, expected: &str) {
    let (m, names) = legal(lang, text).unwrap();
    expect(&print(&m, &names), expected);
}

const VERTEX: &str = r#"
struct In { position: float3 io(POSITION 0), color: float4 io(COLOR 0), id: uint sys(SV_VertexID 0) }
struct Out { at: float4 sys(SV_Position 0), color: float4 io(COLOR 0), kind: uint io(KIND 0) }
fn main(%0/input: $In) -> $Out {
  %1 = field.0 %0 : float3
  %2 = make %1, float(1.0) : float4
  %3 = field.1 %0 : float4
  %4 = field.2 %0 : uint
  %5 = make %2, %3, %4 : $Out
  return %5
}
entry vertex "main" main
"#;

#[test]
fn varyings_of_khronos_targets_are_globals() {
    check(
        Lang::Spirv,
        VERTEX,
        r#"
        input @input.position: float3 in input io(POSITION 0 loc 0) entry 0
        input @input.color: float4 in input io(COLOR 0 loc 1) entry 0
        input @SV_VulkanVertexID: uint in input sys(SV_VulkanVertexID 0) entry 0
        input @SV_StartVertexLocation: uint in input sys(SV_StartVertexLocation 0) entry 0
        output @entryPointParam_main.at: float4 in output sys(SV_Position 0) entry 0
        output @entryPointParam_main.color: float4 in output io(COLOR 0 loc 0) entry 0
        output @entryPointParam_main.kind: uint in output io(KIND 0 loc 1 flat) entry 0
        fn main() -> void {
          %0 = load @input.position : float3
          %1 = load @input.color : float4
          %2 = load @SV_VulkanVertexID : uint
          %3 = load @SV_StartVertexLocation : uint
          %4 = sub %2, %3 : uint
          %5 = make %0, float(1.0) : float4
          store @entryPointParam_main.at, %5
          store @entryPointParam_main.color, %1
          store @entryPointParam_main.kind, %4
          return
        }
        entry vertex "main" main
        "#,
    );
}

#[test]
fn metal_has_one_struct_for_what_comes_from_another_stage() {
    check(
        Lang::Metal,
        VERTEX,
        r#"
        struct In { position: float3 io(POSITION 0 loc 0), color: float4 io(COLOR 0 loc 1) }
        struct Out { at: float4 sys(SV_Position 0), color: float4 io(COLOR 0 loc 0), kind: uint io(KIND 0 loc 1 flat) }
        fn main(%0/input: $In, %1/input_id: uint sys(SV_VulkanVertexID 0)) -> $Out {
          %2 = field.0 %0 : float3
          %3 = field.1 %0 : float4
          %4 = make %2, float(1.0) : float4
          %5 = make %4, %3, %1 : $Out
          return %5
        }
        entry vertex "main" main
        "#,
    );
}

#[test]
fn hlsl_keeps_the_structs_of_the_source() {
    check(
        Lang::Hlsl,
        VERTEX,
        r#"
        struct In { position: float3 io(POSITION 0 loc 0), color: float4 io(COLOR 0 loc 1), id: uint sys(SV_VertexID 0) }
        struct Out { at: float4 sys(SV_Position 0), color: float4 io(COLOR 0 loc 0), kind: uint io(KIND 0 loc 1 flat) }
        fn main(%0/input: $In) -> $Out {
          %1 = field.0 %0 : float3
          %2 = field.1 %0 : float4
          %3 = field.2 %0 : uint
          %4 = make %1, float(1.0) : float4
          %5 = make %4, %2, %3 : $Out
          return %5
        }
        entry vertex "main" main
        "#,
    );
}

const PIXEL: &str = r#"
struct Surface { color: float4 sys(SV_Target 0), extra: float4 sys(SV_Target 1) }
fn main(%0/at: uint2 sys(SV_Position 0), %1/front: uint sys(SV_IsFrontFace 0), %2/on: bool io(ON 0), %3/m: float2x3 io(M 0), %4/depth: out ptr<local, float> sys(SV_Depth 0)) -> $Surface {
  %5 = swizzle.xyxy %0 : uint4
  %6 = cast %5 : float4
  if^0 %2 {
    store %4, float(0.5)
    break^0
  } else {
    discard
    break^0
  }
  %7 = elem %3, uint(1) : float3
  %8 = add %1, uint(1) : uint
  %9 = cast %8 : float
  %10 = make %7, %9 : float4
  %11 = make %6, %10 : $Surface
  return %11
}
entry fragment "main" main
"#;

#[test]
fn system_values_are_converted_to_the_types_of_the_program() {
    check(
        Lang::Glsl,
        PIXEL,
        r#"
        input @at: float4 in input sys(SV_Position 0) entry 0
        input @front: bool in input sys(SV_IsFrontFace 0) entry 0
        input @on: uint in input io(ON 0 loc 0 flat) entry 0
        input @m.1: float3 in input io(M 1 loc 2) entry 0
        output @depth: float in output sys(SV_Depth 0) entry 0
        output @entryPointParam_main.color: float4 in output sys(SV_Target 0 loc 0) entry 0
        output @entryPointParam_main.extra: float4 in output sys(SV_Target 1 loc 1) entry 0
        fn main() -> void {
          %0 = load @at : float4
          %1 = swizzle.xy %0 : float2
          %2/at = cast %1 : uint2
          %3 = load @front : bool
          %4/front = cast %3 : uint
          %5 = load @on : uint
          %6/on = cast %5 : bool
          %7 = load @m.1 : float3
          %8 = swizzle.xyxy %2 : uint4
          %9 = cast %8 : float4
          if^10 %6 {
            break^10
          } else {
            discard
            break^10
          }
          %10 = add %4, uint(1) : uint
          %11 = cast %10 : float
          %12 = make %7, %11 : float4
          store @depth, float(0.5)
          store @entryPointParam_main.color, %9
          store @entryPointParam_main.extra, %12
          return
        }
        entry fragment "main" main
        "#,
    );
}

#[test]
fn an_out_parameter_becomes_a_part_of_the_result() {
    check(
        Lang::Wgsl,
        PIXEL,
        r#"
        struct main_Input { on: uint io(ON 0 loc 0 flat), m_0: float3 io(M 0 loc 1), m_1: float3 io(M 1 loc 2) }
        struct Surface { depth: float sys(SV_Depth 0), color: float4 sys(SV_Target 0 loc 0), extra: float4 sys(SV_Target 1 loc 1) }
        fn main(%0/at: float4 sys(SV_Position 0), %1/front: bool sys(SV_IsFrontFace 0), %2/input: $main_Input) -> $Surface {
          %3 = swizzle.xy %0 : float2
          %4/at = cast %3 : uint2
          %5/front = cast %1 : uint
          %6 = field.0 %2 : uint
          %7/on = cast %6 : bool
          %8 = field.2 %2 : float3
          %9 = swizzle.xyxy %4 : uint4
          %10 = cast %9 : float4
          if^8 %7 {
            break^8
          } else {
            discard
            break^8
          }
          %11 = add %5, uint(1) : uint
          %12 = cast %11 : float
          %13 = make %8, %12 : float4
          %14 = make float(0.5), %10, %13 : $Surface
          return %14
        }
        entry fragment "main" main
        "#,
    );
}

const CLIP: &str = r#"
struct Out { at: float4 sys(SV_Position 0), more: float[2] sys(SV_ClipDistance 1), first: float2 sys(SV_ClipDistance 0) }
fn main(%0/id: uint sys(SV_InstanceID 0), %1/color: inout ptr<local, float3> io(COLOR 0)) -> $Out {
  %2 = cast %0 : float
  %3 = splat %2 : float4
  %4 = make %2, float(1.0) : float[2]
  %5 = make float(2.0), %2 : float2
  %6 = make %3, %4, %5 : $Out
  %7 = load %1 : float3
  %8 = neg %7 : float3
  store %1, %8
  return %6
}
entry vertex "main" main
"#;

#[test]
fn metal_takes_all_clip_distances_as_one_array() {
    check(
        Lang::Metal,
        CLIP,
        r#"
        struct main_Input { color: float3 io(COLOR 0 loc 0) }
        struct Out { color: float3 io(COLOR 0 loc 0), at: float4 sys(SV_Position 0), more: float[4] sys(SV_ClipDistance 0) }
        fn main(%0/SV_VulkanInstanceID: uint sys(SV_VulkanInstanceID 0), %1/SV_StartInstanceLocation: uint sys(SV_StartInstanceLocation 0), %2/input: $main_Input) -> $Out {
          %3/id = sub %0, %1 : uint
          %4/color = field.0 %2 : float3
          %5 = cast %3 : float
          %6 = splat %5 : float4
          %7/color = neg %4 : float3
          %8 = make float(2.0), %5, %5, float(1.0) : float[4]
          %9 = make %7, %6, %8 : $Out
          return %9
        }
        entry vertex "main" main
        "#,
    );
}

const LANES: &str = r#"
fn lane() -> uint { %0 = system_value.SV_WaveLaneIndex : uint return %0 }
fn main(%0/id: uint2 sys(SV_DispatchThreadID 0)) -> void {
  %1 = call lane() : uint
  %2 = system_value.SV_WaveLaneIndex : uint
  printf "%u %u", %1, %2
  return
}
entry compute "main" main threads 8 8 1
"#;

#[test]
fn functions_read_system_values_from_a_global() {
    check(
        Lang::Spirv,
        LANES,
        r#"
        input @SV_WaveLaneIndex: uint in input sys(SV_WaveLaneIndex 0)
        fn lane() -> uint {
          %0 = load @SV_WaveLaneIndex : uint
          return %0
        }
        fn main() -> void {
          %0 = call lane() : uint
          %1 = load @SV_WaveLaneIndex : uint
          printf "%u %u", %0, %1
          return
        }
        entry compute "main" main threads 8 8 1
        "#,
    );
}

#[test]
fn a_metal_entry_point_hands_system_values_to_functions() {
    check(
        Lang::Metal,
        LANES,
        r#"
        static @SV_WaveLaneIndex: uint in private
        fn lane() -> uint {
          %0 = load @SV_WaveLaneIndex : uint
          return %0
        }
        fn main(%0/id: uint3 sys(SV_DispatchThreadID 0), %1/SV_WaveLaneIndex: uint sys(SV_WaveLaneIndex 0)) -> void {
          store @SV_WaveLaneIndex, %1
          %2 = call lane() : uint
          %3 = load @SV_WaveLaneIndex : uint
          printf "%u %u", %2, %3
          return
        }
        entry compute "main" main threads 8 8 1
        "#,
    );
}

#[test]
fn hlsl_asks_for_lanes_with_an_operation() {
    check(
        Lang::Hlsl,
        LANES,
        r#"
        fn lane() -> uint {
          %0 = wave.lane_index : uint
          return %0
        }
        fn main(%0/id: uint3 sys(SV_DispatchThreadID 0)) -> void {
          %1 = call lane() : uint
          %2 = wave.lane_index : uint
          printf "%u %u", %1, %2
          return
        }
        entry compute "main" main threads 8 8 1
        "#,
    );
}

/// The report for the pixel shader when its parameter `on` is declared in another way.
fn error(lang: Lang, declared: &str, condition: &str) -> Option<String> {
    let old = "%2/on: bool io(ON 0)";
    assert!(PIXEL.contains(old));
    let text = PIXEL
        .replace(old, &format!("%2/on: {declared}"))
        .replace("if^0 %2", &format!("if^0 {condition}"));
    legal(lang, &text).err()
}

const NAMELESS: &str = r#"
struct Out { at: float4 sys(SV_Position 0), color: float4 io(_ 0 loc 0), uv: float2 io(_ 0 loc 3), glow: float2 io(GLOW 1 loc 4) }
fn main(%0/at: float4 io(_ 0 loc 0), %1/uv: float2 io(_ 0 loc 2)) -> $Out {
  %2 = make %0, %0, %1, %1 : $Out
  return %2
}
entry vertex "main" main
"#;

/// Metal and Direct3D pair the values of two stages by name, and a source for Vulkan often gives only locations.
#[test]
fn values_without_a_semantic_are_named_after_their_location() {
    check(
        Lang::Metal,
        NAMELESS,
        r#"
        struct main_Input { at: float4 io(_SLANG_ATTR 0 loc 0), uv: float2 io(_SLANG_ATTR 2 loc 2) }
        struct Out { at: float4 sys(SV_Position 0), color: float4 io(_SLANG_ATTR 0 loc 0), uv: float2 io(_SLANG_ATTR 3 loc 3), glow: float2 io(GLOW 1 loc 4) }
        fn main(%0/input: $main_Input) -> $Out {
          %1/at = field.0 %0 : float4
          %2/uv = field.1 %0 : float2
          %3 = make %1, %1, %2, %2 : $Out
          return %3
        }
        entry vertex "main" main
        "#,
    );
    check(
        Lang::Hlsl,
        NAMELESS,
        r#"
        struct Out { at: float4 sys(SV_Position 0), color: float4 io(_SLANG_ATTR 0 loc 0), uv: float2 io(_SLANG_ATTR 3 loc 3), glow: float2 io(GLOW 1 loc 4) }
        fn main(%0/at: float4 io(_SLANG_ATTR 0 loc 0), %1/uv: float2 io(_SLANG_ATTR 2 loc 2)) -> $Out {
          %2 = make %0, %0, %1, %1 : $Out
          return %2
        }
        entry vertex "main" main
        "#,
    );
    let (m, names) = legal(Lang::Wgsl, NAMELESS).unwrap();
    assert!(!print(&m, &names).contains("_SLANG_ATTR"));
}

#[test]
fn a_vertex_shader_without_a_position_is_reported_where_nothing_else_could_give_one() {
    let flat = "fn main(%0/a: float4 io(A 0)) -> float4 io(COLOR 0) {\n  return %0\n}\nentry vertex \"main\" main\n";
    let empty = "fn main() -> void {\n  return\n}\nentry vertex \"main\" main\n";
    let report = |lang: Lang, text: &str| legal(lang, text).err().unwrap_or_default();
    assert_eq!(
        report(Lang::Metal, flat),
        "S0500: a vertex shader for Metal has to give a position\n"
    );
    assert_eq!(
        report(Lang::Wgsl, flat),
        "S0500: a vertex shader for WGSL has to give a position\n"
    );
    assert_eq!(
        report(Lang::Wgsl, empty),
        "S0500: a vertex shader for WGSL has to give a position\n"
    );
    // Four numbers without a name can only be the position.
    let bare = flat.replace(" io(COLOR 0)", "");
    assert_eq!(report(Lang::Metal, &bare), "");
    assert_eq!(report(Lang::Wgsl, &bare), "");
    // Metal can run a vertex shader without drawing anything, and elsewhere a geometry shader can follow.
    assert_eq!(report(Lang::Metal, empty), "");
    assert_eq!(report(Lang::Spirv, flat), "");
    assert_eq!(report(Lang::Hlsl, flat), "");
}

/// A module of SPIR-V can have such a variable, and the compilers of all other languages refuse it.
#[test]
fn an_input_that_no_stage_gives_stays_only_in_spirv() {
    let text = "\
static @sink: float3 in private
fn main(%0/tint: float3 io(TINT 0)) -> void {
  store @sink, %0
  return
}
entry compute \"main\" main threads 1 1 1
";
    let (m, names) = legal(Lang::Spirv, text).unwrap();
    let text_of_spirv = print(&m, &names).to_string();
    assert!(text_of_spirv.contains("float3 in input"), "{text_of_spirv}");
    for lang in [Lang::Glsl, Lang::Metal, Lang::Wgsl, Lang::Hlsl, Lang::Dxil] {
        assert_eq!(
            legal(lang, text).err().unwrap_or_default(),
            "E39028: a compute shader cannot receive 'tint', because no stage gives it\n"
        );
    }
}

#[test]
fn values_that_a_target_does_not_have_are_reported() {
    assert_eq!(
        error(Lang::Wgsl, "bool sys(SV_InnerCoverage 0)", "%2").unwrap(),
        "E55202: 'SV_InnerCoverage' is not supported as an input of a fragment shader for WGSL\n"
    );
    assert_eq!(
        error(Lang::Metal, "float2 sys(SV_SampleIndex 0)", "true").unwrap(),
        "E55203: 'SV_SampleIndex' has the type 'uint', and the type in the program does not fit\n"
    );
    // Metal has no conservative rasterization, so no pixel is covered entirely.
    assert_eq!(
        error(Lang::Metal, "bool sys(SV_InnerCoverage 0)", "%2"),
        None
    );
}

/// A vertex shader gives the distances, and both stages can share the struct. Metal has them only on the way to the rasterizer.
#[test]
fn an_input_that_a_target_does_not_have_only_matters_when_it_is_read() {
    let text = r#"
struct V { at: float4 sys(SV_Position 0), cut: float[2] sys(SV_ClipDistance 0), tint: float4 io(TINT 0) }
fn shade(%0/v: $V) -> float4 {
  %1 = field.2 %0 : float4
  %2 = field.1 %0 : float[2]
  %3 = elem %2, int(1) : float
  %4 = make %3, %3, %3, %3 : float4
  %5 = mul %1, WHAT : float4
  return %5
}
fn main(%0/v: $V) -> float4 sys(SV_Target 0) {
  %1 = call shade(%0) : float4
  return %1
}
entry fragment "main" main
"#;
    check(
        Lang::Metal,
        &text.replace("WHAT", "%1"),
        r#"struct V#0 { at: float4 sys(SV_Position 0), cut: float[2] sys(SV_ClipDistance 0), tint: float4 io(TINT 0) }
struct V#1 { tint: float4 io(TINT 0 loc 0) }
fn shade(%0/v: $V#0) -> float4 {
  %1 = field.2 %0 : float4
  %2 = mul %1, %1 : float4
  return %2
}
fn main(%0/v_at: float4 sys(SV_Position 0), %1/v: $V#1) -> float4 sys(SV_Target 0 loc 0) {
  %2 = field.0 %1 : float4
  %3/v = make %0, undef<float[2]>, %2 : $V#0
  %4 = call shade(%3) : float4
  return %4
}
entry fragment "main" main
"#,
    );
    let read = text.replace("WHAT", "%4");
    assert_eq!(
        legal(Lang::Metal, &read).err().unwrap(),
        "E55202: 'SV_ClipDistance' is not supported as an input of a fragment shader for Metal\n"
    );
    assert!(legal(Lang::Hlsl, &read).is_ok());
}

/// The hardware can have a value in one place and not in another, and each target has other places.
#[test]
fn values_of_vertices_differ_from_target_to_target() {
    let says = |lang: Lang, value: &str| {
        let text = r#"
struct V { at: float4 sys(SV_Position 0), other: VALUE }
struct O { at: float4 sys(SV_Position 0) }
fn main(%0/v: $V[3], %1/to: outlet<points, $O>) -> void {
  %2 = elem %0, int(1) : $V
  %3 = field.0 %2 : float4
  %4 = make %3 : $O
  emit_vertex %1, %4
  return
}
entry geometry "main" main setup(takes triangle, gives point, vertices 1, instances 1)
"#;
        let done = legal(lang, &text.replace("VALUE", value));
        done.err().unwrap_or_default()
    };
    let lacks = |value: &str, lang: Lang| {
        format!(
            "E55202: '{value}' is not supported as a value of each vertex that a geometry shader takes for {}\n",
            lang.title()
        )
    };
    let (layer, size) = (
        "uint sys(SV_RenderTargetArrayIndex 0)",
        "float sys(SV_PointSize 0)",
    );
    for lang in [Lang::Spirv, Lang::Glsl] {
        assert_eq!(says(lang, layer), lacks("SV_RenderTargetArrayIndex", lang));
        assert_eq!(says(lang, size), "");
    }
    for lang in [Lang::Hlsl, Lang::Dxil] {
        assert_eq!(says(lang, layer), "");
        assert_eq!(says(lang, size), lacks("SV_PointSize", lang));
    }
    for lang in [Lang::Spirv, Lang::Glsl, Lang::Hlsl, Lang::Dxil] {
        // No target has it, so the message is the same for all.
        assert_eq!(
            says(lang, "uint sys(SV_SampleIndex 0)"),
            "E55202: 'SV_SampleIndex' cannot be a value of each vertex that a geometry shader takes\n"
        );
        // Any number can become another one, but one position cannot fill two places.
        assert_eq!(says(lang, "int3 sys(SV_ClipDistance 0)"), "");
        assert_eq!(
            says(lang, "float4[2] sys(SV_Position 0)"),
            "E55203: 'SV_Position' has the type 'float4', and the type in the program does not fit\n"
        );
    }
}

/// The numbers of the layout, which reflection also shows to the host.
#[test]
fn parts_of_varyings_have_the_locations_of_the_layout() {
    let (m, names) = legal_at(
        Platform::new(Lang::Spirv),
        r#"
struct Light { colors: float3[2] io(COLOR 0), size: float io(SIZE 0) }
struct In { uv: float2 io(TEXCOORD 0), turn: float3x3 io(TURN 0), light: $Light, last: int io(LAST 0) }
fn main(%0/scale: float io(SCALE 0), %1/input: $In) -> float4 sys(SV_Target 1) {
  %2 = field.1 %1 : float3x3
  %3 = elem %2, uint(2) : float3
  %4 = field.2 %1 : $Light
  %5 = field.0 %4 : float3[2]
  %6 = elem %5, uint(1) : float3
  %7 = field.1 %4 : float
  %8 = field.3 %1 : int
  %9 = cast %8 : float
  %10 = add %7, %9 : float
  %11 = mul %10, %0 : float
  %12 = mul %3, %6 : float3
  %13 = make %12, %11 : float4
  return %13
}
entry fragment "main" main
"#,
        |m, platform, names| {
            let mut diags = Diags::new();
            Box::new(slag_layout::assign(m, platform, names, &mut diags))
        },
    )
    .unwrap();
    expect(
        &print(&m, &names),
        r#"
        input @scale: float in input io(SCALE 0 loc 0) entry 0
        input @input.turn.2: float3 in input io(TURN 2 loc 4) entry 0
        input @input.light.colors: float3[2] in input io(COLOR 0 loc 5) entry 0
        input @input.light.size: float in input io(SIZE 0 loc 7) entry 0
        input @input.last: int in input io(LAST 0 loc 8 flat) entry 0
        output @entryPointParam_main: float4 in output sys(SV_Target 1 loc 1) entry 0
        fn main() -> void {
          %0/scale = load @scale : float
          %1 = load @input.turn.2 : float3
          %2 = load @input.light.colors : float3[2]
          %3 = load @input.light.size : float
          %4 = load @input.last : int
          %5 = elem %2, uint(1) : float3
          %6 = cast %4 : float
          %7 = add %3, %6 : float
          %8 = mul %7, %0 : float
          %9 = mul %1, %5 : float3
          %10 = make %9, %8 : float4
          store @entryPointParam_main, %10
          return
        }
        entry fragment "main" main
        "#,
    );
}

#[test]
fn the_fields_of_a_struct_that_metal_needs_have_different_names() {
    check(
        Lang::Metal,
        r#"
struct Inner { x: float2 io(C 0) }
fn main(%0/x_1: float2 io(A 0), %1/x: float2 io(B 0), %2/i: $Inner) -> float4 sys(SV_Target 0) {
  %3 = field.0 %2 : float2
  %4 = make %0, %1 : float4
  %5 = make %3, %1 : float4
  %6 = add %4, %5 : float4
  return %6
}
entry fragment "main" main
"#,
        r#"
        struct main_Input { x_1: float2 io(A 0 loc 0), x: float2 io(B 0 loc 1), x_2: float2 io(C 0 loc 2) }
        fn main(%0/input: $main_Input) -> float4 sys(SV_Target 0 loc 0) {
          %1/x_1 = field.0 %0 : float2
          %2/x = field.1 %0 : float2
          %3 = field.2 %0 : float2
          %4 = make %1, %2 : float4
          %5 = make %3, %2 : float4
          %6 = add %4, %5 : float4
          return %6
        }
        entry fragment "main" main
        "#,
    );
}

/// Each row and element is a varying of its own, except where the target passes whole arrays.
#[test]
fn arrays_of_matrices_and_structs_are_taken_apart() {
    check(
        Lang::Spirv,
        r#"
struct Light { color: float3, on: bool }
fn main(%0/m: float2x2[2] io(M 0), %1/l: $Light[2] io(L 0)) -> float4 sys(SV_Target 0) {
  %2 = elem %0, uint(1) : float2x2
  %3 = elem %2, uint(0) : float2
  %4 = elem %1, uint(1) : $Light
  %5 = field.0 %4 : float3
  %6 = field.1 %4 : bool
  %7 = swizzle.xy %5 : float2
  %8 = make %3, %7 : float4
  %9 = select %6, %8, zero<float4> : float4
  return %9
}
entry fragment "main" main
"#,
        r#"
        input @m.1.0: float2 in input io(M 2 loc 2) entry 0
        input @l.1.color: float3 in input io(L 2 loc 6) entry 0
        input @l.1.on: uint in input io(L 3 loc 7 flat) entry 0
        output @entryPointParam_main: float4 in output sys(SV_Target 0 loc 0) entry 0
        fn main() -> void {
          %0 = load @m.1.0 : float2
          %1 = load @l.1.color : float3
          %2 = load @l.1.on : uint
          %3 = cast %2 : bool
          %4 = swizzle.xy %1 : float2
          %5 = make %0, %4 : float4
          %6 = select %3, %5, zero<float4> : float4
          store @entryPointParam_main, %6
          return
        }
        entry fragment "main" main
        "#,
    );
}

#[test]
fn vulkan_numbers_of_vertices_are_sums_on_d3d() {
    let text = r#"
fn main(%0/id: uint sys(SV_VulkanVertexID 0)) -> float4 sys(SV_Position 0) {
  %1 = cast %0 : float
  %2 = splat %1 : float4
  return %2
}
entry vertex "main" main
"#;
    let mut platform = Platform::new(Lang::Hlsl);
    platform.version = (6, 8);
    let (m, names) = legal_at(platform, text, |_, _, _| Box::new(entry::Given)).unwrap();
    expect(
        &print(&m, &names),
        r#"
        fn main(%0/SV_VertexID: uint sys(SV_VertexID 0), %1/SV_StartVertexLocation: uint sys(SV_StartVertexLocation 0)) -> float4 sys(SV_Position 0) {
          %2/id = add %0, %1 : uint
          %3 = cast %2 : float
          %4 = splat %3 : float4
          return %4
        }
        entry vertex "main" main
        "#,
    );
}

#[test]
fn entry_points_that_cannot_be_made_are_reported() {
    let refused = |text: &str| legal(Lang::Spirv, text).err().unwrap_or_default();
    let ray = "fn main() -> void {\n  return\n}\nentry closesthit \"main\" main\n";
    assert_eq!(
        legal(Lang::Metal, ray).err().unwrap_or_default(),
        "E36107: Metal has no stage for a closesthit shader\n"
    );
    assert_eq!(
        refused(
            "fn main(%0/all: float4[100000][100000] io(A 0)) -> void {\n  return\n}\nentry fragment \"main\" main\n"
        ),
        "S0001: slag does not support more than 4096 values between stages yet\n"
    );
    assert_eq!(
        refused(
            "struct Empty { }\nfn main(%0/all: $Empty[100000][100000] io(A 0)) -> void {\n  return\n}\nentry fragment \"main\" main\n"
        ),
        "S0001: slag does not support more than 4096 values between stages yet\n"
    );
    // Most targets take these arrays in one piece, whose elements all have a location.
    let two = "fn main(%0/all: float4[LEN] io(A 0), %1/more: float4[LEN] io(B 0)) -> void {\n  return\n}\nentry fragment \"main\" main\n";
    for lang in [Lang::Spirv, Lang::Hlsl, Lang::Metal] {
        let refused = |len: &str| {
            let text = two.replace("LEN", len);
            legal(lang, &text).err().unwrap_or_default()
        };
        assert_eq!(refused("2048"), "");
        for len in ["2049", "2147483647"] {
            assert_eq!(
                refused(len),
                "S0001: slag does not support more than 4096 values between stages yet\n"
            );
        }
    }
}

/// Metal has one array for all distances, so their number is what counts.
#[test]
fn too_many_clip_distances_are_reported() {
    let refused = |a: &str, b: &str| {
        let text = CLIP_TWO.replace("LEN_A", a).replace("LEN_B", b);
        legal(Lang::Metal, &text).err().unwrap_or_default()
    };
    let why = "S0001: slag does not support more than 4096 values between stages yet\n";
    assert_eq!(refused("4", "4"), "");
    assert_eq!(refused("4294967295", "4"), why);
    assert_eq!(refused("4", "4294967295"), why);
    assert_eq!(refused("4294967295", "4294967295"), why);
    assert_eq!(refused("4000][4000][4000", "4"), why);
    let text = CLIP_TWO.replace("LEN_A", "4").replace("LEN_B", "16");
    assert_eq!(
        legal(Lang::Spirv, &text).err().unwrap_or_default(),
        "S0001: slag does not support more than 64 numbers in SV_ClipDistance yet\n"
    );
}

#[test]
fn clip_distances_in_nested_arrays_are_counted_one_by_one() {
    let text = CLIP_TWO.replace("LEN_A", "2][2").replace("LEN_B", "1");
    check(
        Lang::Metal,
        &text,
        r#"
        struct main_Result { a: float[8] sys(SV_ClipDistance 0), entryPointParam_main: float4 sys(SV_Position 0) }
        fn main() -> $main_Result {
          %0 = swizzle.x undef<float4> : float
          %1 = swizzle.y undef<float4> : float
          %2 = swizzle.z undef<float4> : float
          %3 = swizzle.w undef<float4> : float
          %4 = make undef<float>, undef<float>, undef<float>, undef<float>, %0, %1, %2, %3 : float[8]
          %5 = make %4, zero<float4> : $main_Result
          return %5
        }
        entry vertex "main" main
        "#,
    );
}

/// The variable of the hardware is an array of numbers, and nothing of it is a matrix or a struct.
#[test]
fn distances_in_matrices_and_structs_are_numbers() {
    let text = r#"
struct Cut { by: float, on: float2 }
fn main(%0/a: float2x2[2] sys(SV_ClipDistance 0), %1/b: $Cut[2] sys(SV_CullDistance 0)) -> float4 sys(SV_Target 0) {
  %2 = elem %0, int(1) : float2x2
  %3 = elem %2, int(0) : float2
  %4 = elem %1, int(1) : $Cut
  %5 = field.1 %4 : float2
  %6 = add %3, %5 : float2
  %7 = swizzle.xyxy %6 : float4
  return %7
}
entry fragment "main" main
"#;
    check(
        Lang::Spirv,
        text,
        r#"
input @SV_ClipDistance: float[8] in input sys(SV_ClipDistance 0) entry 0
input @SV_CullDistance: float[6] in input sys(SV_CullDistance 0) entry 0
output @entryPointParam_main: float4 in output sys(SV_Target 0 loc 0) entry 0
fn main() -> void {
  %0 = elem_ptr @SV_ClipDistance, int(4) : ptr<input, float>
  %1 = load %0 : float
  %2 = elem_ptr @SV_ClipDistance, int(5) : ptr<input, float>
  %3 = load %2 : float
  %4 = make %1, %3 : float2
  %5 = elem_ptr @SV_CullDistance, int(4) : ptr<input, float>
  %6 = load %5 : float
  %7 = elem_ptr @SV_CullDistance, int(5) : ptr<input, float>
  %8 = load %7 : float
  %9 = make %6, %8 : float2
  %10 = add %4, %9 : float2
  %11 = swizzle.xyxy %10 : float4
  store @entryPointParam_main, %11
  return
}
entry fragment "main" main
"#,
    );
    check(
        Lang::Hlsl,
        text,
        r#"
fn main(%0/a_0: float2x2 sys(SV_ClipDistance 0), %1/a_1: float2x2 sys(SV_ClipDistance 2), %2/b_0_by: float sys(SV_CullDistance 0), %3/b_0_on: float2 sys(SV_CullDistance 1), %4/b_1_by: float sys(SV_CullDistance 2), %5/b_1_on: float2 sys(SV_CullDistance 3)) -> float4 sys(SV_Target 0 loc 0) {
  %6 = elem %1, int(0) : float2
  %7 = add %6, %5 : float2
  %8 = swizzle.xyxy %7 : float4
  return %8
}
entry fragment "main" main
"#,
    );
}

/// The stage before has written all of them, so those that are read keep their places.
#[test]
fn distances_that_nobody_reads_have_their_places() {
    check(
        Lang::Spirv,
        r#"
fn main(%0/last: float sys(SV_ClipDistance 2), %1/first: float[2] sys(SV_ClipDistance 0)) -> float4 sys(SV_Target 0) {
  %2 = splat %0 : float4
  return %2
}
entry fragment "main" main
"#,
        r#"
        input @SV_ClipDistance: float[3] in input sys(SV_ClipDistance 0) entry 0
        output @entryPointParam_main: float4 in output sys(SV_Target 0 loc 0) entry 0
        fn main() -> void {
          %0 = elem_ptr @SV_ClipDistance, int(2) : ptr<input, float>
          %1/last = load %0 : float
          %2 = splat %1 : float4
          store @entryPointParam_main, %2
          return
        }
        entry fragment "main" main
        "#,
    );
}

/// What lies together in memory is one value for the hardware.
#[test]
fn column_major_matrices_are_passed_by_columns() {
    check(
        Lang::Spirv,
        r#"
fn main(%0/m: float2x3c io(M 0)) -> float2x3c sys(SV_Target 0) {
  return %0
}
entry fragment "main" main
"#,
        r#"
        input @m.0: float2 in input io(M 0 loc 0) entry 0
        input @m.1: float2 in input io(M 1 loc 1) entry 0
        input @m.2: float2 in input io(M 2 loc 2) entry 0
        output @entryPointParam_main.0: float2 in output sys(SV_Target 0 loc 0) entry 0
        output @entryPointParam_main.1: float2 in output sys(SV_Target 1 loc 1) entry 0
        output @entryPointParam_main.2: float2 in output sys(SV_Target 2 loc 2) entry 0
        fn main() -> void {
          %0 = load @m.0 : float2
          %1 = load @m.1 : float2
          %2 = load @m.2 : float2
          store @entryPointParam_main.0, %0
          store @entryPointParam_main.1, %1
          store @entryPointParam_main.2, %2
          return
        }
        entry fragment "main" main
        "#,
    );
}

const CLIP_TWO: &str = r#"
fn main(%0/a: out ptr<local, float[LEN_A]> sys(SV_ClipDistance 0), %1/b: out ptr<local, float4[LEN_B]> sys(SV_ClipDistance 4)) -> float4 sys(SV_Position 0) {
  return zero<float4>
}
entry vertex "main" main
"#;
