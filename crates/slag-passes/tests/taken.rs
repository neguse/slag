//! Resources that other code hands to exported functions.

mod common;

use common::*;
use slag_base::Diags;
use slag_ir::*;
use slag_layout::assign;
use slag_passes::{Wishes, legalize};

/// The program after the parameters have their globals.
fn taken(text: &str) -> String {
    let (mut m, mut names) = read(text);
    let mut diags = Diags::new();
    let platform = Platform::new(Lang::Metal);
    let done = slag_passes::taken::take(&mut m, &platform, &mut names, &mut diags);
    assert!(done.is_some() && diags.is_empty());
    let problems = verify(&m, &names);
    assert!(problems.is_empty(), "{problems:#?}");
    print(&m, &names).to_string()
}

/// The program that a target gets.
fn legal(lang: Lang, text: &str) -> String {
    let (mut m, mut names) = read(text);
    let platform = newest(lang);
    let mut diags = Diags::new();
    let layouts = assign(&mut m, &platform, &names, &mut diags);
    let wishes = &Wishes::NONE;
    let made = legalize(
        m,
        &layouts,
        &platform,
        wishes,
        &mut Room::unlimited(),
        &mut names,
        &mut diags,
    );
    assert!(diags.is_empty(), "{:?}", diags.iter().next());
    let made = made.expect("nothing is reported");
    let problems = verify_target(&made, &platform, &names);
    assert!(problems.is_empty(), "{problems:#?}");
    print(&made, &names).to_string()
}

const SHADED: &str = r#"
struct Material { tint: float4, color: tex<2d, float4>, smooth: sampler }
struct Layer { base: $Material, part: float }
fn shade(%0/layer: $Layer, %1/at: float2) -> float4 export 65535 {
  %2 = field.0 %0 : $Material
  %3 = field.0 %2 : float4
  %4 = field.1 %2 : tex<2d, float4>
  %5 = field.2 %2 : sampler
  %6 = tex_sample.level %4, %5, %1, float(0.0) : float4
  %7 = mul %3, %6 : float4
  %8 = field.1 %0 : float
  %9 = splat %8 : float4
  %10 = mul %7, %9 : float4
  return %10
}
"#;

/// No target has a value with a resource in it, so a caller passes every member by itself.
#[test]
fn a_struct_becomes_a_parameter_for_each_member() {
    expect(
        &taken(SHADED),
        r#"
        struct Material { tint: float4, color: tex<2d, float4>, smooth: sampler }
        struct Layer { base: $Material, part: float }
        param @layer.base.color: tex<2d, float4> in handle
        param @layer.base.smooth: sampler in handle
        fn shade(%0/layer.base.tint: float4, %1/layer.base.color: tex<2d, float4> holds @layer.base.color, %2/layer.base.smooth: sampler holds @layer.base.smooth, %3/layer.part: float, %4/at: float2) -> float4 export 65535 {
          %5 = load @layer.base.color : tex<2d, float4>
          %6 = load @layer.base.smooth : sampler
          %7 = make %0, %5, %6 : $Material
          %8/layer = make %7, %3 : $Layer
          %9 = field.0 %8 : $Material
          %10 = field.0 %9 : float4
          %11 = field.1 %9 : tex<2d, float4>
          %12 = field.2 %9 : sampler
          %13 = tex_sample.level %11, %12, %4, float(0.0) : float4
          %14 = mul %10, %13 : float4
          %15 = field.1 %8 : float
          %16 = splat %15 : float4
          %17 = mul %14, %16 : float4
          return %17
        }
        "#,
    );
}

