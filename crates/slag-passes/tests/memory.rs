//! Buffers hold bytes, and code moves scalars and vectors.

mod common;

use common::*;
use slag_base::Diags;
use slag_ir::*;
use slag_passes::*;

fn stored(platform: Platform, text: &str) -> String {
    let (mut m, mut names) = read(text);
    let mut diags = Diags::new();
    let layouts = slag_layout::assign(&mut m, &platform, &names, &mut diags);
    let shrunk =
        resources::split_resources(&mut m, &platform, &mut names, &mut diags, &layouts).unwrap();
    let done = memory::legalize_memory(&mut m, &layouts, &shrunk, &mut diags);
    let problems: Vec<_> = diags.iter().map(|d| d.message.to_string()).collect();
    assert!(done.is_some(), "{problems:?}");
    let (mut t, funcs) = split(&mut m);
    for (_, f) in funcs.iter_mut() {
        clean(&mut f.body, &mut t);
    }
    let order = calls::callees_first(&m, &names, &mut diags).unwrap();
    let m: Module<Mono> = compact::compact(&m, &order);
    let text = print(&m, &names).to_string();
    let problems = verify(&m, &names);
    assert!(problems.is_empty(), "{problems:#?}\n{text}");
    text
}

fn check(lang: Lang, text: &str, expected: &str) {
    expect(&stored(Platform::new(lang), text), expected);
}

#[test]
fn only_the_used_field_is_loaded() {
    check(
        Lang::Spirv,
        r#"
struct Inner { on: bool, m: float3x4, v: float3 }
struct Item { a: float, b: $Inner[4], c: float2 }
param @list: structured<$Item, rw> in handle
param @k: cbuffer<$Item, target> in handle
fn main(%0/i: uint) -> float3 {
  %1 = load @list : structured<$Item, rw>
  %2 = buf_ptr %1, %0 : ptr<storage, $Item>
  %3 = load %2 : $Item
  %4 = field.1 %3 : $Inner[4]
  %5 = elem %4, uint(2) : $Inner
  %6 = field.2 %5 : float3
  %7 = load @k : cbuffer<$Item, target>
  %8 = const_ptr %7 : ptr<uniform, $Item>
  %9 = load %8 : $Item
  %10 = field.1 %9 : $Inner[4]
  %11 = elem %10, %0 : $Inner
  %12 = field.2 %11 : float3
  %13 = field.0 %11 : bool
  %14 = select %13, %6, %12 : float3
  return %14
}
"#,
        r#"
        struct Item#0 [std430 size 352 align 16] { a: float @0, b: $Inner#1[4 by 80] @16, c: float2 @336 }
        struct Inner#1 [std430 size 80 align 16] { on: uint @0, m: float4[3 by 16] @16, v: float3 @64 }
        struct Item#2 [std140 size 352 align 16] { a: float @0, b: $Inner#3[4 by 80] @16, c: float2 @336 }
        struct Inner#3 [std140 size 80 align 16] { on: uint @0, m: float4[3 by 16] @16, v: float3 @64 }
        param @list: structured<$Item#0, rw, std430> in handle bind(descriptor 0 0)
        param @k: cbuffer<$Item#2, std140> in handle bind(descriptor 0 1)
        fn main(%0/i: uint) -> float3 {
          %1 = load @list : structured<$Item#0, rw, std430>
          %2 = buf_ptr %1, %0 : ptr<storage, $Item#0>
          %3 = field_ptr.1 %2 : ptr<storage, $Inner#1[4 by 80]>
          %4 = elem_ptr %3, uint(2) : ptr<storage, $Inner#1>
          %5 = field_ptr.2 %4 : ptr<storage, float3>
          %6 = load %5 : float3
          %7 = load @k : cbuffer<$Item#2, std140>
          %8 = const_ptr %7 : ptr<uniform, $Item#2>
          %9 = field_ptr.1 %8 : ptr<uniform, $Inner#3[4 by 80]>
          %10 = elem_ptr %9, %0 : ptr<uniform, $Inner#3>
          %11 = field_ptr.0 %10 : ptr<uniform, uint>
          %12 = load %11 : uint
          %13 = cast %12 : bool
          %14 = field_ptr.2 %10 : ptr<uniform, float3>
          %15 = load %14 : float3
          %16 = select %13, %6, %15 : float3
          return %16
        }
        "#,
    );
}

