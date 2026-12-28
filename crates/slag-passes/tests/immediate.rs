//! Push constants of WGSL, where the language allows no arrays.

mod common;

use common::*;
use slag_base::Diags;
use slag_ir::*;
use slag_passes::*;

fn settled(text: &str) -> (String, Vec<String>) {
    let (mut m, mut names) = read(text);
    let platform = Platform::new(Lang::Wgsl);
    let mut diags = Diags::new();
    let layouts = slag_layout::assign(&mut m, &platform, &names, &mut diags);
    let shrunk = resources::split_resources(
        &mut m,
        &platform,
        &mut Room::unlimited(),
        &mut names,
        &mut diags,
        &layouts,
    )
    .unwrap();
    memory::legalize_memory(
        &mut m,
        &Platform::new(Lang::Wgsl),
        &layouts,
        &shrunk,
        &mut Room::unlimited(),
        &mut names,
        &mut diags,
    )
    .unwrap();
    immediate::settle(&mut m, &mut names, &mut diags);
    let (mut t, funcs) = split(&mut m);
    for (_, f) in funcs.iter_mut() {
        clean(&mut f.body, &mut t);
    }
    let order = calls::callees_first(&m, &names, &mut diags).unwrap();
    let m: Module<Mono> = compact::compact(&m, &order);
    let text = print(&m, &names).to_string();
    let problems = verify(&m, &names);
    assert!(problems.is_empty(), "{problems:#?}\n{text}");
    (text, diags.iter().map(|d| d.message.to_string()).collect())
}

fn check(text: &str, expected: &str) {
    let (text, said) = settled(text);
    assert!(said.is_empty(), "{said:?}");
    expect(&text, expected);
}

#[test]
fn an_element_with_a_constant_index_is_a_field() {
    check(
        r#"
struct Light { color: float3, power: float }
struct Push { scale: float, lights: $Light[2] }
param @push: cbuffer<$Push, target> in handle note(push)
fn main() -> float {
  %0 = load @push : cbuffer<$Push, target>
  %1 = const_ptr %0 : ptr<uniform, $Push>
  %2 = field_ptr.1 %1 : ptr<uniform, $Light[2]>
  %3 = elem_ptr %2, uint(1) : ptr<uniform, $Light>
  %4 = field_ptr.1 %3 : ptr<uniform, float>
  %5 = load %4 : float
  return %5
}
entry fragment "main" main
"#,
        r#"
        struct Push [std430 size 48 align 16] { scale: float @0, lights: $Elements @16 }
        struct Elements [std430 size 32 align 16] { e0: $Light @0, e1: $Light @16 }
        struct Light [std430 size 16 align 16] { color: float3 @0, power: float @12 }
        param @push: cbuffer<$Push, std430> in handle bind(push 0 0)
        fn main() -> float {
          %0 = load @push : cbuffer<$Push, std430>
          %1 = const_ptr %0 : ptr<uniform, $Push>
          %2 = field_ptr.1 %1 : ptr<uniform, $Elements>
          %3 = field_ptr.1 %2 : ptr<uniform, $Light>
          %4 = field_ptr.1 %3 : ptr<uniform, float>
          %5 = load %4 : float
          return %5
        }
        entry fragment "main" main
"#,
    );
}

#[test]
fn all_elements_are_read_where_only_the_shader_knows_the_index() {
    check(
        r#"
struct Push { count: uint, sizes: float[3] }
param @push: cbuffer<$Push, target> in handle note(push)
fn main(%0/i: uint) -> float {
  %1 = load @push : cbuffer<$Push, target>
  %2 = const_ptr %1 : ptr<uniform, $Push>
  %3 = field_ptr.1 %2 : ptr<uniform, float[3]>
  %4 = elem_ptr %3, %0 : ptr<uniform, float>
  %5 = load %4 : float
  return %5
}
entry fragment "main" main
"#,
        r#"
        struct Push [std430 size 16 align 4] { count: uint @0, sizes: $Elements @4 }
        struct Elements [std430 size 12 align 4] { e0: float @0, e1: float @4, e2: float @8 }
        param @push: cbuffer<$Push, std430> in handle bind(push 0 0)
        fn main(%0/i: uint) -> float {
          %1 = load @push : cbuffer<$Push, std430>
          %2 = const_ptr %1 : ptr<uniform, $Push>
          %3 = field_ptr.1 %2 : ptr<uniform, $Elements>
          %4 = field_ptr.0 %3 : ptr<uniform, float>
          %5 = field_ptr.1 %3 : ptr<uniform, float>
          %6 = field_ptr.2 %3 : ptr<uniform, float>
          %7 = load %4 : float
          %8 = load %5 : float
          %9 = load %6 : float
          %10 = make %7, %8, %9 : float[3]
          %11 = elem %10, %0 : float
          return %11
        }
        entry fragment "main" main
"#,
    );
}