/// The global for a parameter exists only while somebody else calls the function.
#[test]
fn the_program_itself_calls_a_copy() {
    let text = format!(
        r#"
param @color: tex<2d, float4> in handle
param @smooth: sampler in handle
{SHADED}
fn main(%0/uv: float2 io(UV 0)) -> float4 sys(SV_Target 0) {{
  %1 = load @color : tex<2d, float4>
  %2 = load @smooth : sampler
  %3 = splat float(1.0) : float4
  %4 = make %3, %1, %2 : $Material
  %5 = make %4, float(0.5) : $Layer
  %6 = call shade(%5, %0) : float4
  return %6
}}
entry fragment "main" main
"#
    );
    expect(
        &taken(&text),
        r#"
        struct Material { tint: float4, color: tex<2d, float4>, smooth: sampler }
        struct Layer { base: $Material, part: float }
        param @color: tex<2d, float4> in handle
        param @smooth: sampler in handle
        param @layer.base.color: tex<2d, float4> in handle
        param @layer.base.smooth: sampler in handle
        fn shade#0(%0/layer.base.tint: float4, %1/layer.base.color: tex<2d, float4> holds @layer.base.color, %2/layer.base.smooth: sampler holds @layer.base.smooth, %3/layer.part: float, %4/at: float2) -> float4 export 65535 {
          %5 = load @layer.base.color : tex<2d, float4>
          %6 = load @layer.base.smooth : sampler
          %7 = make %0, %5, %6 : $Material
          %8/layer = make %7, %3 : $Layer
          %9 = field.0 %8 : $Material
          %10 = field.0 %9 : float4
          %11 = field.1 %9 : tex<2d, float4>
          %12 = field.2 %9 : sampler
          %13 = tex_sample.level %11, %12, %4, float(0.0) : float4
          %14 = mul %10, %13 : float4
          %15 = field.1 %8 : float
          %16 = splat %15 : float4
          %17 = mul %14, %16 : float4
          return %17
        }
        fn main(%0/uv: float2 io(UV 0)) -> float4 sys(SV_Target 0) {
          %1 = load @color : tex<2d, float4>
          %2 = load @smooth : sampler
          %3 = splat float(1.0) : float4
          %4 = make %3, %1, %2 : $Material
          %5 = make %4, float(0.5) : $Layer
          %6 = call shade#2(%5, %0) : float4
          return %6
        }
        fn shade#2(%0/layer: $Layer, %1/at: float2) -> float4 {
          %2 = field.0 %0 : $Material
          %3 = field.0 %2 : float4
          %4 = field.1 %2 : tex<2d, float4>
          %5 = field.2 %2 : sampler
          %6 = tex_sample.level %4, %5, %1, float(0.0) : float4
          %7 = mul %3, %6 : float4
          %8 = field.1 %0 : float
          %9 = splat %8 : float4
          %10 = mul %7, %9 : float4
          return %10
        }
        entry fragment "main" main
        "#,
    );
}

/// Two textures with samplers of their own. The first is only read, and the second is compared.
const SAMPLED: &str = r#"
fn both(%0/color: tex<2d, float4, combined>, %1/shadow: tex<2d, float, combined, depth>, %2/at: float3) -> float export 16 {
  %3 = tex_load %0, zero<int2>, int(0) : float4
  %4 = swizzle.x %3 : float
  %5 = swizzle.xy %2 : float2
  %6 = swizzle.z %2 : float
  %7 = tex_sample.zero.compare %1, %5, %6 : float
  %8 = mul %4, %7 : float
  return %8
}
"#;

#[test]
fn a_texture_brings_the_sampler_that_the_function_uses() {
    expect(
        &legal(Lang::Metal, SAMPLED),
        r#"
        param @color.texture: tex<2d, float4> in handle
        param @color.sampler: sampler in handle
        param @shadow.texture: tex<2d, float, depth> in handle
        param @shadow.sampler: sampler_cmp in handle
        fn both(%0: tex<2d, float4> holds @color.texture, %1: sampler holds @color.sampler, %2: tex<2d, float, depth> holds @shadow.texture, %3: sampler_cmp holds @shadow.sampler, %4/at: float3) -> float export 16 {
          %5 = load @color.texture : tex<2d, float4>
          %6 = tex_load %5, zero<int2>, int(0) : float4
          %7 = swizzle.x %6 : float
          %8 = swizzle.xy %4 : float2
          %9 = swizzle.z %4 : float
          %10 = load @shadow.texture : tex<2d, float, depth>
          %11 = load @shadow.sampler : sampler_cmp
          %12 = tex_sample.zero.compare %10, %11, %8, %9 : float
          %13 = mul %7, %12 : float
          return %13
        }
        "#,
    );
}