#[test]
fn matrices_are_stored_by_their_order() {
    check(
        Lang::Spirv,
        r#"
struct Item { r: float2x3, c: float2x3c }
param @list: structured<$Item, rw> in handle
fn main(%0/i: uint, %1/m: float2x3, %2/v: float3) -> void {
  %3 = load @list : structured<$Item, rw>
  %4 = buf_ptr %3, %0 : ptr<storage, $Item>
  %5 = field_ptr.0 %4 : ptr<storage, float2x3>
  store %5, %1
  %6 = field_ptr.1 %4 : ptr<storage, float2x3c>
  %7 = cast %1 : float2x3c
  store %6, %7
  %8 = elem_ptr %5, %0 : ptr<storage, float3>
  store %8, %2
  %9 = elem_ptr %6, %0 : ptr<storage, float3>
  store %9, %2
  return
}
"#,
        r#"
        struct Item [std430 size 64 align 16] { r: float3[2 by 16] @0, c: float2[3 by 8] @32 }
        param @list: structured<$Item, rw, std430> in handle bind(descriptor 0 0)
        fn main(%0/i: uint, %1/m: float2x3, %2/v: float3) -> void {
          %3 = load @list : structured<$Item, rw, std430>
          %4 = buf_ptr %3, %0 : ptr<storage, $Item>
          %5 = field_ptr.0 %4 : ptr<storage, float3[2 by 16]>
          %6 = elem %1, uint(0) : float3
          %7 = elem_ptr %5, uint(0) : ptr<storage, float3>
          store %7, %6
          %8 = elem %1, uint(1) : float3
          %9 = elem_ptr %5, uint(1) : ptr<storage, float3>
          store %9, %8
          %10 = field_ptr.1 %4 : ptr<storage, float2[3 by 8]>
          %11 = cast %1 : float2x3c
          %12 = transpose %11 : float3x2
          %13 = elem %12, uint(0) : float2
          %14 = elem_ptr %10, uint(0) : ptr<storage, float2>
          store %14, %13
          %15 = elem %12, uint(1) : float2
          %16 = elem_ptr %10, uint(1) : ptr<storage, float2>
          store %16, %15
          %17 = elem %12, uint(2) : float2
          %18 = elem_ptr %10, uint(2) : ptr<storage, float2>
          store %18, %17
          %19 = elem_ptr %5, %0 : ptr<storage, float3>
          store %19, %2
          %20 = swizzle.x %2 : float
          %21 = elem_ptr %10, uint(0) : ptr<storage, float2>
          %22 = elem_ptr %21, %0 : ptr<storage, float>
          store %22, %20
          %23 = swizzle.y %2 : float
          %24 = elem_ptr %10, uint(1) : ptr<storage, float2>
          %25 = elem_ptr %24, %0 : ptr<storage, float>
          store %25, %23
          %26 = swizzle.z %2 : float
          %27 = elem_ptr %10, uint(2) : ptr<storage, float2>
          %28 = elem_ptr %27, %0 : ptr<storage, float>
          store %28, %26
          return
        }
        "#,
    );
}

#[test]
fn the_distance_between_elements_is_a_constant_of_the_target() {
    let text = r#"
struct Item { on: bool, v: float3 }
param @items: structured<$Item, rw> in handle
param @points: structured<float3, ro> in handle
fn main() -> uint2 {
  %1 = load @items : structured<$Item, rw>
  %2 = buf_stride %1 : uint
  %3 = load @points : structured<float3, ro>
  %4 = buf_stride %3 : uint
  %5 = make %2, %4 : uint2
  return %5
}
"#;
    let given = |lang, storage_rules| {
        let platform = Platform {
            storage_rules,
            ..Platform::new(lang)
        };
        let text = stored(platform, text);
        let at = text.find("return const<uint2>").expect("it is a constant");
        text[at..].lines().next().unwrap().to_string()
    };
    let is =
        |items: u32, points: u32| format!("return const<uint2>{{uint({items}), uint({points})}}");
    assert_eq!(given(Lang::Spirv, None), is(32, 16));
    assert_eq!(given(Lang::Wgsl, None), is(32, 16));
    // Vectors are packed there.
    assert_eq!(given(Lang::Metal, None), is(16, 12));
    assert_eq!(given(Lang::Hlsl, None), is(16, 12));
    assert_eq!(given(Lang::Spirv, Some(Rules::Scalar)), is(16, 12));
}

#[test]
fn a_buffer_names_the_rules_of_its_layout() {
    let text = r#"
struct Item { a: uint, v: float3 }
param @points: structured<float3, rw> in handle
param @raw: bytes<rw> in handle
fn main(%0/i: uint) -> void {
  %1 = load @points : structured<float3, rw>
  %2 = buf_ptr %1, %0 : ptr<storage, float3>
  %3 = load %2 : float3
  %4 = make %0, %3 : $Item
  %5 = load @raw : bytes<rw>
  byte_store %5, uint(0), %4
  return
}
"#;
    let given = |storage_rules| {
        let platform = Platform {
            storage_rules,
            ..Platform::new(Lang::Spirv)
        };
        stored(platform, text)
    };
    let usual = given(None);
    assert!(usual.contains("structured<float3, rw, std430>"), "{usual}");
    assert!(usual.contains("uint(4), %3"), "{usual}");
    let std430 = given(Some(Rules::Std430));
    assert!(std430.contains("uint(16), %3"), "{std430}");
    let scalar = given(Some(Rules::Scalar));
    assert!(
        scalar.contains("structured<float3, rw, scalar>"),
        "{scalar}"
    );
}
