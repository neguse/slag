//! Resources whose type stands only where a program uses them.

mod common;

use common::*;
use slag_base::Diags;
use slag_ir::*;
use slag_passes::untyped;

const SHADER: &str = r#"
param @all: untyped[] in handle
param @filters: untyped_sampler in handle
param @unused: untyped in handle
fn main(%0/i: uint) -> float4 {
  %1 = elem_ptr @all, %0 : ptr<handle, untyped>
  %2 = load %1 : untyped
  %3 = resource_as %2 : tex<2d, float4>
  %4 = load @filters : untyped_sampler
  %5 = resource_as %4 : sampler
  %6 = tex_sample.level %3, %5, const<float2>{float(0), float(0)}, float(0) : float4
  %7 = resource_as %2 : bytes<ro>
  %8 = byte_load %7, uint(0) : float4
  %9 = resource_as %2 : tex<2d, float4>
  %10 = tex_sample.level %9, %5, const<float2>{float(0), float(0)}, float(0) : float4
  %11 = add %6, %8 : float4
  %12 = add %11, %10 : float4
  return %12
}
"#;

#[test]
fn each_type_gets_a_field_at_the_place_of_the_resource() {
    let (mut m, names) = read(SHADER);
    let mut diags = Diags::new();
    untyped::settle(&mut m, Lang::Spirv, &mut diags);
    assert!(diags.is_empty());
    expect(
        &print(&m, &names),
        r#"
        struct _#0 { _: tex<2d, float4>, _: bytes<ro> }
        struct _#1 { _: sampler }
        param @all: $_#0[] in handle
        param @filters: $_#1 in handle
        param @unused: $_#0 in handle
        fn main(%0/i: uint) -> float4 {
          %1 = elem_ptr @all, %0 : ptr<handle, $_#0>
          %2 = load %1 : $_#0
          %3 = field.0 %2 : tex<2d, float4>
          %4 = load @filters : $_#1
          %5 = field.0 %4 : sampler
          %6 = tex_sample.level %3, %5, const<float2>{float(0.0), float(0.0)}, float(0.0) : float4
          %7 = field.1 %2 : bytes<ro>
          %8 = byte_load %7, uint(0) : float4
          %9 = field.0 %2 : tex<2d, float4>
          %10 = tex_sample.level %9, %5, const<float2>{float(0.0), float(0.0)}, float(0.0) : float4
          %11 = add %6, %8 : float4
          %12 = add %11, %10 : float4
          return %12
        }
        "#,
    );
}

#[test]
fn a_target_with_one_type_for_each_place_refuses_them() {
    let (mut m, _) = read(SHADER);
    let mut diags = Diags::new();
    untyped::settle(&mut m, Lang::Metal, &mut diags);
    let told: Vec<&str> = diags.iter().map(|d| d.message.as_str()).collect();
    assert_eq!(told.len(), 4);
    assert!(told[0].contains("Metal"), "{}", told[0]);
}
