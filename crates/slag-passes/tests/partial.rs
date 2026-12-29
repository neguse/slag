//! Writes of only some components of a texel.

mod common;

use common::*;
use slag_ir::*;
use slag_passes::partial;

fn check(lang: Lang, text: &str, expected: &str) {
    let (mut m, names) = read(text);
    partial::settle(&mut m, &Platform::new(lang));
    let problems = verify(&m, &names);
    let text = print(&m, &names).to_string();
    assert!(problems.is_empty(), "{problems:#?}\n{text}");
    expect(&text, expected);
}

/// `image[p].y = 2` for a texture that may have an alpha.
const ONE: &str = "
param @image: tex<2d, float3, rw> in handle
fn f(%0/p: uint2) -> void {
  %1 = load @image : tex<2d, float3, rw>
  %2 = tex_load %1, %0 : float3
  %3 = with_elem %2, int(1), float(2.0) : float3
  tex_store!2 %1, %0, %3
  return
}
";

#[test]
fn components_that_the_type_lacks_stay() {
    for lang in [Lang::Metal, Lang::Spirv, Lang::Glsl, Lang::Wgsl] {
        check(
            lang,
            ONE,
            "
param @image: tex<2d, float3, rw> in handle
fn f(%0/p: uint2) -> void {
  %1 = load @image : tex<2d, float3, rw>
  %2 = tex_load %1, %0 : float4
  %3 = swizzle.xyz %2 : float3
  %4 = with_elem %3, int(1), float(2.0) : float3
  %5 = swizzle.w %2 : float
  %6 = make %4, %5 : float4
  tex_store %1, %0, %6
  return
}
",
        );
    }
}

/// What happens to the rest depends on the target in whose place it runs.
#[test]
fn the_interpreter_is_told_about_the_rest() {
    check(Lang::Interp, ONE, ONE);
}

#[test]
fn direct3d_only_reads_what_the_type_says() {
    for lang in [Lang::Hlsl, Lang::Dxil] {
        check(lang, ONE, &ONE.replace("tex_store!2", "tex_store"));
    }
}

/// `image[p][i] = x`, where nobody knows whether there is such a component.
#[test]
fn a_component_that_does_not_exist_is_not_written() {
    let text = "
param @image: tex<2d, float2, rw> in handle
fn f(%0/p: uint2, %1/i: int, %2/x: float) -> void {
  %3 = load @image : tex<2d, float2, rw>
  %4 = tex_load %3, %0 : float2
  %5 = with_elem %4, %1, %2 : float2
  tex_store!2 %3, %0, %5
  return
}
";
    check(
        Lang::Metal,
        text,
        "
param @image: tex<2d, float2, rw> in handle
fn f(%0/p: uint2, %1/i: int, %2/x: float) -> void {
  %3 = load @image : tex<2d, float2, rw>
  %4 = tex_load %3, %0 : float4
  %5 = swizzle.xy %4 : float2
  %6 = splat %1 : int2
  %7 = eq %6, const<int2>{int(0), int(1)} : bool2
  %8 = splat %2 : float2
  %9 = select %7, %8, %5 : float2
  %10 = swizzle.zw %4 : float2
  %11 = make %9, %10 : float4
  tex_store %3, %0, %11
  return
}
",
    );
    check(
        Lang::Hlsl,
        text,
        "
param @image: tex<2d, float2, rw> in handle
fn f(%0/p: uint2, %1/i: int, %2/x: float) -> void {
  %3 = load @image : tex<2d, float2, rw>
  %4 = tex_load %3, %0 : float2
  %5 = splat %1 : int2
  %6 = eq %5, const<int2>{int(0), int(1)} : bool2
  %7 = splat %2 : float2
  %8 = select %6, %7, %4 : float2
  tex_store %3, %0, %8
  return
}
",
    );
}

/// `image[p].zx[i] = x`: what replaces two components is itself made of them.
#[test]
fn a_component_of_some_components_is_looked_for_among_them() {
    let text = "
param @image: tex<2d, float4, rw> in handle
fn f(%0/p: uint2, %1/i: uint, %2/x: float) -> void {
  %3 = load @image : tex<2d, float4, rw>
  %4 = tex_load %3, %0 : float4
  %5 = swizzle.zx %4 : float2
  %6 = with_elem %5, %1, %2 : float2
  %7 = with_swizzle.zx %4, %6 : float4
  tex_store!2 %3, %0, %7
  return
}
";
    check(
        Lang::Metal,
        text,
        "
param @image: tex<2d, float4, rw> in handle
fn f(%0/p: uint2, %1/i: uint, %2/x: float) -> void {
  %3 = load @image : tex<2d, float4, rw>
  %4 = tex_load %3, %0 : float4
  %5 = swizzle.zx %4 : float2
  %6 = splat %1 : uint2
  %7 = eq %6, const<uint2>{uint(0), uint(1)} : bool2
  %8 = splat %2 : float2
  %9 = select %7, %8, %5 : float2
  %10 = with_swizzle.zx %4, %9 : float4
  tex_store %3, %0, %10
  return
}
",
    );
}

/// A number is all of its texel, and what the source writes as a whole gets zeros.
#[test]
fn whole_texels_are_written_as_before() {
    let text = "
param @image: tex<2d, float, rw> in handle
param @three: tex<2d, float3, rw> in handle
fn f(%0/p: uint2) -> void {
  %1 = load @image : tex<2d, float, rw>
  tex_store!2 %1, %0, float(1.0)
  %2 = load @three : tex<2d, float3, rw>
  tex_store %2, %0, zero<float3>
  return
}
";
    check(Lang::Metal, text, &text.replace("tex_store!2", "tex_store"));
}
