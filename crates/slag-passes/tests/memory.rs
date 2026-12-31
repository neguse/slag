//! Buffers hold bytes, and code moves scalars and vectors.

use crate::common::*;
use slag_base::Diags;
use slag_ir::*;
use slag_passes::*;

fn stored(platform: Platform, text: &str) -> String {
    let (mut m, mut names) = read(text);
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
    let done = memory::legalize_memory(
        &mut m,
        &platform,
        &layouts,
        &shrunk,
        &mut Room::unlimited(),
        &mut names,
        &mut diags,
    );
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
        struct Item#0 [std430 size 352 align 16 differs] { a: float @0, b: $Inner#1[4 by 80] @16, c: float2 @336 }
        struct Inner#1 [std430 size 80 align 16 differs] { on: uint @0, m: float4[3 by 16] @16, v: float3 @64 }
        struct Item#2 [std140 size 352 align 16 differs] { a: float @0, b: $Inner#3[4 by 80] @16, c: float2 @336 }
        struct Inner#3 [std140 size 80 align 16 differs] { on: uint @0, m: float4[3 by 16] @16, v: float3 @64 }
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

/// The index is only used to find an element of which nothing is loaded before the loop.
#[test]
fn what_says_where_a_later_part_lies_is_loaded() {
    check(
        Lang::Spirv,
        r#"
struct Item { a: float, b: float[4] }
struct Where { k: uint, on: bool }
param @list: structured<$Item, ro> in handle
param @where: cbuffer<$Where> in handle
fn main(%0/i: uint) -> float {
  %1 = load @where : cbuffer<$Where>
  %2 = const_ptr %1 : ptr<uniform, $Where>
  %3 = field_ptr.0 %2 : ptr<uniform, uint>
  %4 = load %3 : uint
  %5 = load @list : structured<$Item, ro>
  %6 = buf_ptr %5, %4 : ptr<storage, $Item>
  %7 = load %6 : $Item
  %8 = field.1 %7 : float[4]
  %9 = elem %8, %0 : float
  return %9
}
"#,
        r#"
        struct Item [std430 size 20 align 4] { a: float @0, b: float[4 by 4] @4 }
        struct Where [std140 size 16 align 16 differs] { k: uint @0, on: uint @4 }
        param @list: structured<$Item, ro, std430> in handle bind(descriptor 0 0)
        param @where: cbuffer<$Where, std140> in handle bind(descriptor 0 1)
        fn main(%0/i: uint) -> float {
          %1 = load @where : cbuffer<$Where, std140>
          %2 = const_ptr %1 : ptr<uniform, $Where>
          %3 = field_ptr.0 %2 : ptr<uniform, uint>
          %4 = load %3 : uint
          %5 = load @list : structured<$Item, ro, std430>
          %6 = buf_ptr %5, %4 : ptr<storage, $Item>
          %7 = field_ptr.1 %6 : ptr<storage, float[4 by 4]>
          %8 = elem_ptr %7, %0 : ptr<storage, float>
          %9 = load %8 : float
          return %9
        }
        "#,
    );
}

/// The address comes from memory that nothing changes, but it leads to memory that the program does change.
#[test]
fn a_copy_through_an_address_out_of_constants_is_made_where_the_source_makes_it() {
    check(
        Lang::Metal,
        r#"
struct Item { a: float, b: float[4] }
struct Where { first: ptr<device, $Item> }
param @where: cbuffer<$Where> in handle
fn main(%0/i: uint) -> float {
  %1 = load @where : cbuffer<$Where>
  %2 = const_ptr %1 : ptr<uniform, $Where>
  %3 = field_ptr.0 %2 : ptr<uniform, ptr<device, $Item>>
  %4 = load %3 : ptr<device, $Item>
  %5 = load %4 : $Item
  %6 = field_ptr.1 %4 : ptr<device, float[4]>
  %7 = elem_ptr %6, %0 : ptr<device, float>
  store %7, float(7)
  %8 = field.1 %5 : float[4]
  %9 = elem %8, %0 : float
  return %9
}
"#,
        r#"
        struct Where [metal size 8 align 8] { first: ptr<device, $Item> @0 }
        struct Item [c size 20 align 4] { a: float @0, b: float[4 by 4] @4 }
        param @where: cbuffer<$Where, metal> in handle bind(buffer 0 0)
        fn main(%0/i: uint) -> float {
          %1 = load @where : cbuffer<$Where, metal>
          %2 = const_ptr %1 : ptr<uniform, $Where>
          %3 = field_ptr.0 %2 : ptr<uniform, ptr<device, $Item>>
          %4 = load %3 : ptr<device, $Item>
          %5 = field_ptr.1 %4 : ptr<device, float[4 by 4]>
          %6 = elem_ptr %5, uint(0) : ptr<device, float>
          %7 = load %6 : float
          %8 = elem_ptr %5, uint(1) : ptr<device, float>
          %9 = load %8 : float
          %10 = elem_ptr %5, uint(2) : ptr<device, float>
          %11 = load %10 : float
          %12 = elem_ptr %5, uint(3) : ptr<device, float>
          %13 = load %12 : float
          %14 = make %7, %9, %11, %13 : float[4]
          %15 = field_ptr.1 %4 : ptr<device, float[4 by 4]>
          %16 = elem_ptr %15, %0 : ptr<device, float>
          store %16, float(7.0)
          %17 = elem %14, %0 : float
          return %17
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
        struct Item [std430 size 64 align 16 differs] { r: float3[2 by 16] @0, c: float2[3 by 8] @32 }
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

/// By columns, a matrix with one row has columns of a single number, which are no vectors.
#[test]
fn a_row_of_a_matrix_with_one_row_is_found_by_columns() {
    check(
        Lang::Spirv,
        r#"
struct Item { one: float1x1c, row: float1x2c }
param @list: structured<$Item, rw> in handle
fn main(%0/i: uint) -> float {
  %1 = load @list : structured<$Item, rw>
  %2 = buf_ptr %1, %0 : ptr<storage, $Item>
  %3 = field_ptr.0 %2 : ptr<storage, float1x1c>
  %4 = elem_ptr %3, %0 : ptr<storage, float>
  %5 = load %4 : float
  store %4, float(2.0)
  %6 = field_ptr.1 %2 : ptr<storage, float1x2c>
  %7 = elem_ptr %6, %0 : ptr<storage, float2>
  %8 = load %7 : float2
  %9 = swizzle.y %8 : float
  %10 = add %5, %9 : float
  return %10
}
"#,
        r#"
        struct Item [std430 size 12 align 4 differs] { one: float[1 by 4] @0, row: float[2 by 4] @4 }
        param @list: structured<$Item, rw, std430> in handle bind(descriptor 0 0)
        fn main(%0/i: uint) -> float {
          %1 = load @list : structured<$Item, rw, std430>
          %2 = buf_ptr %1, %0 : ptr<storage, $Item>
          %3 = field_ptr.0 %2 : ptr<storage, float[1 by 4]>
          %4 = elem_ptr %3, uint(0) : ptr<storage, float>
          %5 = load %4 : float
          store %4, float(2.0)
          %6 = field_ptr.1 %2 : ptr<storage, float[2 by 4]>
          %7 = elem_ptr %6, uint(1) : ptr<storage, float>
          %8 = load %7 : float
          %9 = add %5, %8 : float
          return %9
        }
        "#,
    );
}

/// By columns, a row of a matrix with one column is a single number, so it has an address that atomic instructions can use.
#[test]
fn a_row_of_a_matrix_with_one_column_has_an_address() {
    check(
        Lang::Spirv,
        r#"
struct Item { by_columns: uint3x1c, by_rows: uint3x1 }
param @list: structured<$Item, rw> in handle
fn main(%0/i: uint) -> uint {
  %1 = load @list : structured<$Item, rw>
  %2 = buf_ptr %1, %0 : ptr<storage, $Item>
  %3 = field_ptr.0 %2 : ptr<storage, uint3x1c>
  %4 = elem_ptr %3, %0 : ptr<storage, uint>
  %5 = atomic.add.device %4, uint(1) : uint
  store %4, uint(2)
  %6 = field_ptr.1 %2 : ptr<storage, uint3x1>
  %7 = elem_ptr %6, %0 : ptr<storage, uint>
  %8 = atomic.add.device %7, uint(1) : uint
  %9 = add %5, %8 : uint
  return %9
}
"#,
        r#"
        struct Item [std430 size 32 align 16 differs] { by_columns: uint3[1 by 16] @0, by_rows: uint[3 by 4] @16 }
        param @list: structured<$Item, rw, std430> in handle bind(descriptor 0 0)
        fn main(%0/i: uint) -> uint {
          %1 = load @list : structured<$Item, rw, std430>
          %2 = buf_ptr %1, %0 : ptr<storage, $Item>
          %3 = field_ptr.0 %2 : ptr<storage, uint3[1 by 16]>
          %4 = elem_ptr %3, uint(0) : ptr<storage, uint3>
          %5 = elem_ptr %4, %0 : ptr<storage, uint>
          %6 = atomic.add.device %5, uint(1) : uint
          store %5, uint(2)
          %7 = field_ptr.1 %2 : ptr<storage, uint[3 by 4]>
          %8 = elem_ptr %7, %0 : ptr<storage, uint>
          %9 = atomic.add.device %8, uint(1) : uint
          %10 = add %6, %9 : uint
          return %10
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
    let of = |lang, storage_rules| {
        let platform = Platform {
            storage_rules,
            ..Platform::new(lang)
        };
        stored(platform, text)
    };
    let given = |storage_rules| of(Lang::Spirv, storage_rules);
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
    for lang in [Lang::Hlsl, Lang::Metal, Lang::Wgsl] {
        let std430 = of(lang, Some(Rules::Std430));
        assert!(std430.contains("uint(16)"), "{lang:?}: {std430}");
        let usual = of(lang, None);
        assert!(!usual.contains("uint(16)"), "{lang:?}: {usual}");
    }
}

/// One struct with numbers, resources and pointers is what the host fills there.
#[test]
fn a_block_with_resources_is_one_struct_on_metal() {
    check(
        Lang::Metal,
        r#"
struct Inner { tint: float4, map: tex<2d, float4>, gain: float }
struct Light { color: float3, shadows: tex<2d, float4>[2] }
struct Nested { shift: float2, map: tex<2d, float4> }
struct Plain { all: float4, on: bool }
struct Material { rough: float3, extra: structured<float4, ro>, inner: $Inner, many: tex<2d, float4>[3], nested: block<$Nested>, lights: $Light[3], plain: cbuffer<$Plain>, last: float }
param @first: bytes<ro> in handle
param @mat: block<$Material> in handle
param @plain: block<$Plain> in handle
fn main(%0/at: int2, %1/i: uint) -> float4 {
  %2 = load @mat : block<$Material>
  %3 = const_ptr %2 : ptr<uniform, $Material>
  %4 = field_ptr.5 %3 : ptr<uniform, $Light[3]>
  %5 = elem_ptr %4, %1 : ptr<uniform, $Light>
  %6 = load %5 : $Light
  %7 = field.0 %6 : float3
  %8 = field.1 %6 : tex<2d, float4>[2]
  %9 = elem %8, uint(1) : tex<2d, float4>
  %10 = tex_load %9, %0, int(0) : float4
  %11 = load %3 : $Material
  %12 = field.3 %11 : tex<2d, float4>[3]
  %13 = elem %12, %1 : tex<2d, float4>
  %14 = tex_load %13, %0, int(0) : float4
  %15 = field.2 %11 : $Inner
  %16 = field.1 %15 : tex<2d, float4>
  %17 = tex_load %16, %0, int(0) : float4
  %18 = field.2 %15 : float
  %19 = field.4 %11 : block<$Nested>
  %20 = const_ptr %19 : ptr<uniform, $Nested>
  %21 = load %20 : $Nested
  %22 = field.0 %21 : float2
  %23 = field.1 %21 : tex<2d, float4>
  %24 = tex_load %23, %0, int(0) : float4
  %25 = field.6 %11 : cbuffer<$Plain>
  %26 = const_ptr %25 : ptr<uniform, $Plain>
  %27 = load %26 : $Plain
  %28 = field.1 %27 : bool
  %29 = field.1 %11 : structured<float4, ro>
  %30 = buf_ptr %29, %1 : ptr<storage, float4>
  %31 = load %30 : float4
  %32 = field.7 %11 : float
  %33 = make %7, %18 : float4
  %34 = make %22, %22 : float4
  %35 = select %28, %33, %34 : float4
  %36 = add %10, %14 : float4
  %37 = add %36, %17 : float4
  %38 = add %37, %24 : float4
  %39 = add %38, %31 : float4
  %40 = splat %32 : float4
  %41 = add %39, %40 : float4
  %42 = add %41, %35 : float4
  %43 = load @plain : block<$Plain>
  %44 = const_ptr %43 : ptr<uniform, $Plain>
  %45 = field_ptr.0 %44 : ptr<uniform, float4>
  %46 = load %45 : float4
  %47 = add %42, %46 : float4
  return %47
}
"#,
        r#"
        struct Material [metal size 208 align 16] { rough: float3 @0, inner: $Inner @32, lights: $Light[3 by 32] @96, last: float @200 }
        struct Inner [metal size 32 align 16] { tint: float4 @0, gain: float @24 }
        struct Light [metal size 32 align 16] { color: float3 @0 }
        struct Nested [metal size 16 align 8] { shift: float2 @0 }
        struct Plain#4 [metal size 32 align 16 differs] { all: float4 @0, on: uint8_t @16 }
        struct Plain#5 [metal size 32 align 16 differs] { all: float4 @0, on: uint8_t @16 }
        param @mat: block<$Material, metal> in handle bind(buffer 0 1)
        param @mat.extra: structured<float4, ro, c> in handle bind(buffer 0 1) bind(buffer 1 16)
        param @mat.inner.map: tex<2d, float4> in handle bind(buffer 0 1) bind(buffer 1 48)
        param @mat.many: tex<2d, float4>[3 by 8] in handle bind(buffer 0 1) bind(buffer 1 64)
        param @mat.nested: block<$Nested, metal> in handle bind(buffer 0 1) bind(buffer 1 88)
        param @mat.nested.map: tex<2d, float4> in handle bind(buffer 0 1) bind(buffer 1 88) bind(buffer 2 8)
        param @mat.lights..shadows: tex<2d, float4>[2 by 8][3 by 32] in handle bind(buffer 0 1) bind(buffer 1 112)
        param @mat.plain: cbuffer<$Plain#4, metal> in handle bind(buffer 0 1) bind(buffer 1 192)
        param @plain: block<$Plain#5, metal> in handle bind(buffer 0 2)
        fn main(%0/at: int2, %1/i: uint) -> float4 {
          %2 = load @mat : block<$Material, metal>
          %3 = const_ptr %2 : ptr<uniform, $Material>
          %4 = field_ptr.2 %3 : ptr<uniform, $Light[3 by 32]>
          %5 = elem_ptr %4, %1 : ptr<uniform, $Light>
          %6 = field_ptr.0 %5 : ptr<uniform, float3>
          %7 = load %6 : float3
          %8 = elem_ptr @mat.lights..shadows, %1 : ptr<handle, tex<2d, float4>[2 by 8]>
          %9 = elem_ptr %8, uint(1) : ptr<handle, tex<2d, float4>>
          %10 = load %9 : tex<2d, float4>
          %11 = tex_load %10, %0, int(0) : float4
          %12 = elem_ptr @mat.many, %1 : ptr<handle, tex<2d, float4>>
          %13 = load %12 : tex<2d, float4>
          %14 = tex_load %13, %0, int(0) : float4
          %15 = load @mat.inner.map : tex<2d, float4>
          %16 = tex_load %15, %0, int(0) : float4
          %17 = load @mat : block<$Material, metal>
          %18 = const_ptr %17 : ptr<uniform, $Material>
          %19 = field_ptr.1 %18 : ptr<uniform, $Inner>
          %20 = field_ptr.1 %19 : ptr<uniform, float>
          %21 = load %20 : float
          %22 = load @mat.nested : block<$Nested, metal>
          %23 = const_ptr %22 : ptr<uniform, $Nested>
          %24 = field_ptr.0 %23 : ptr<uniform, float2>
          %25 = load %24 : float2
          %26 = load @mat.nested.map : tex<2d, float4>
          %27 = tex_load %26, %0, int(0) : float4
          %28 = load @mat.plain : cbuffer<$Plain#4, metal>
          %29 = const_ptr %28 : ptr<uniform, $Plain#4>
          %30 = field_ptr.1 %29 : ptr<uniform, uint8_t>
          %31 = load %30 : uint8_t
          %32 = cast %31 : bool
          %33 = load @mat.extra : structured<float4, ro, c>
          %34 = buf_ptr %33, %1 : ptr<storage, float4>
          %35 = load %34 : float4
          %36 = load @mat : block<$Material, metal>
          %37 = const_ptr %36 : ptr<uniform, $Material>
          %38 = field_ptr.3 %37 : ptr<uniform, float>
          %39 = load %38 : float
          %40 = make %7, %21 : float4
          %41 = swizzle.xyxy %25 : float4
          %42 = select %32, %40, %41 : float4
          %43 = add %11, %14 : float4
          %44 = add %43, %16 : float4
          %45 = add %44, %27 : float4
          %46 = add %45, %35 : float4
          %47 = splat %39 : float4
          %48 = add %46, %47 : float4
          %49 = add %48, %42 : float4
          %50 = load @plain : block<$Plain#5, metal>
          %51 = const_ptr %50 : ptr<uniform, $Plain#5>
          %52 = field_ptr.0 %51 : ptr<uniform, float4>
          %53 = load %52 : float4
          %54 = add %49, %53 : float4
          return %54
        }
        "#,
    );
}

/// The numbers say what the struct looks like, so they are declared although the shader reads only a texture.
#[test]
fn a_block_of_which_only_a_resource_is_used_keeps_its_numbers() {
    check(
        Lang::Metal,
        r#"
struct Light { color: float3, shadow: bytes<ro> }
struct Lights { all: $Light[4], more: block<$Light>, count: uint }
param @lights: block<$Lights> in handle
fn main(%0/i: uint) -> uint {
  %1 = load @lights : block<$Lights>
  %2 = const_ptr %1 : ptr<uniform, $Lights>
  %3 = load %2 : $Lights
  %4 = field.0 %3 : $Light[4]
  %5 = elem %4, %0 : $Light
  %6 = field.1 %5 : bytes<ro>
  %7 = byte_load.4 %6, uint(0) : uint
  return %7
}
"#,
        r#"
        struct Lights [metal size 144 align 16] { all: $Light[4 by 32] @0, count: uint @136 }
        struct Light [metal size 32 align 16] { color: float3 @0 }
        param @lights: block<$Lights, metal> in handle bind(buffer 0 0)
        param @lights.all..shadow: bytes<ro>[4 by 32] in handle bind(buffer 0 0) bind(buffer 1 16)
        fn main(%0/i: uint) -> uint {
          %1 = elem_ptr @lights.all..shadow, %0 : ptr<handle, bytes<ro>>
          %2 = load %1 : bytes<ro>
          %3 = byte_load.4 %2, uint(0) : uint
          return %3
        }
        "#,
    );
}

#[test]
fn a_block_of_which_only_resources_have_a_size_has_no_numbers() {
    check(
        Lang::Metal,
        r#"
struct Empty { }
struct Out { before: $Empty, sums: structured<float, rw>, after: $Empty }
param @out: block<$Out> in handle
fn main(%0/i: uint) -> void {
  %1 = load @out : block<$Out>
  %2 = const_ptr %1 : ptr<uniform, $Out>
  %3 = field_ptr.1 %2 : ptr<uniform, structured<float, rw>>
  %4 = load %3 : structured<float, rw>
  %5 = buf_ptr %4, %0 : ptr<storage, float>
  store %5, float(1.0)
  return
}
"#,
        r#"
        param @out.sums: structured<float, rw, c> in handle bind(buffer 0 0) bind(buffer 1 0)
        fn main(%0/i: uint) -> void {
          %1 = load @out.sums : structured<float, rw, c>
          %2 = buf_ptr %1, %0 : ptr<storage, float>
          store %2, float(1.0)
          return
        }
        "#,
    );
}

#[test]
fn without_instructions_for_them_the_counter_of_a_queue_moves_first() {
    check(
        Lang::Glsl,
        r#"
param @from: structured<float2, consume> in handle
param @to: structured<float2, append> in handle
fn main() -> void {
  %1 = load @from : structured<float2, consume>
  %2 = buf_consume %1 : float2
  %3 = load @to : structured<float2, append>
  buf_append %3, %2
  return
}
"#,
        r#"
        param @from: structured<float2, consume, std430> in handle bind(descriptor 0 0)
        param @to: structured<float2, append, std430> in handle bind(descriptor 0 2)
        fn main() -> void {
          %0 = load @from : structured<float2, consume, std430>
          %1 = buf_count.-1 %0 : uint
          %2 = buf_ptr %0, %1 : ptr<storage, float2>
          %3 = le %1, uint(2147483647) : bool
          %4 = if^4 %3 : float2 {
            %5 = load %2 : float2
            break^4 %5
          } else {
            break^4 zero<float2>
          }
          %6 = load @to : structured<float2, append, std430>
          %7 = buf_count.1 %6 : uint
          %8 = buf_ptr %6, %7 : ptr<storage, float2>
          store %8, %4
          return
        }
        "#,
    );
}

#[test]
fn whole_elements_are_appended_and_consumed_in_the_form_of_the_buffer() {
    check(
        Lang::Hlsl,
        r#"
struct Item { on: bool, m: float2x3, tail: bool2[2], n: float3 }
param @from: structured<$Item, consume> in handle
param @to: structured<$Item, append> in handle
fn main() -> void {
  %1 = load @from : structured<$Item, consume>
  %2 = buf_consume %1 : $Item
  %3 = field.0 %2 : bool
  %4 = not %3 : bool
  %5 = with_field.0 %2, %4 : $Item
  %6 = load @to : structured<$Item, append>
  buf_append %6, %5
  return
}
"#,
        r#"
        struct Item [d3dsb size 56 align 4 differs] { on: uint @0, m: float3[2 by 12] @4, tail: uint2[2 by 8] @28, n: float3 @44 }
        param @from: structured<$Item, consume, d3dsb> in handle bind(u 0 0)
        param @to: structured<$Item, append, d3dsb> in handle bind(u 0 1)
        fn main() -> void {
          %0 = load @from : structured<$Item, consume, d3dsb>
          %1 = buf_consume %0 : $Item
          %2 = field.0 %1 : uint
          %3 = cast %2 : bool
          %4 = field.1 %1 : float3[2 by 12]
          %5 = field.2 %1 : uint2[2 by 8]
          %6 = elem %5, uint(0) : uint2
          %7 = cast %6 : bool2
          %8 = elem %5, uint(1) : uint2
          %9 = cast %8 : bool2
          %10 = field.3 %1 : float3
          %11 = not %3 : bool
          %12 = load @to : structured<$Item, append, d3dsb>
          %13 = cast %11 : uint
          %14 = cast %7 : uint2
          %15 = cast %9 : uint2
          %16 = make %14, %15 : uint2[2 by 8]
          %17 = make %13, %4, %16, %10 : $Item
          buf_append %12, %17
          return
        }
        "#,
    );
}

/// SPIR-V writes the place of each field, and the other targets need the fields in the order of their places.
#[test]
fn the_source_can_put_a_later_field_first() {
    let text = r#"
struct Item { a: float note(offset(8)), b: bool note(offset(0)), c: float }
param @from: structured<$Item, consume> in handle
param @to: structured<$Item, append> in handle
param @list: structured<$Item, ro> in handle
fn main(%0: uint) -> void {
  %1 = load @from : structured<$Item, consume>
  %2 = buf_consume %1 : $Item
  %3 = load @list : structured<$Item, ro>
  %4 = buf_ptr %3, %0 : ptr<storage, $Item>
  %5 = load %4 : $Item
  %6 = field.0 %5 : float
  %7 = with_field.2 %2, %6 : $Item
  %8 = load @to : structured<$Item, append>
  buf_append %8, %7
  return
}
"#;
    check(
        Lang::Hlsl,
        text,
        r#"
        struct Item [d3dsb size 16 align 4 differs] { b: uint @0, a: float @8, c: float @12 }
        param @from: structured<$Item, consume, d3dsb> in handle bind(u 0 0)
        param @to: structured<$Item, append, d3dsb> in handle bind(u 0 1)
        param @list: structured<$Item, ro, d3dsb> in handle bind(t 0 0)
        fn main(%0: uint) -> void {
          %1 = load @from : structured<$Item, consume, d3dsb>
          %2 = buf_consume %1 : $Item
          %3 = field.1 %2 : float
          %4 = field.0 %2 : uint
          %5 = cast %4 : bool
          %6 = load @list : structured<$Item, ro, d3dsb>
          %7 = buf_ptr %6, %0 : ptr<storage, $Item>
          %8 = field_ptr.1 %7 : ptr<storage, float>
          %9 = load %8 : float
          %10 = load @to : structured<$Item, append, d3dsb>
          %11 = cast %5 : uint
          %12 = make %11, %3, %9 : $Item
          buf_append %10, %12
          return
        }
        "#,
    );
}

/// A constant struct with a pointer in it changes its type together with the variables of that type.
#[test]
fn constants_with_device_pointers_get_the_new_types() {
    check(
        Lang::Metal,
        r#"
struct Node { value: uint, next: ptr<device, $Node> }
param @out: structured<uint, rw> in handle
fn value(%0: $Node) -> uint noinline {
  %1 = field.0 %0 : uint
  return %1
}
fn main() -> void {
  %0 = call value(const<$Node>{uint(3), zero<ptr<device, $Node>>}) : uint
  %1 = load @out : structured<uint, rw>
  %2 = buf_ptr %1, uint(0) : ptr<storage, uint>
  store %2, %0
  return
}
"#,
        r#"
        struct Node#0 { value: uint, next: ptr<device, $Node#1> }
        struct Node#1 [c size 16 align 8] { value: uint @0, next: ptr<device, $Node#1> @8 }
        param @out: structured<uint, rw, c> in handle bind(buffer 0 0)
        fn value(%0: $Node#0) -> uint noinline {
          %1 = field.0 %0 : uint
          return %1
        }
        fn main() -> void {
          %0 = call value(const<$Node#0>{uint(3), zero<ptr<device, $Node#1>>}) : uint
          %1 = load @out : structured<uint, rw, c>
          %2 = buf_ptr %1, uint(0) : ptr<storage, uint>
          store %2, %0
          return
        }
        "#,
    );
}

/// What a pointer leads to has a type with offsets too, wherever the pointer is.
#[test]
fn device_pointers_lead_to_types_with_offsets() {
    check(
        Lang::Metal,
        r#"
struct Node { on: bool, next: ptr<device, $Node>, m: float3x3, v: float3 }
struct Pair { a: ptr<device, $Node>, k: uint }
param @roots: structured<$Pair, ro> in handle
fn choose(%0/all: $Pair[2], %1/k: uint) -> $Pair {
  %2 = elem %0, %1 : $Pair
  return %2
}
fn main(%0/i: uint) -> float3 {
  %1 = load @roots : structured<$Pair, ro>
  %2 = buf_ptr %1, %0 : ptr<storage, $Pair>
  %3 = load %2 : $Pair
  %4 = make %3, %3 : $Pair[2]
  %5 = call choose(%4, %0) : $Pair
  %6 = field.0 %5 : ptr<device, $Node>
  %7 = field_ptr.1 %6 : ptr<device, ptr<device, $Node>>
  %8 = load %7 : ptr<device, $Node>
  %9 = field_ptr.0 %8 : ptr<device, bool>
  store %9, true
  %10 = field_ptr.3 %8 : ptr<device, float3>
  %11 = load %10 : float3
  return %11
}
"#,
        r#"
        struct Pair#0 [c size 16 align 8] { a: ptr<device, $Node> @0, k: uint @8 }
        struct Node [c size 64 align 8 differs] { on: uint8_t @0, next: ptr<device, $Node> @8, m: float3[3 by 12] @16, v: float3 @52 }
        struct Pair#2 { a: ptr<device, $Node>, k: uint }
        param @roots: structured<$Pair#0, ro, c> in handle bind(buffer 0 0)
        fn choose(%0/all: $Pair#2[2], %1/k: uint) -> $Pair#2 {
          %2 = elem %0, %1 : $Pair#2
          return %2
        }
        fn main(%0/i: uint) -> float3 {
          %1 = load @roots : structured<$Pair#0, ro, c>
          %2 = buf_ptr %1, %0 : ptr<storage, $Pair#0>
          %3 = field_ptr.0 %2 : ptr<storage, ptr<device, $Node>>
          %4 = load %3 : ptr<device, $Node>
          %5 = field_ptr.1 %2 : ptr<storage, uint>
          %6 = load %5 : uint
          %7 = make %4, %6 : $Pair#2
          %8 = make %7, %7 : $Pair#2[2]
          %9 = call choose(%8, %0) : $Pair#2
          %10 = field.0 %9 : ptr<device, $Node>
          %11 = field_ptr.1 %10 : ptr<device, ptr<device, $Node>>
          %12 = load %11 : ptr<device, $Node>
          %13 = field_ptr.0 %12 : ptr<device, uint8_t>
          store %13, uint8_t(1)
          %14 = field_ptr.3 %12 : ptr<device, float3>
          %15 = load %14 : float3
          return %15
        }
        "#,
    );
}

/// SPIRV-Cross follows the stride of an array only inside of a struct, so each array that Metal would place in another way is in one.
#[test]
fn an_array_behind_a_pointer_of_spirv_is_in_a_struct() {
    let text = r#"
struct Item { list: float3[2], wide: float4[2], m: float3x4 }
fn part(%0/list: ptr<device, float3[2]>, %1/i: uint) -> float noinline {
  %2 = ptr_offset %0, uint(1) : ptr<device, float3[2]>
  %3 = elem_ptr %2, %1 : ptr<device, float3>
  %4 = elem_ptr %3, uint(2) : ptr<device, float>
  %5 = load %4 : float
  return %5
}
fn main(%0/item: ptr<device, $Item>, %1/i: uint) -> float {
  %2 = field_ptr.0 %0 : ptr<device, float3[2]>
  %3 = call part(%2, %1) : float
  %4 = field_ptr.1 %0 : ptr<device, float4[2]>
  %5 = elem_ptr %4, %1 : ptr<device, float4>
  %6 = load %5 : float4
  %7 = swizzle.w %6 : float
  %8 = field_ptr.2 %0 : ptr<device, float3x4>
  %9 = elem_ptr %8, uint(1) : ptr<device, float4>
  %10 = elem_ptr %9, %1 : ptr<device, float>
  store %10, %7
  return %3
}
"#;
    check(
        Lang::Spirv,
        text,
        r#"
        struct Array#0 [scalar size 24 align 4] { data: $Array#1[2 by 12] @0 }
        struct Array#1 [scalar size 12 align 4] { data: $Vector[1 by 12] @0 }
        struct Vector [scalar size 12 align 4] { data: float3 @0 }
        struct Item [scalar size 104 align 4 differs] { list: $Array#0 @0, wide: $Array#4 @24, m: $Array#5 @56 }
        struct Array#4 [scalar size 32 align 4] { data: float4[2 by 16] @0 }
        struct Array#5 [scalar size 48 align 4] { data: float4[3 by 16] @0 }
        fn part(%0/list: ptr<device, $Array#0>, %1/i: uint) -> float noinline {
          %2 = ptr_offset %0, uint(1) : ptr<device, $Array#0>
          %3 = field_ptr.0 %2 : ptr<device, $Array#1[2 by 12]>
          %4 = elem_ptr %3, %1 : ptr<device, $Array#1>
          %5 = field_ptr.0 %4 : ptr<device, $Vector[1 by 12]>
          %6 = elem_ptr %5, uint(0) : ptr<device, $Vector>
          %7 = field_ptr.0 %6 : ptr<device, float3>
          %8 = elem_ptr %7, uint(2) : ptr<device, float>
          %9 = load %8 : float
          return %9
        }
        fn main(%0/item: ptr<device, $Item>, %1/i: uint) -> float {
          %2 = field_ptr.0 %0 : ptr<device, $Array#0>
          %3 = call part(%2, %1) : float
          %4 = field_ptr.1 %0 : ptr<device, $Array#4>
          %5 = field_ptr.0 %4 : ptr<device, float4[2 by 16]>
          %6 = elem_ptr %5, %1 : ptr<device, float4>
          %7 = load %6 : float4
          %8 = swizzle.w %7 : float
          %9 = field_ptr.2 %0 : ptr<device, $Array#5>
          %10 = field_ptr.0 %9 : ptr<device, float4[3 by 16]>
          %11 = elem_ptr %10, uint(1) : ptr<device, float4>
          %12 = elem_ptr %11, %1 : ptr<device, float>
          store %12, %8
          return %3
        }
        "#,
    );
    check(
        Lang::Metal,
        text,
        r#"
        struct Item [c size 104 align 4 differs] { list: float3[2 by 12] @0, wide: float4[2 by 16] @24, m: float4[3 by 16] @56 }
        fn part(%0/list: ptr<device, float3[2 by 12]>, %1/i: uint) -> float noinline {
          %2 = ptr_offset %0, uint(1) : ptr<device, float3[2 by 12]>
          %3 = elem_ptr %2, %1 : ptr<device, float3>
          %4 = elem_ptr %3, uint(2) : ptr<device, float>
          %5 = load %4 : float
          return %5
        }
        fn main(%0/item: ptr<device, $Item>, %1/i: uint) -> float {
          %2 = field_ptr.0 %0 : ptr<device, float3[2 by 12]>
          %3 = call part(%2, %1) : float
          %4 = field_ptr.1 %0 : ptr<device, float4[2 by 16]>
          %5 = elem_ptr %4, %1 : ptr<device, float4>
          %6 = load %5 : float4
          %7 = swizzle.w %6 : float
          %8 = field_ptr.2 %0 : ptr<device, float4[3 by 16]>
          %9 = elem_ptr %8, uint(1) : ptr<device, float4>
          %10 = elem_ptr %9, %1 : ptr<device, float>
          store %10, %7
          return %3
        }
        "#,
    );
}

/// SPIRV-Cross would step sixteen bytes from one such vector to the next, unless it is packed in an array with twelve.
#[test]
fn a_vector_of_three_behind_a_pointer_of_spirv_is_in_an_array() {
    let text = r#"
struct Item { at: float3, on: bool3 }
fn part(%0/v: ptr<device, float3>, %1/i: uint) -> float3 noinline {
  %2 = ptr_offset %0, %1 : ptr<device, float3>
  %3 = load %2 : float3
  store_swizzle.xz %2, const<float2>{ float(1), float(2) }
  return %3
}
fn main(%0/item: ptr<device, $Item>, %1/i: uint) -> float3 {
  %2 = field_ptr.0 %0 : ptr<device, float3>
  %3 = call part(%2, %1) : float3
  %4 = elem_ptr %2, %1 : ptr<device, float>
  store %4, float(3)
  %5 = field_ptr.1 %0 : ptr<device, bool3>
  store %5, const<bool3>{ true, false, true }
  return %3
}
"#;
    check(
        Lang::Spirv,
        text,
        r#"
        struct Array#0 [scalar size 12 align 4] { data: $Vector#1[1 by 12] @0 }
        struct Vector#1 [scalar size 12 align 4] { data: float3 @0 }
        struct Item [scalar size 24 align 4 differs] { at: $Array#0 @0, on: $Array#3 @12 }
        struct Array#3 [scalar size 12 align 4] { data: $Vector#4[1 by 12] @0 }
        struct Vector#4 [scalar size 12 align 4] { data: uint3 @0 }
        fn part(%0/v: ptr<device, $Array#0>, %1/i: uint) -> float3 noinline {
          %2 = ptr_offset %0, %1 : ptr<device, $Array#0>
          %3 = field_ptr.0 %2 : ptr<device, $Vector#1[1 by 12]>
          %4 = elem_ptr %3, uint(0) : ptr<device, $Vector#1>
          %5 = field_ptr.0 %4 : ptr<device, float3>
          %6 = load %5 : float3
          %7 = field_ptr.0 %2 : ptr<device, $Vector#1[1 by 12]>
          %8 = elem_ptr %7, uint(0) : ptr<device, $Vector#1>
          %9 = field_ptr.0 %8 : ptr<device, float3>
          store_swizzle.xz %9, const<float2>{float(1.0), float(2.0)}
          return %6
        }
        fn main(%0/item: ptr<device, $Item>, %1/i: uint) -> float3 {
          %2 = field_ptr.0 %0 : ptr<device, $Array#0>
          %3 = call part(%2, %1) : float3
          %4 = field_ptr.0 %2 : ptr<device, $Vector#1[1 by 12]>
          %5 = elem_ptr %4, uint(0) : ptr<device, $Vector#1>
          %6 = field_ptr.0 %5 : ptr<device, float3>
          %7 = elem_ptr %6, %1 : ptr<device, float>
          store %7, float(3.0)
          %8 = field_ptr.1 %0 : ptr<device, $Array#3>
          %9 = field_ptr.0 %8 : ptr<device, $Vector#4[1 by 12]>
          %10 = elem_ptr %9, uint(0) : ptr<device, $Vector#4>
          %11 = field_ptr.0 %10 : ptr<device, uint3>
          store %11, const<uint3>{uint(1), uint(0), uint(1)}
          return %3
        }
        "#,
    );
    // Others place such a vector as the source says.
    check(
        Lang::Metal,
        text,
        r#"
        struct Item [c size 16 align 4 differs] { at: float3 @0, on: uint8_t3 @12 }
        fn part(%0/v: ptr<device, float3>, %1/i: uint) -> float3 noinline {
          %2 = ptr_offset %0, %1 : ptr<device, float3>
          %3 = load %2 : float3
          store_swizzle.xz %2, const<float2>{float(1.0), float(2.0)}
          return %3
        }
        fn main(%0/item: ptr<device, $Item>, %1/i: uint) -> float3 {
          %2 = field_ptr.0 %0 : ptr<device, float3>
          %3 = call part(%2, %1) : float3
          %4 = elem_ptr %2, %1 : ptr<device, float>
          store %4, float(3.0)
          %5 = field_ptr.1 %0 : ptr<device, uint8_t3>
          store %5, const<uint8_t3>{uint8_t(1), uint8_t(0), uint8_t(1)}
          return %3
        }
        "#,
    );
}

/// SPIRV-Cross forgets the distance of addresses in an array, and Metal has no address of an address among constants.
#[test]
fn an_address_in_an_array_or_behind_another_one_is_in_a_struct_of_spirv() {
    check(
        Lang::Spirv,
        r#"
struct Where { all: ptr<device, uint>[3], one: ptr<device, uint>, far: ptr<device, ptr<device, uint>> }
param @where: cbuffer<$Where> in handle
param @list: structured<ptr<device, uint>, rw> in handle
fn main(%0/i: uint) -> uint {
  %1 = load @where : cbuffer<$Where>
  %2 = const_ptr %1 : ptr<uniform, $Where>
  %3 = field_ptr.0 %2 : ptr<uniform, ptr<device, uint>[3]>
  %4 = elem_ptr %3, %0 : ptr<uniform, ptr<device, uint>>
  %5 = load %4 : ptr<device, uint>
  %6 = load %5 : uint
  %7 = field_ptr.2 %2 : ptr<uniform, ptr<device, ptr<device, uint>>>
  %8 = load %7 : ptr<device, ptr<device, uint>>
  %9 = ptr_offset %8, %0 : ptr<device, ptr<device, uint>>
  store %9, %5
  %10 = field_ptr.1 %2 : ptr<uniform, ptr<device, uint>>
  %11 = load %10 : ptr<device, uint>
  %12 = load @list : structured<ptr<device, uint>, rw>
  %13 = buf_ptr %12, %0 : ptr<storage, ptr<device, uint>>
  store %13, %11
  return %6
}
"#,
        r#"
        struct Where [std140 size 64 align 16 differs] { all: $Pointer#1[3 by 16] @0, one: ptr<device, uint> @48, far: ptr<device, $Pointer#2> @56 }
        struct Pointer#1 [std140 size 8 align 8] { data: ptr<device, uint> @0 }
        struct Pointer#2 [scalar size 8 align 8] { data: ptr<device, uint> @0 }
        struct Pointer#3 [std430 size 8 align 8] { data: ptr<device, uint> @0 }
        param @where: cbuffer<$Where, std140> in handle bind(descriptor 0 0)
        param @list: structured<$Pointer#3, rw, std430> in handle bind(descriptor 0 1)
        fn main(%0/i: uint) -> uint {
          %1 = load @where : cbuffer<$Where, std140>
          %2 = const_ptr %1 : ptr<uniform, $Where>
          %3 = field_ptr.0 %2 : ptr<uniform, $Pointer#1[3 by 16]>
          %4 = elem_ptr %3, %0 : ptr<uniform, $Pointer#1>
          %5 = field_ptr.0 %4 : ptr<uniform, ptr<device, uint>>
          %6 = load %5 : ptr<device, uint>
          %7 = load %6 : uint
          %8 = field_ptr.2 %2 : ptr<uniform, ptr<device, $Pointer#2>>
          %9 = load %8 : ptr<device, $Pointer#2>
          %10 = ptr_offset %9, %0 : ptr<device, $Pointer#2>
          %11 = field_ptr.0 %10 : ptr<device, ptr<device, uint>>
          store %11, %6
          %12 = field_ptr.1 %2 : ptr<uniform, ptr<device, uint>>
          %13 = load %12 : ptr<device, uint>
          %14 = load @list : structured<$Pointer#3, rw, std430>
          %15 = buf_ptr %14, %0 : ptr<storage, $Pointer#3>
          %16 = field_ptr.0 %15 : ptr<storage, ptr<device, uint>>
          store %16, %13
          return %7
        }
        "#,
    );
}

/// The pointer is a number that is loaded from the parameters, and not a way into them.
#[test]
fn device_pointers_can_be_parameters() {
    check(
        Lang::Spirv,
        r#"
struct Node { value: float, next: ptr<device, $Node>, on: bool }
struct Roots { first: ptr<device, $Node>, scale: float }
param @loose: ptr<device, $Node> in uniform
param @roots: cbuffer<$Roots> in handle
fn main() -> float {
  %0 = load @loose : ptr<device, $Node>
  %1 = field_ptr.1 %0 : ptr<device, ptr<device, $Node>>
  %2 = load %1 : ptr<device, $Node>
  %3 = field_ptr.0 %2 : ptr<device, float>
  %4 = load %3 : float
  %5 = load @roots : cbuffer<$Roots>
  %6 = const_ptr %5 : ptr<uniform, $Roots>
  %7 = load %6 : $Roots
  %8 = field.0 %7 : ptr<device, $Node>
  %9 = field_ptr.0 %8 : ptr<device, float>
  store %9, %4
  return %4
}
"#,
        r#"
        struct Roots [std140 size 16 align 16] { first: ptr<device, $Node> @0, scale: float @8 }
        struct Node [scalar size 20 align 8 differs] { value: float @0, next: $Pointer @8, on: uint @16 }
        struct Pointer [scalar size 8 align 8] { data: ptr<device, $Node> @0 }
        struct GlobalParams [std140 size 16 align 1] { loose: ptr<device, $Node> @0 }
        param @roots: cbuffer<$Roots, std140> in handle bind(descriptor 0 1)
        param @globalParams: cbuffer<$GlobalParams, std140> in handle bind(descriptor 0 0)
        fn main() -> float {
          %0 = load @globalParams : cbuffer<$GlobalParams, std140>
          %1 = const_ptr %0 : ptr<uniform, $GlobalParams>
          %2 = field_ptr.0 %1 : ptr<uniform, ptr<device, $Node>>
          %3 = load %2 : ptr<device, $Node>
          %4 = field_ptr.1 %3 : ptr<device, $Pointer>
          %5 = field_ptr.0 %4 : ptr<device, ptr<device, $Node>>
          %6 = load %5 : ptr<device, $Node>
          %7 = field_ptr.0 %6 : ptr<device, float>
          %8 = load %7 : float
          %9 = load @roots : cbuffer<$Roots, std140>
          %10 = const_ptr %9 : ptr<uniform, $Roots>
          %11 = field_ptr.0 %10 : ptr<uniform, ptr<device, $Node>>
          %12 = load %11 : ptr<device, $Node>
          %13 = field_ptr.0 %12 : ptr<device, float>
          store %13, %8
          return %8
        }
        "#,
    );
}

/// There is nothing to read, but the address says where something else begins.
#[test]
fn a_device_pointer_can_point_to_nothing() {
    check(
        Lang::Spirv,
        r#"
struct Empty { }
struct Rows { a: int[0][2], e: $Empty }
struct Head { count: uint, rest: float2[0], more: $Rows }
param @nothing: ptr<device, $Rows> in uniform
param @head: ptr<device, $Head> in uniform
fn main(%0: uint) -> float {
  %1 = load @nothing : ptr<device, $Rows>
  %2 = ptr_offset %1, %0 : ptr<device, $Rows>
  %3 = load %2 : $Rows
  store %1, %3
  %4 = field_ptr.0 %2 : ptr<device, int[0][2]>
  %5 = elem_ptr %4, uint(1) : ptr<device, int[0]>
  %6 = elem_ptr %5, %0 : ptr<device, int>
  store %6, int(1)
  %7 = field_ptr.1 %2 : ptr<device, $Empty>
  %8 = ptr_cast %7 : ptr<device, float>
  %9 = load %8 : float
  %10 = load @head : ptr<device, $Head>
  %11 = field_ptr.1 %10 : ptr<device, float2[0]>
  %12 = elem_ptr %11, %0 : ptr<device, float2>
  %13 = elem_ptr %12, uint(1) : ptr<device, float>
  store %13, %9
  %14 = field_ptr.2 %10 : ptr<device, $Rows>
  %15 = field_ptr.1 %14 : ptr<device, $Empty>
  %16 = ptr_cast %15 : ptr<device, float>
  %17 = load %16 : float
  return %17
}
"#,
        r#"
        struct GlobalParams [std140 size 16 align 1] { nothing: ptr<device, uint> @0, head: ptr<device, $Head> @8 }
        struct Head [scalar size 4 align 4] { count: uint @0 }
        param @globalParams: cbuffer<$GlobalParams, std140> in handle bind(descriptor 0 0)
        fn main(%0: uint) -> float {
          %1 = load @globalParams : cbuffer<$GlobalParams, std140>
          %2 = const_ptr %1 : ptr<uniform, $GlobalParams>
          %3 = field_ptr.0 %2 : ptr<uniform, ptr<device, uint>>
          %4 = load %3 : ptr<device, uint>
          %5 = ptr_cast %4 : ptr<device, int>
          %6 = ptr_offset %5, %0 : ptr<device, int>
          store %6, int(1)
          %7 = ptr_cast %4 : ptr<device, float>
          %8 = load %7 : float
          %9 = load @globalParams : cbuffer<$GlobalParams, std140>
          %10 = const_ptr %9 : ptr<uniform, $GlobalParams>
          %11 = field_ptr.1 %10 : ptr<uniform, ptr<device, $Head>>
          %12 = load %11 : ptr<device, $Head>
          %13 = ptr_cast %12 : ptr<device, uint>
          %14 = ptr_offset %13, uint(1) : ptr<device, uint>
          %15 = ptr_cast %14 : ptr<device, float2>
          %16 = ptr_offset %15, %0 : ptr<device, float2>
          %17 = elem_ptr %16, uint(1) : ptr<device, float>
          store %17, %8
          %18 = ptr_cast %12 : ptr<device, uint>
          %19 = ptr_offset %18, uint(1) : ptr<device, uint>
          %20 = ptr_cast %19 : ptr<device, float>
          %21 = load %20 : float
          return %21
        }
        "#,
    );
}

/// The struct is as large as the part before the array, as in C.
/// SPIR-V allows such an array only in the block of a buffer, so its elements are reached by their distance.
#[test]
fn an_array_without_a_length_can_end_what_a_pointer_points_to() {
    check(
        Lang::Spirv,
        r#"
struct Item { on: bool, v: float3 }
struct List { count: uint16_t, all: $Item[] }
param @list: ptr<device, $List> in uniform
fn main(%0: uint) -> float {
  %1 = load @list : ptr<device, $List>
  %2 = field_ptr.1 %1 : ptr<device, $Item[]>
  %3 = elem_ptr %2, %0 : ptr<device, $Item>
  %4 = load %3 : $Item
  store %3, const<$Item>{true, const<float3>{float(1.0), float(2.0), float(3.0)}}
  %5 = field.1 %4 : float3
  %6 = swizzle.x %5 : float
  return %6
}
"#,
        r#"
        struct GlobalParams [std140 size 16 align 1] { list: ptr<device, $List> @0 }
        struct List [scalar size 4 align 4] { count: uint16_t @0 }
        struct Item [scalar size 16 align 4 differs] { on: uint @0, v: $Array @4 }
        struct Array [scalar size 12 align 4] { data: $Vector[1 by 12] @0 }
        struct Vector [scalar size 12 align 4] { data: float3 @0 }
        param @globalParams: cbuffer<$GlobalParams, std140> in handle bind(descriptor 0 0)
        fn main(%0: uint) -> float {
          %1 = load @globalParams : cbuffer<$GlobalParams, std140>
          %2 = const_ptr %1 : ptr<uniform, $GlobalParams>
          %3 = field_ptr.0 %2 : ptr<uniform, ptr<device, $List>>
          %4 = load %3 : ptr<device, $List>
          %5 = ptr_cast %4 : ptr<device, uint>
          %6 = ptr_offset %5, uint(1) : ptr<device, uint>
          %7 = ptr_cast %6 : ptr<device, $Item>
          %8 = ptr_offset %7, %0 : ptr<device, $Item>
          %9 = field_ptr.1 %8 : ptr<device, $Array>
          %10 = field_ptr.0 %9 : ptr<device, $Vector[1 by 12]>
          %11 = elem_ptr %10, uint(0) : ptr<device, $Vector>
          %12 = field_ptr.0 %11 : ptr<device, float3>
          %13 = load %12 : float3
          %14 = field_ptr.0 %8 : ptr<device, uint>
          store %14, uint(1)
          %15 = field_ptr.1 %8 : ptr<device, $Array>
          %16 = field_ptr.0 %15 : ptr<device, $Vector[1 by 12]>
          %17 = elem_ptr %16, uint(0) : ptr<device, $Vector>
          %18 = field_ptr.0 %17 : ptr<device, float3>
          store %18, const<float3>{float(1.0), float(2.0), float(3.0)}
          %19 = swizzle.x %13 : float
          return %19
        }
        "#,
    );
}

#[test]
fn buffers_in_an_array_without_a_length_have_their_types_too() {
    check(
        Lang::Spirv,
        r#"
param @data: bytes<ro>[] in handle
param @blocks: cbuffer<float4>[] in handle
fn main(%0/i: uint) -> float3 {
  %6 = elem_ptr @data, %0 : ptr<handle, bytes<ro>>
  %7 = load %6 : bytes<ro>
  %8 = byte_load.4 %7, uint(4) : float3
  %10 = elem_ptr @blocks, %0 : ptr<handle, cbuffer<float4>>
  %11 = load %10 : cbuffer<float4>
  %12 = const_ptr %11 : ptr<uniform, float4>
  %13 = load %12 : float4
  %14 = swizzle.xyz %13 : float3
  %15 = add %8, %14 : float3
  return %15
}
"#,
        r#"
        param @data: bytes<ro>[] in handle bind(descriptor 0 0)
        param @blocks: cbuffer<float4, std140>[] in handle bind(descriptor 0 1)
        fn main(%0/i: uint) -> float3 {
          %1 = elem_ptr @data, %0 : ptr<handle, bytes<ro>>
          %2 = load %1 : bytes<ro>
          %3 = byte_load.4 %2, uint(4) : float3
          %4 = elem_ptr @blocks, %0 : ptr<handle, cbuffer<float4, std140>>
          %5 = load %4 : cbuffer<float4, std140>
          %6 = const_ptr %5 : ptr<uniform, float4>
          %7 = load %6 : float4
          %8 = swizzle.xyz %7 : float3
          %9 = add %3, %8 : float3
          return %9
        }
        "#,
    );
}

#[test]
fn only_the_used_elements_of_a_long_array_are_loaded() {
    check(
        Lang::Spirv,
        r#"
param @all: structured<float2[1000], ro> in handle
fn main(%0/i: uint) -> float2 {
  %1 = load @all : structured<float2[1000], ro>
  %2 = buf_ptr %1, %0 : ptr<storage, float2[1000]>
  %3 = load %2 : float2[1000]
  %4 = elem %3, uint(3) : float2
  %5 = elem %3, uint(999) : float2
  %6 = add %4, %5 : float2
  return %6
}
"#,
        r#"
        param @all: structured<float2[1000 by 8], ro, std430> in handle bind(descriptor 0 0)
        fn main(%0/i: uint) -> float2 {
          %1 = load @all : structured<float2[1000 by 8], ro, std430>
          %2 = buf_ptr %1, %0 : ptr<storage, float2[1000 by 8]>
          %3 = elem_ptr %2, uint(999) : ptr<storage, float2>
          %4 = load %3 : float2
          %5 = elem_ptr %2, uint(3) : ptr<storage, float2>
          %6 = load %5 : float2
          %7 = add %6, %4 : float2
          return %7
        }
        "#,
    );
}

/// The host sets them in the buffer for loose data then, as layout tells it.
#[test]
fn specialization_constants_are_loose_data_where_the_target_has_none() {
    check(
        Lang::Hlsl,
        r#"
spec 7 @size: int in private = int(5)
spec 8 @fast: bool in private = false
param @scale: float in uniform
fn main() -> float {
  %0 = load @size : int
  %1 = load @fast : bool
  %2 = load @scale : float
  %3 = cast %0 : float
  %4 = select %1, %2, %3 : float
  return %4
}
"#,
        r#"
        struct GlobalParams [d3dcb size 12 align 1 differs] { size: int @0, fast: uint @4, scale: float @8 }
        param @globalParams: cbuffer<$GlobalParams, d3dcb> in handle bind(b 0 0)
        fn main() -> float {
          %0 = load @globalParams : cbuffer<$GlobalParams, d3dcb>
          %1 = const_ptr %0 : ptr<uniform, $GlobalParams>
          %2 = field_ptr.0 %1 : ptr<uniform, int>
          %3 = load %2 : int
          %4 = load @globalParams : cbuffer<$GlobalParams, d3dcb>
          %5 = const_ptr %4 : ptr<uniform, $GlobalParams>
          %6 = field_ptr.1 %5 : ptr<uniform, uint>
          %7 = load %6 : uint
          %8 = cast %7 : bool
          %9 = load @globalParams : cbuffer<$GlobalParams, d3dcb>
          %10 = const_ptr %9 : ptr<uniform, $GlobalParams>
          %11 = field_ptr.2 %10 : ptr<uniform, float>
          %12 = load %11 : float
          %13 = cast %3 : float
          %14 = select %8, %12, %13 : float
          return %14
        }
        "#,
    );
}

/// The number of rounds is what the host decides, so the elements cannot be named one by one.
#[test]
fn an_array_whose_length_the_host_decides_is_loaded_in_a_loop() {
    check(
        Lang::Spirv,
        r#"
struct Items { on: bool, all: float3[calc<int>{load @count}] }
spec 1 @count: int in private = int(4)
param @items: cbuffer<$Items, target> in handle
fn main(%0/i: uint) -> float3 {
  %1 = load @items : cbuffer<$Items, target>
  %2 = const_ptr %1 : ptr<uniform, $Items>
  %3 = load %2 : $Items
  %4 = field.1 %3 : float3[calc<int>{load @count}]
  %5 = elem %4, %0 : float3
  return %5
}
fn whole() -> float3[calc<int>{load @count}] {
  %0 = load @items : cbuffer<$Items, target>
  %1 = const_ptr %0 : ptr<uniform, $Items>
  %2 = field_ptr.1 %1 : ptr<uniform, float3[calc<int>{load @count}]>
  %3 = load %2 : float3[calc<int>{load @count}]
  return %3
}
"#,
        r#"
        struct Items [std140 size 16 align 16 differs] { on: uint @0, all: float3[calc<int>{load @count} by 16] @16 }
        spec 1 @count: int in private = int(4)
        param @items: cbuffer<$Items, std140> in handle bind(descriptor 0 0)
        fn main(%0/i: uint) -> float3 {
          %1 = load @items : cbuffer<$Items, std140>
          %2 = const_ptr %1 : ptr<uniform, $Items>
          %3 = field_ptr.1 %2 : ptr<uniform, float3[calc<int>{load @count} by 16]>
          %4 = elem_ptr %3, %0 : ptr<uniform, float3>
          %5 = load %4 : float3
          return %5
        }
        fn whole() -> float3[calc<int>{load @count}] {
          %0 = load @items : cbuffer<$Items, std140>
          %1 = const_ptr %0 : ptr<uniform, $Items>
          %2 = field_ptr.1 %1 : ptr<uniform, float3[calc<int>{load @count} by 16]>
          %3 = cast calc<int>{load @count} : uint
          %4 = var : ptr<local, float3[calc<int>{load @count}]>
          loop^5 (%5: uint = uint(0)) {
            %6 = lt %5, %3 : bool
            if^7 %6 {
              break^7
            } else {
              break^5
            }
            %7 = elem_ptr %2, %5 : ptr<uniform, float3>
            %8 = load %7 : float3
            %9 = elem_ptr %4, %5 : ptr<local, float3>
            store %9, %8
            continue^5
          } step () {
            %10 = add %5, uint(1) : uint
            next^5 %10
          }
          %11 = load %4 : float3[calc<int>{load @count}]
          return %11
        }
        "#,
    );
}

/// A part has the alignment of the whole only when it starts at a multiple of it. What an access says about threads holds for all parts.
#[test]
fn the_parts_of_an_access_say_what_is_true_for_them() {
    check(
        Lang::Spirv,
        r#"
struct Item { on: bool, v: float3, list: uint[4], m: float2x4 }
fn main(%0/i: uint, %1/p: ptr<device, $Item>, %2/k: uint) -> uint {
  %3 = load.align32 %1 : $Item
  store.align16.workgroup %1, %3
  %4 = field.2 %3 : uint[4]
  %5 = elem %4, %2 : uint
  return %5
}
"#,
        r#"
        struct Item [scalar size 64 align 4 differs] { on: uint @0, v: $Array#1 @4, list: $Array#3 @16, m: $Array#4 @32 }
        struct Array#1 [scalar size 12 align 4] { data: $Vector[1 by 12] @0 }
        struct Vector [scalar size 12 align 4] { data: float3 @0 }
        struct Array#3 [scalar size 16 align 4] { data: uint[4 by 4] @0 }
        struct Array#4 [scalar size 32 align 4] { data: float4[2 by 16] @0 }
        fn main(%0/i: uint, %1/p: ptr<device, $Item>, %2/k: uint) -> uint {
          %3 = field_ptr.0 %1 : ptr<device, uint>
          %4 = load.align32 %3 : uint
          %5 = cast %4 : bool
          %6 = field_ptr.1 %1 : ptr<device, $Array#1>
          %7 = field_ptr.0 %6 : ptr<device, $Vector[1 by 12]>
          %8 = elem_ptr %7, uint(0) : ptr<device, $Vector>
          %9 = field_ptr.0 %8 : ptr<device, float3>
          %10 = load.align4 %9 : float3
          %11 = field_ptr.2 %1 : ptr<device, $Array#3>
          %12 = field_ptr.0 %11 : ptr<device, uint[4 by 4]>
          %13 = elem_ptr %12, uint(0) : ptr<device, uint>
          %14 = load.align16 %13 : uint
          %15 = elem_ptr %12, uint(1) : ptr<device, uint>
          %16 = load.align4 %15 : uint
          %17 = elem_ptr %12, uint(2) : ptr<device, uint>
          %18 = load.align8 %17 : uint
          %19 = elem_ptr %12, uint(3) : ptr<device, uint>
          %20 = load.align4 %19 : uint
          %21 = make %14, %16, %18, %20 : uint[4]
          %22 = field_ptr.3 %1 : ptr<device, $Array#4>
          %23 = field_ptr.0 %22 : ptr<device, float4[2 by 16]>
          %24 = elem_ptr %23, uint(0) : ptr<device, float4>
          %25 = load.align32 %24 : float4
          %26 = elem_ptr %23, uint(1) : ptr<device, float4>
          %27 = load.align16 %26 : float4
          %28 = field_ptr.0 %1 : ptr<device, uint>
          %29 = cast %5 : uint
          store.align16.workgroup %28, %29
          %30 = field_ptr.1 %1 : ptr<device, $Array#1>
          %31 = field_ptr.0 %30 : ptr<device, $Vector[1 by 12]>
          %32 = elem_ptr %31, uint(0) : ptr<device, $Vector>
          %33 = field_ptr.0 %32 : ptr<device, float3>
          store.align4.workgroup %33, %10
          %34 = field_ptr.2 %1 : ptr<device, $Array#3>
          %35 = field_ptr.0 %34 : ptr<device, uint[4 by 4]>
          %36 = elem_ptr %35, uint(0) : ptr<device, uint>
          store.align16.workgroup %36, %14
          %37 = elem_ptr %35, uint(1) : ptr<device, uint>
          store.align4.workgroup %37, %16
          %38 = elem_ptr %35, uint(2) : ptr<device, uint>
          store.align8.workgroup %38, %18
          %39 = elem_ptr %35, uint(3) : ptr<device, uint>
          store.align4.workgroup %39, %20
          %40 = field_ptr.3 %1 : ptr<device, $Array#4>
          %41 = field_ptr.0 %40 : ptr<device, float4[2 by 16]>
          %42 = elem_ptr %41, uint(0) : ptr<device, float4>
          store.align16.workgroup %42, %25
          %43 = elem_ptr %41, uint(1) : ptr<device, float4>
          store.align16.workgroup %43, %27
          %44 = elem %21, %2 : uint
          return %44
        }
        "#,
    );
}

/// A buffer has no place for it, so there is neither an address to calculate nor anything to load or to store.
#[test]
fn an_array_without_elements_has_no_address() {
    check(
        Lang::Spirv,
        r#"
struct Item { a: float4[8], b: float[0], c: float }
param @list: structured<$Item, rw> in handle
param @k: cbuffer<$Item, target> in handle
fn main(%0/i: uint) -> float {
  %1 = load @k : cbuffer<$Item, target>
  %2 = const_ptr %1 : ptr<uniform, $Item>
  %3 = field_ptr.1 %2 : ptr<uniform, float[0]>
  %4 = elem_ptr %3, %0 : ptr<uniform, float>
  %5 = load %4 : float
  %6 = load @list : structured<$Item, rw>
  %7 = buf_ptr %6, %0 : ptr<storage, $Item>
  %8 = field_ptr.1 %7 : ptr<storage, float[0]>
  %9 = elem_ptr %8, %0 : ptr<storage, float>
  store %9, float(1.0)
  %10 = field_ptr.2 %7 : ptr<storage, float>
  store %10, %5
  return %5
}
"#,
        r#"
        struct Item [std430 size 144 align 16] { a: float4[8 by 16] @0, c: float @128 }
        param @list: structured<$Item, rw, std430> in handle bind(descriptor 0 0)
        fn main(%0/i: uint) -> float {
          %1 = load @list : structured<$Item, rw, std430>
          %2 = buf_ptr %1, %0 : ptr<storage, $Item>
          %3 = field_ptr.1 %2 : ptr<storage, float>
          store %3, undef<float>
          return undef<float>
        }
        "#,
    );
}

/// A function can make one out of a number, so that no parameter of the module has its type.
#[test]
fn the_rules_of_the_host_hold_for_every_pointer() {
    let text = r#"
struct Inner { a: bool, b: uint64_t, c: float3 }
struct Item { inner: $Inner, on: bool }
param @at: uint64_t in uniform
fn main() -> bool {
  %0 = load @at : uint64_t
  %1 = int_to_ptr %0 : ptr<device, $Item>
  %2 = field_ptr.1 %1 : ptr<device, bool>
  %3 = load %2 : bool
  return %3
}
entry compute "main" main threads 1 1 1
"#;
    let given = |storage_rules| {
        let platform = Platform {
            storage_rules,
            ..Platform::new(Lang::Spirv)
        };
        let new = stored(platform, text);
        let item = new.lines().find(|l| l.starts_with("struct Item"));
        item.unwrap_or_default().to_string()
    };
    assert_eq!(
        given(None),
        "struct Item [scalar size 32 align 8 differs] { inner: $Inner @0, on: uint @28 }"
    );
    assert_eq!(
        given(Some(Rules::C)),
        "struct Item [c size 40 align 8 differs] { inner: $Inner @0, on: uint8_t @32 }"
    );
}

/// Memory that no layout describes holds pointers in the same types as the values of the program.
#[test]
fn a_payload_holds_pointers_to_pointers() {
    let text = r#"
struct Way { at: ptr<device, ptr<device, uint>>, n: uint }
static @way: $Way in ray_payload_in entry 0
param @start: ptr<device, ptr<device, uint>> in uniform
fn main() -> void {
  %0 = load @start : ptr<device, ptr<device, uint>>
  %1 = field_ptr.0 @way : ptr<ray_payload_in, ptr<device, ptr<device, uint>>>
  store %1, %0
  return
}
entry miss "main" main
"#;
    let said = stored(Platform::new(Lang::Spirv), text);
    println!("{said}");
    assert!(
        said.contains("field_ptr.0 @way : ptr<ray_payload_in, ptr<device, $Pointer>>"),
        "{said}"
    );
}
