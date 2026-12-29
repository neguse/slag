//! Textures that carry their own samplers, for targets that have no such type.

mod common;

use common::*;
use slag_base::{Diags, Severity};
use slag_ir::*;
use slag_passes::*;

/// The parameters of the program that a target gets, or the mistakes.
fn params(lang: Lang, text: &str) -> Result<String, String> {
    let (mut m, mut names) = read(text);
    let mut diags = Diags::new();
    let platform = older(lang);
    let layouts = slag_layout::assign(&mut m, &platform, &names, &mut diags);
    let done = legalize(
        m,
        &layouts,
        &platform,
        &Wishes::NONE,
        &mut Room::unlimited(),
        &mut names,
        &mut diags,
    );
    let mistakes = diags.iter().filter(|d| d.severity == Severity::Error);
    let mistakes: String = mistakes
        .map(|d| format!("{}: {}\n", d.code, d.message))
        .collect();
    let Some(m) = done else {
        return Err(mistakes);
    };
    let text = print(&m, &names);
    let params = text.lines().filter(|l| l.starts_with("param "));
    Ok(params.map(|l| format!("{l}\n")).collect())
}

const SHADER: &str = r#"
struct Layer { color: tex<2d, float4, combined>, mask: tex<2d, float4> }
struct Material { layers: $Layer[2], shadow: tex<2d, float, combined, depth> }
param @maps: tex<2d, float4, combined>[2] in handle
param @material: block<$Material> in handle
fn read(%0/map: tex<2d, float4, combined>, %1/uv: float2) -> float4 {
  %2 = tex_sample.level %0, %1, float(0) : float4
  return %2
}
fn main(%0/uv: float2 io(UV 0), %1/i: uint io(I 0)) -> float4 sys(SV_Target 0) {
  %2 = elem_ptr @maps, %1 : ptr<handle, tex<2d, float4, combined>>
  %3 = load %2 : tex<2d, float4, combined>
  %4 = call read(%3, %0) : float4
  %5 = load @material : block<$Material>
  %6 = const_ptr %5 : ptr<uniform, $Material>
  %7 = field_ptr.0 %6 : ptr<uniform, $Layer[2]>
  %8 = elem_ptr %7, %1 : ptr<uniform, $Layer>
  %9 = field_ptr.0 %8 : ptr<uniform, tex<2d, float4, combined>>
  %10 = load %9 : tex<2d, float4, combined>
  %11 = tex_sample %10, %0 : float4
  %12 = add %4, %11 : float4
  %13 = field_ptr.1 %6 : ptr<uniform, tex<2d, float, combined, depth>>
  %14 = load %13 : tex<2d, float, combined, depth>
  %15 = tex_sample.compare %14, %0, float(0.5) : float
  %16 = splat %15 : float4
  %17 = add %12, %16 : float4
  return %17
}
entry fragment "main" main
"#;

#[test]
fn the_texture_and_the_sampler_get_their_own_bindings() {
    expect(
        &params(Lang::Hlsl, SHADER).unwrap(),
        r#"
        param @maps.texture: tex<2d, float4>[2] in handle bind(t 0 0)
        param @maps.sampler: sampler[2] in handle bind(s 0 0)
        param @material.layers.color.texture: tex<2d, float4>[2] in handle bind(t 1 0)
        param @material.layers.color.sampler: sampler[2] in handle bind(s 1 0)
        param @material.shadow.texture: tex<2d, float, depth> in handle bind(t 1 4)
        param @material.shadow.sampler: sampler_cmp in handle bind(s 1 2)
        "#,
    );
    expect(
        &params(Lang::Wgsl, SHADER).unwrap(),
        r#"
        param @maps.texture: tex<2d, float4>[2] in handle bind(descriptor 0 0)
        param @maps.sampler: sampler[2] in handle bind(descriptor 0 1)
        param @material.layers.color.texture: tex<2d, float4>[2] in handle bind(descriptor 1 0)
        param @material.layers.color.sampler: sampler[2] in handle bind(descriptor 1 1)
        param @material.shadow.texture: tex<2d, float, depth> in handle bind(descriptor 1 3)
        param @material.shadow.sampler: sampler_cmp in handle bind(descriptor 1 4)
        "#,
    );
    // The parameter block is a struct in a buffer, where the sampler follows the texture.
    expect(
        &params(Lang::Metal, SHADER).unwrap(),
        r#"
        param @maps.texture: tex<2d, float4>[2] in handle bind(texture 0 0)
        param @maps.sampler: sampler[2] in handle bind(sampler 0 0)
        param @material.layers..color.texture: tex<2d, float4>[2 by 24] in handle bind(buffer 0 0) bind(buffer 1 0)
        param @material.layers..color.sampler: sampler[2 by 24] in handle bind(buffer 0 0) bind(buffer 1 8)
        param @material.shadow.texture: tex<2d, float, depth> in handle bind(buffer 0 0) bind(buffer 1 48)
        param @material.shadow.sampler: sampler_cmp in handle bind(buffer 0 0) bind(buffer 1 56)
        "#,
    );
}