#[test]
fn a_matrix_keeps_its_lines() {
    check(
        r#"
struct Push { view: float4x4, turn: float3x2c, on: bool2x2 }
param @push: cbuffer<$Push, target> in handle note(push)
fn main(%0/i: uint) -> float {
  %1 = load @push : cbuffer<$Push, target>
  %2 = const_ptr %1 : ptr<uniform, $Push>
  %3 = field_ptr.0 %2 : ptr<uniform, float4x4>
  %4 = elem_ptr %3, %0 : ptr<uniform, float4>
  %5 = elem_ptr %4, uint(2) : ptr<uniform, float>
  %6 = load %5 : float
  %7 = field_ptr.1 %2 : ptr<uniform, float3x2c>
  %8 = load %7 : float3x2c
  %9 = elem %8, %0 : float2
  %10 = elem %9, uint(1) : float
  %11 = add %6, %10 : float
  return %11
}
entry fragment "main" main
"#,
        r#"
        struct Push [std430 size 112 align 16 differs] { view: float4x4 @0, turn: float2x3 @64, on: $Elements @96 }
        struct Elements [std430 size 16 align 8] { e0: uint2 @0, e1: uint2 @8 }
        param @push: cbuffer<$Push, std430> in handle bind(push 0 0)
        fn main(%0/i: uint) -> float {
          %1 = load @push : cbuffer<$Push, std430>
          %2 = const_ptr %1 : ptr<uniform, $Push>
          %3 = field_ptr.0 %2 : ptr<uniform, float4x4>
          %4 = elem_ptr %3, %0 : ptr<uniform, float4>
          %5 = elem_ptr %4, uint(2) : ptr<uniform, float>
          %6 = load %5 : float
          %7 = field_ptr.1 %2 : ptr<uniform, float2x3>
          %8 = elem_ptr %7, uint(1) : ptr<uniform, float3>
          %9 = elem_ptr %8, %0 : ptr<uniform, float>
          %10 = load %9 : float
          %11 = add %6, %10 : float
          return %11
        }
        entry fragment "main" main
"#,
    );
}

#[test]
fn other_blocks_keep_their_arrays() {
    check(
        r#"
param @push: cbuffer<float4, target> in handle note(push)
param @block: cbuffer<float4[2], target> in handle
fn main(%0/i: uint) -> float4 {
  %1 = load @push : cbuffer<float4, target>
  %2 = const_ptr %1 : ptr<uniform, float4>
  %3 = load %2 : float4
  %4 = load @block : cbuffer<float4[2], target>
  %5 = const_ptr %4 : ptr<uniform, float4[2]>
  %6 = elem_ptr %5, %0 : ptr<uniform, float4>
  %7 = load %6 : float4
  %8 = add %3, %7 : float4
  return %8
}
entry fragment "main" main
"#,
        r#"
        param @push: cbuffer<float4, std430> in handle bind(push 0 0)
        param @block: cbuffer<float4[2 by 16], std140> in handle bind(descriptor 0 0)
        fn main(%0/i: uint) -> float4 {
          %1 = load @push : cbuffer<float4, std430>
          %2 = const_ptr %1 : ptr<uniform, float4>
          %3 = load %2 : float4
          %4 = load @block : cbuffer<float4[2 by 16], std140>
          %5 = const_ptr %4 : ptr<uniform, float4[2 by 16]>
          %6 = elem_ptr %5, %0 : ptr<uniform, float4>
          %7 = load %6 : float4
          %8 = add %3, %7 : float4
          return %8
        }
        entry fragment "main" main
"#,
    );
}

#[test]
fn a_block_that_no_device_has_room_for_is_refused() {
    let text = |n: u32| {
        format!(
            "
param @push: cbuffer<uint[{n}], target> in handle note(push)
fn main(%0/i: uint) -> uint {{
  %1 = load @push : cbuffer<uint[{n}], target>
  %2 = const_ptr %1 : ptr<uniform, uint[{n}]>
  %3 = elem_ptr %2, %0 : ptr<uniform, uint>
  %4 = load %3 : uint
  return %4
}}
entry fragment \"main\" main
"
        )
    };
    let refused =
        "slag does not support push constants with more than 1024 elements in arrays for wgsl yet";
    assert_eq!(settled(&text(1024)).1, Vec::<String>::new());
    assert_eq!(settled(&text(1025)).1, [refused]);
}