#[test]
fn a_texture_with_a_sampler_is_one_parameter_in_glsl() {
    expect(
        &legal(Lang::Glsl, SAMPLED),
        r#"
        param @color: tex<2d, float4, combined> in handle
        param @shadow: tex<2d, float, depth, combined> in handle
        fn both(%0: tex<2d, float4, combined> holds @color, %1: tex<2d, float, depth, combined> holds @shadow, %2/at: float3) -> float export 16 {
          %3 = load @color : tex<2d, float4, combined>
          %4 = tex_load %3, zero<int2>, int(0) : float4
          %5 = swizzle.x %4 : float
          %6 = swizzle.xy %2 : float2
          %7 = swizzle.z %2 : float
          %8 = load @shadow : tex<2d, float, depth, combined>
          %9 = tex_sample.zero.compare %8, %6, %7 : float
          %10 = mul %5, %9 : float
          return %10
        }
        "#,
    );
}

/// A caller has to know the types in memory, and that a truth value is a number there.
#[test]
fn a_buffer_has_the_types_that_lie_in_memory() {
    let text = r#"
struct Light { color: float3, on: bool }
fn first(%0/lights: structured<$Light, ro, target>, %1/i: uint) -> float3 export 65535 {
  %2 = buf_ptr %0, %1 : ptr<storage, $Light>
  %3 = load %2 : $Light
  %4 = field.0 %3 : float3
  %5 = field.1 %3 : bool
  %6 = select %5, %4, zero<float3> : float3
  return %6
}
"#;
    expect(
        &legal(Lang::Metal, text),
        r#"
        struct Light [c size 16 align 4 differs] { color: float3 @0, on: uint8_t @12 }
        param @lights: structured<$Light, ro, c> in handle
        fn first(%0: structured<$Light, ro, c> holds @lights, %1/i: uint) -> float3 export 65535 {
          %2 = load @lights : structured<$Light, ro, c>
          %3 = buf_ptr %2, %1 : ptr<storage, $Light>
          %4 = field_ptr.0 %3 : ptr<storage, float3>
          %5 = load %4 : float3
          %6 = field_ptr.1 %3 : ptr<storage, uint8_t>
          %7 = load %6 : uint8_t
          %8 = cast %7 : bool
          %9 = select %8, %5, zero<float3> : float3
          return %9
        }
        "#,
    );
}

/// Metal has no buffers that count, so a caller passes the number behind the elements.
#[test]
fn a_counter_is_one_more_parameter() {
    let text = r#"
fn keep(%0/found: structured<float2, append, target>, %1/at: float2) -> void export 65535 {
  %2 = buf_count.1 %0 : uint
  %3 = buf_ptr %0, %2 : ptr<storage, float2>
  store %3, %1
  return
}
"#;
    expect(
        &legal(Lang::Metal, text),
        r#"
        param @found_elements: structured<float2, rw, c> in handle
        param @found_counter: structured<uint, rw, scalar> in handle
        fn keep(%0: structured<float2, rw, c> holds @found_elements, %1: structured<uint, rw, scalar> holds @found_counter, %2/at: float2) -> void export 65535 {
          %3 = load @found_counter : structured<uint, rw, scalar>
          %4 = buf_ptr %3, uint(0) : ptr<storage, uint>
          %5 = atomic.add.device %4, uint(1) : uint
          %6 = load @found_elements : structured<float2, rw, c>
          %7 = buf_ptr %6, %5 : ptr<storage, float2>
          store %7, %2
          return
        }
        "#,
    );
}

/// A block of nothing but resources has no memory that a caller could pass.
#[test]
fn a_block_without_data_is_no_parameter() {
    let text = r#"
struct Empty { }
struct Set { map: tex<2d, float4>, rest: $Empty }
fn peek(%0/set: block<$Set>, %1/at: int2) -> float4 export 65535 {
  %2 = const_ptr %0 : ptr<uniform, $Set>
  %3 = field_ptr.0 %2 : ptr<uniform, tex<2d, float4>>
  %4 = load %3 : tex<2d, float4>
  %5 = tex_load %4, %1, int(0) : float4
  return %5
}
"#;
    expect(
        &legal(Lang::Metal, text),
        r#"
        param @set.map: tex<2d, float4> in handle
        fn peek(%0: tex<2d, float4> holds @set.map, %1/at: int2) -> float4 export 65535 {
          %2 = load @set.map : tex<2d, float4>
          %3 = tex_load %2, %1, int(0) : float4
          return %3
        }
        "#,
    );
}