#[test]
fn a_sampler_has_one_type_in_an_entry_point() {
    let shader = |compared: &str| {
        format!(
            r#"
param @map: tex<2d, float, combined, depth> in handle
fn plain(%0/uv: float2 io(UV 0)) -> float sys(SV_Target 0) {{
  %1 = load @map : tex<2d, float, combined, depth>
  %2 = tex_sample %1, %0 : float
  return %2
}}
fn compared(%0/uv: float2 io(UV 0)) -> float sys(SV_Target 0) {{
  %1 = load @map : tex<2d, float, combined, depth>
  %2 = tex_sample.compare %1, %0, float(0.5) : float
{compared}
}}
entry fragment "plain" plain
entry fragment "compared" compared
"#
        )
    };
    expect(
        &params(Lang::Wgsl, &shader("  return %2")).unwrap(),
        r#"
        param @map.texture: tex<2d, float, depth> in handle bind(descriptor 0 0)
        param @map.sampler#1: sampler in handle bind(descriptor 0 1)
        param @map.sampler#2: sampler_cmp in handle bind(descriptor 0 1)
        "#,
    );
    let both = "  %3 = tex_sample %1, %0 : float\n  %4 = add %2, %3 : float\n  return %4";
    assert_eq!(
        params(Lang::Wgsl, &shader(both)).unwrap_err(),
        "S0001: slag does not support a texture with its own sampler that is read both with and without a comparison yet\n"
    );
}

/// The texture has both kinds of samplers as fields, but the program gave it only one.
#[test]
fn a_texture_knows_which_sampler_it_was_given() {
    let text = "
param @t: tex<2d, float> in handle
param @s: sampler in handle
fn main(%0/uv: float2 io(UV 0)) -> float sys(SV_Target 0) {
  %1 = load @t : tex<2d, float>
  %2 = load @s : sampler
  %3 = tex_combine %1, %2 : tex<2d, float, combined>
  %4 = tex_sample.compare.zero %3, %0, float(0.5) : float
  return %4
}
entry fragment \"main\" main
";
    // These have one type for both kinds.
    for lang in [Lang::Spirv, Lang::Metal] {
        assert!(params(lang, text).is_ok());
    }
    for lang in [Lang::Glsl, Lang::Hlsl, Lang::Wgsl, Lang::Dxil] {
        let what = "S0001: slag does not support comparing with an ordinary sampler in";
        let why = format!("{what} {} yet\n", lang.title());
        assert_eq!(params(lang, text).unwrap_err(), why);
    }
}

/// The text counts its arguments, so what is one more argument than the program has written gets a number of its own.
#[test]
fn code_of_the_target_gets_a_texture_and_a_sampler() {
    let text = r#"
param @map: tex<2d, float4, combined> in handle
fn main(%0/uv: float2 io(UV 0)) -> float4 sys(SV_Target 0) {
  %1 = load @map : tex<2d, float4, combined>
  %2 = native "vv+v read\n$0.Sample($1, $2, $[0])" %1, %0, float(3) : float4
  return %2
}
entry fragment "main" main
"#;
    let (m, mut names) = read(text);
    let texts = [Lang::Hlsl, Lang::Glsl].map(|lang| {
        let mut m = m.clone();
        let mut diags = Diags::new();
        let platform = older(lang);
        let layouts = slag_layout::assign(&mut m, &platform, &names, &mut diags);
        let m = legalize(
            m,
            &layouts,
            &platform,
            &Wishes::NONE,
            &mut Room::unlimited(),
            &mut names,
            &mut diags,
        );
        let text = print(&m.unwrap(), &names);
        let native = text.lines().find(|l| l.contains("native ")).unwrap();
        native.split_once(" = ").unwrap().1.to_owned()
    });
    assert!(
        texts[0].starts_with(r#"native "vvv+v read\n$0.Sample($1, $2, $[0])""#),
        "{}",
        texts[0]
    );
    assert!(
        texts[1].starts_with(r#"native "vv+v read\n"#),
        "{}",
        texts[1]
    );
}
