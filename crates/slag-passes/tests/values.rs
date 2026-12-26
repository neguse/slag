//! Values have only the types that the target has.

mod common;

use common::*;
use slag_base::{Diag, Diags, Names, Span};
use slag_ir::*;
use slag_passes::*;

fn check(lang: Lang, text: &str, expected: &str) {
    let (mut m, mut names) = read(text);
    let platform = Platform::new(lang);
    let tidy = |m: &mut Module<Mono>| {
        let (mut t, funcs) = split(m);
        for (_, f) in funcs.iter_mut() {
            clean(&mut f.body, &mut t);
        }
    };
    values::legalize_types(&mut m, &platform);
    tidy(&mut m);
    values::index_memory(&mut m, &platform, &mut names);
    let order = calls::callees_first(&m, &names, &mut Diags::new()).unwrap();
    let m: Module<Mono> = compact::compact(&m, &order);
    let problems = verify(&m, &names);
    let text = print(&m, &names).to_string();
    assert!(problems.is_empty(), "{problems:#?}\n{text}");
    expect(&text, expected);
}

/// The module after all passes.
fn legal(lang: Lang, text: &str) -> (Module<Target>, Names) {
    let (mut m, mut names) = read(text);
    let platform = Platform::new(lang);
    let mut diags = Diags::new();
    let layouts = slag_layout::assign(&mut m, &platform, &names, &mut diags);
    let done = legalize(
        m,
        &layouts,
        &platform,
        &Wishes::NONE,
        &mut names,
        &mut diags,
    );
    let problems: Vec<_> = diags.iter().map(|d| d.message.to_string()).collect();
    (done.unwrap_or_else(|| panic!("{problems:?}")), names)
}

/// The errors of all passes: number, line and message.
fn errors(lang: Lang, text: &str) -> Vec<(String, String)> {
    let (mut m, mut names) = read(text);
    let platform = Platform::new(lang);
    let mut diags = Diags::new();
    let layouts = slag_layout::assign(&mut m, &platform, &names, &mut diags);
    let done = legalize(
        m,
        &layouts,
        &platform,
        &Wishes::NONE,
        &mut names,
        &mut diags,
    );
    assert_eq!(done.is_none(), diags.errors() > 0);
    diags
        .iter()
        .map(|d| (d.code.to_string(), d.message.to_string()))
        .collect()
}

#[test]
fn a_struct_without_data_vanishes() {
    check(
        Lang::Spirv,
        r#"
struct Empty { }
struct Inner { e: $Empty }
struct Mixed { a: $Inner, x: float, b: $Empty }
fn part(%0/i: $Inner, %1/m: $Mixed, %2/n: float) -> $Inner {
  %3 = field.0 %1 : $Inner
  return %3
}
fn main(%0/m: $Mixed, %1/on: bool) -> $Mixed {
  %2 = field.0 %0 : $Inner
  %3 = field.1 %0 : float
  %4 = call part(%2, %0, %3) : $Inner
  %5 = add %3, float(1.0) : float
  %6 = make zero<$Empty> : $Inner
  %7 = select %1, %4, %6 : $Inner
  %8 = make %7, %5, zero<$Empty> : $Mixed
  return %8
}
"#,
        r#"
        struct Mixed { x: float }
        fn part(%0/m: $Mixed, %1/n: float) -> void {
          return
        }
        fn main(%0/m: $Mixed, %1/on: bool) -> $Mixed {
          %2 = field.0 %0 : float
          call part(%0, %2)
          %3 = add %2, float(1.0) : float
          %4 = make %3 : $Mixed
          return %4
        }
        "#,
    );
}

#[test]
fn direct3d_has_normalized_texels_only_with_32_bits() {
    let text = r#"
param @t: tex<2d, half4, unorm>[2] in handle
param @u: tex<2d, half2, rw, snorm> in handle
param @s: sampler in handle
fn main(%0/i: uint, %1/uv: float2) -> half4 {
  %2 = elem_ptr @t, %0 : ptr<handle, tex<2d, half4, unorm>>
  %3 = load %2 : tex<2d, half4, unorm>
  %4 = load @s : sampler
  %5, %6 = tex_sample.level.status %3, %4, %1, float(0) : half4, uint
  %7 = load @u : tex<2d, half2, rw, snorm>
  %8 = swizzle.xy %5 : half2
  tex_store %7, zero<uint2>, %8
  return %5
}
"#;
    check(
        Lang::Dxil,
        text,
        r#"
        param @t: tex<2d, float4, unorm>[2] in handle
        param @u: tex<2d, float2, rw, snorm> in handle
        param @s: sampler in handle
        fn main(%0/i: uint, %1/uv: float2) -> half4 {
          %2 = elem_ptr @t, %0 : ptr<handle, tex<2d, float4, unorm>>
          %3 = load %2 : tex<2d, float4, unorm>
          %4 = load @s : sampler
          %5, %6 = tex_sample.level.status %3, %4, %1, float(0.0) : float4, uint
          %7 = cast %5 : half4
          %8 = load @u : tex<2d, float2, rw, snorm>
          %9 = swizzle.xy %7 : half2
          %10 = cast %9 : float2
          tex_store %8, zero<uint2>, %10
          return %7
        }
        "#,
    );
}

#[test]
fn a_matrix_that_the_target_lacks_is_an_array_of_rows() {
    let text = r#"
fn main(%0/a: int2x3, %1/v: int3, %2/w: int2, %3/i: uint, %4/f: float2x2) -> int2 {
  %5 = add %0, %0 : int2x3
  %6 = lt %5, %0 : bool2x3
  %7 = all %6 : bool
  %8 = matmul %5, %1 : int2
  %9 = matmul %2, %5 : int3
  %10 = elem %5, %3 : int3
  %11 = add %9, %10 : int3
  %12 = swizzle.xy %11 : int2
  %13 = select %7, %8, %12 : int2
  %14 = mul %4, %4 : float2x2
  %15 = matmul %14, %4 : float2x2
  %16 = elem %15, uint(1) : float2
  %17 = cast %16 : int2
  %18 = add %13, %17 : int2
  return %18
}
"#;
    check(
        Lang::Wgsl,
        text,
        r#"
        fn main(%0/a: int3[2], %1/v: int3, %2/w: int2, %3/i: uint, %4/f: float2x2) -> int2 {
          %5 = var : ptr<local, int3[2]>
          %6 = elem %0, uint(0) : int3
          %7 = elem %0, uint(0) : int3
          %8 = add %6, %7 : int3
          %9 = elem %0, uint(1) : int3
          %10 = elem %0, uint(1) : int3
          %11 = add %9, %10 : int3
          %12 = make %8, %11 : int3[2]
          store %5, %12
          %13 = elem %0, uint(0) : int3
          %14 = lt %8, %13 : bool3
          %15 = elem %0, uint(1) : int3
          %16 = lt %11, %15 : bool3
          %17 = all %14 : bool
          %18 = all %16 : bool
          %19 = and %17, %18 : bool
          %20 = dot %8, %1 : int
          %21 = dot %11, %1 : int
          %22 = make %20, %21 : int2
          %23 = swizzle.x %2 : int
          %24 = splat %23 : int3
          %25 = mul %24, %8 : int3
          %26 = swizzle.y %2 : int
          %27 = splat %26 : int3
          %28 = mul %27, %11 : int3
          %29 = add %25, %28 : int3
          %30 = elem_ptr %5, %3 : ptr<local, int3>
          %31 = load %30 : int3
          %32 = add %29, %31 : int3
          %33 = swizzle.xy %32 : int2
          %34 = select %19, %22, %33 : int2
          %35 = elem %4, uint(0) : float2
          %36 = elem %4, uint(0) : float2
          %37 = mul %35, %36 : float2
          %38 = elem %4, uint(1) : float2
          %39 = elem %4, uint(1) : float2
          %40 = mul %38, %39 : float2
          %41 = make %37, %40 : float2x2
          %42 = matmul %41, %4 : float2x2
          %43 = elem %42, uint(1) : float2
          %44 = cast %43 : int2
          %45 = add %34, %44 : int2
          return %45
        }
        "#,
    );
}

#[test]
fn d3d_keeps_its_matrices() {
    check(
        Lang::Hlsl,
        r#"
fn main(%0/a: int2x3, %1/i: uint) -> int3 {
  %2 = add %0, %0 : int2x3
  %3 = elem %2, %1 : int3
  return %3
}
"#,
        r#"
        fn main(%0/a: int2x3, %1/i: uint) -> int3 {
          %2 = add %0, %0 : int2x3
          %3 = elem %2, %1 : int3
          return %3
        }
        "#,
    );
}

#[test]
fn a_choice_between_structs_is_an_if() {
    check(
        Lang::Metal,
        r#"
struct Pair { a: float, b: float2 }
fn main(%0/on: bool, %1/p: $Pair, %2/q: $Pair) -> $Pair {
  %3 = select %0, %1, %2 : $Pair
  return %3
}
"#,
        r#"
        struct Pair { a: float, b: float2 }
        fn main(%0/on: bool, %1/p: $Pair, %2/q: $Pair) -> $Pair {
          %3 = if^0 %0 : $Pair {
            break^0 %1
          } else {
            break^0 %2
          }
          return %3
        }
        "#,
    );
}

const INDICES: &str = r#"
const @known: int[3] in private = const<int[3]>{int(4), int(5), int(6)}
fn main(%0/a: float[3], %1/i: uint) -> float {
  %2 = elem const<float[2]>{float(1.0), float(2.0)}, %1 : float
  %3 = elem const<int[3]>{int(4), int(5), int(6)}, %1 : int
  %4 = cast %3 : float
  %5 = loop^0 (%6: float[3] = %0) : float {
    %7 = elem %6, %1 : float
    %8 = lt %7, float(9.0) : bool
    if^1 %8 { break^1 } else { break^0 %7 }
    continue^0
  } step () {
    %9 = elem %6, %1 : float
    %10 = add %9, float(1.0) : float
    %11 = with_elem %6, %1, %10 : float[3]
    next^0 %11
  }
  %12 = add %2, %4 : float
  %13 = add %12, %5 : float
  return %13
}
"#;

#[test]
fn an_unknown_index_needs_memory() {
    check(
        Lang::Spirv,
        INDICES,
        r#"
        const @known: int[3] in private = const<int[3]>{int(4), int(5), int(6)}
        const @table: float[2] in private = const<float[2]>{float(1.0), float(2.0)}
        fn main(%0/a: float[3], %1/i: uint) -> float {
          %2 = var : ptr<local, float[3]>
          %3 = elem_ptr @table, %1 : ptr<private, float>
          %4 = load %3 : float
          %5 = elem_ptr @known, %1 : ptr<private, int>
          %6 = load %5 : int
          %7 = cast %6 : float
          %8 = loop^6 (%9: float[3] = %0) : float {
            store %2, %9
            %10 = elem_ptr %2, %1 : ptr<local, float>
            %11 = load %10 : float
            %12 = lt %11, float(9.0) : bool
            if^11 %12 {
              break^11
            } else {
              break^6 %11
            }
            continue^6
          } step () {
            %13 = elem_ptr %2, %1 : ptr<local, float>
            %14 = load %13 : float
            %15 = add %14, float(1.0) : float
            %16 = var : ptr<local, float[3]>
            store %16, %9
            %17 = elem_ptr %16, %1 : ptr<local, float>
            store %17, %15
            %18 = load %16 : float[3]
            next^6 %18
          }
          %19 = add %4, %7 : float
          %20 = add %19, %8 : float
          return %20
        }
        "#,
    );
}

#[test]
fn an_array_of_constants_is_a_table_on_every_target() {
    check(
        Lang::Hlsl,
        INDICES,
        r#"
        const @known: int[3] in private = const<int[3]>{int(4), int(5), int(6)}
        const @table: float[2] in private = const<float[2]>{float(1.0), float(2.0)}
        fn main(%0/a: float[3], %1/i: uint) -> float {
          %2 = elem_ptr @table, %1 : ptr<private, float>
          %3 = load %2 : float
          %4 = elem_ptr @known, %1 : ptr<private, int>
          %5 = load %4 : int
          %6 = cast %5 : float
          %7 = loop^5 (%8: float[3] = %0) : float {
            %9 = elem %8, %1 : float
            %10 = lt %9, float(9.0) : bool
            if^8 %10 {
              break^8
            } else {
              break^5 %9
            }
            continue^5
          } step () {
            %11 = elem %8, %1 : float
            %12 = add %11, float(1.0) : float
            %13 = with_elem %8, %1, %12 : float[3]
            next^5 %13
          }
          %14 = add %3, %6 : float
          %15 = add %14, %7 : float
          return %15
        }
        "#,
    );
}

fn compute(code: &str) -> String {
    format!(
        "param @out: bytes<rw> in handle\nfn main(%0/id: uint3 sys(SV_DispatchThreadID 0)) -> void {{\n  %1 = load @out : bytes<rw>\n  %2 = swizzle.x %0 : uint\n{code}  return\n}}\nentry compute \"main\" main threads 1 1 1\n"
    )
}

#[test]
fn a_scalar_that_cannot_be_replaced_is_reported() {
    let short = compute(
        "  %3 = cast %2 : uint16_t\n  %4 = mul %3, %3 : uint16_t\n  %5 = cast %4 : uint\n  byte_store %1, uint(0), %5\n",
    );
    let says = |name: &str, lang: &str| format!("the type `{name}` does not exist on {lang}");
    assert_eq!(
        errors(Lang::Wgsl, &short),
        [("E56103".to_string(), says("uint16_t", "wgsl"))]
    );
    assert_eq!(errors(Lang::Metal, &short), []);
    let double = short.replace("uint16_t", "double");
    assert_eq!(
        errors(Lang::Metal, &double),
        [("E55200".to_string(), says("double", "metal"))]
    );
    assert_eq!(errors(Lang::Hlsl, &double), []);
    // What is not used does no harm.
    let unused = compute("  %3 = cast %2 : double\n  byte_store %1, uint(0), %2\n");
    assert_eq!(errors(Lang::Metal, &unused), []);
}

#[test]
fn deep_programs_are_reported_before_they_need_too_much_stack() {
    let mut code = String::new();
    let depth = 400;
    for k in 0..depth {
        code += &format!(
            "  %{} = lt %2, uint({}) : bool\n  if^{} %{} {{\n",
            k + 3,
            k + 7,
            k,
            k + 3
        );
    }
    code += "  byte_store %1, uint(0), %2\n";
    for k in (0..depth).rev() {
        code += &format!("  break^{k} }} else {{ byte_store %1, uint(4), uint({k}) break^{k} }}\n");
    }
    let found = errors(Lang::Hlsl, &compute(&code));
    assert_eq!(found.len(), 1, "{found:?}");

    let mut types = String::from("struct S0 { x: uint }\n");
    for k in 1..150 {
        types += &format!("struct S{k} {{ x: $S{} }}\n", k - 1);
    }
    types += "param @deep: structured<$S149, rw> in handle\n";
    let text = types
        + &compute(
            "  %3 = load @deep : structured<$S149, rw>\n  %4 = buf_ptr %3, %2 : ptr<storage, $S149>\n  %5 = load %4 : $S149\n  store %4, %5\n",
        );
    let found = errors(Lang::Hlsl, &text);
    let why = &found.last().expect("it is refused").1;
    assert!(why.contains("levels deep"), "{found:?}");
}

/// Each level holds the one before twice, so a pass that looks at every member would not come back.
#[test]
fn types_with_too_many_members_are_reported() {
    let doubled = |levels: u32| {
        let mut text = String::from("struct S0 { x: uint, y: uint }\n");
        for k in 1..levels {
            text += &format!("struct S{k} {{ x: $S{0}, y: $S{0} }}\n", k - 1);
        }
        let last = levels - 1;
        text += &format!(
            "fn same(%0: $S{last}) -> $S{last} {{\n  %1 = var : ptr<local, $S{last}>\n  store %1, %0\n  %2 = load %1 : $S{last}\n  return %2\n}}\n"
        );
        text + &compute(&format!(
            "  %3 = call same(zero<$S{last}>) : $S{last}\n  byte_store %1, uint(0), %2\n"
        ))
    };
    for lang in [Lang::Spirv, Lang::Metal, Lang::Hlsl] {
        let why = "slag does not support a type with more than 65536 members yet";
        assert_eq!(
            errors(lang, &doubled(40)),
            [("S0001".to_string(), why.to_string())]
        );
        assert_eq!(errors(lang, &doubled(8)), []);
    }
}

/// The caller may show the errors of several entry points together.
#[test]
fn errors_from_before_do_not_change_the_result() {
    let text = compute("  byte_store %1, uint(0), %2\n");
    let result = |earlier: bool| {
        let (mut m, mut names) = read(&text);
        let platform = Platform::new(Lang::Spirv);
        let mut diags = Diags::new();
        let layouts = slag_layout::assign(&mut m, &platform, &names, &mut diags);
        if earlier {
            diags.push(Diag::unsupported(Span::NONE, "something else"));
        }
        let m = legalize(
            m,
            &layouts,
            &platform,
            &Wishes::NONE,
            &mut names,
            &mut diags,
        )
        .expect("no new error");
        print(&m, &names).to_string()
    };
    assert_eq!(result(true), result(false));
}

#[test]
fn what_has_no_place_in_memory_is_reported_once() {
    let text = r#"
struct All { n: uint, items: float3[] }
param @all: structured<$All, ro> in handle
param @out: structured<uint, rw> in handle
fn main() -> void {
  %1 = load @all : structured<$All, ro>
  %2 = buf_ptr %1, uint(0) : ptr<storage, $All>
  %3 = field_ptr.0 %2 : ptr<storage, uint>
  %4 = load %3 : uint
  %5 = load @out : structured<uint, rw>
  %6 = buf_ptr %5, uint(0) : ptr<storage, uint>
  store %6, %4
  return
}
entry compute "main" main threads 1 1 1
"#;
    let why = "slag does not support an array without a length among other data, unless it is at the end of what a pointer points to, yet";
    assert_eq!(
        errors(Lang::Spirv, text),
        [("S0001".to_string(), why.to_string())]
    );
}

#[test]
fn device_pointers_are_reported_where_there_are_none() {
    let text = r#"
param @roots: structured<ptr<device, uint>, rw> in handle
fn main() -> void {
  %1 = load @roots : structured<ptr<device, uint>, rw>
  %2 = buf_ptr %1, uint(0) : ptr<storage, ptr<device, uint>>
  %3 = load %2 : ptr<device, uint>
  store %3, uint(1)
  return
}
entry compute "main" main threads 1 1 1
"#;
    for (lang, name) in [
        (Lang::Wgsl, "wgsl"),
        (Lang::Hlsl, "hlsl"),
        (Lang::Dxil, "dxil"),
    ] {
        let why = format!("slag does not support pointers to buffers on {name} yet");
        assert_eq!(errors(lang, text), [("S0001".to_string(), why)]);
    }
}

#[test]
fn values_that_are_too_large_to_move_are_reported() {
    let text = r#"
struct Big { all: float4x4[8][8][8][8][8] }
param @raw: bytes<rw> in handle
fn main() -> void {
  %1 = load @raw : bytes<rw>
  %2 = byte_load.4 %1, uint(0) : $Big
  byte_store.4 %1, uint(4), %2
  return
}
entry compute "main" main threads 1 1 1
"#;
    let why = "this copies a value of more than 16384 numbers and vectors at once";
    let error = ("E55204".to_string(), why.to_string());
    assert_eq!(errors(Lang::Spirv, text), [error.clone(), error.clone()]);

    // Instructions that move a whole element have no loop for a long array inside of it.
    let inner = text.replace(
        "all: float4x4[8][8][8][8][8]",
        "n: uint, all: float[1000000]",
    );
    assert_eq!(errors(Lang::Spirv, &inner), [error.clone(), error.clone()]);
    let moved = r#"
struct Big { n: uint, all: float[1000000] }
param @raw: bytes<rw> in handle
param @from: structured<$Big, consume> in handle
param @to: structured<$Big, append> in handle
fn main() -> void {
  %1 = load @from : structured<$Big, consume>
  %2 = buf_consume %1 : $Big
  %3 = field.0 %2 : uint
  %4 = load @raw : bytes<rw>
  byte_store.4 %4, uint(0), %3
  %5 = load @to : structured<$Big, append>
  buf_append %5, %2
  return
}
entry compute "main" main threads 1 1 1
"#;
    assert_eq!(errors(Lang::Hlsl, moved), [error.clone(), error]);
}

/// No byte belongs to them, however many there are.
#[test]
fn an_array_without_data_is_not_moved() {
    let text = r#"
struct Empty { }
struct All { n: uint, none: $Empty[4000000000] }
param @raw: bytes<rw> in handle
fn main() -> void {
  %1 = load @raw : bytes<rw>
  %2 = byte_load.4 %1, uint(0) : $All
  byte_store.4 %1, uint(4), %2
  return
}
entry compute "main" main threads 1 1 1
"#;
    assert_eq!(errors(Lang::Spirv, text), []);
}

/// Code that would use an element stays behind its condition, although there is no element.
#[test]
fn an_element_of_an_empty_array_is_undefined() {
    check(
        Lang::Spirv,
        r#"
fn at(%0/a: float[0], %1/i: int) -> float {
  %2 = var : ptr<local, float[0]>
  %3 = elem_ptr %2, %1 : ptr<local, float>
  store %3, float(1.0)
  %4 = load %3 : float
  %5 = elem %0, %1 : float
  %6 = add %4, %5 : float
  return %6
}
"#,
        r#"
fn at(%0/i: int) -> float {
  %1 = add float(1.0), undef<float> : float
  return %1
}
"#,
    );
}

/// Such a row is not in one piece, so only code that names it can write it.
#[test]
fn a_choice_between_rows_that_are_stored_in_columns_is_reported() {
    let text = r#"
param @all: structured<float2x2c, rw> in handle
fn change(%0/p: ref ptr<storage, float2>) -> void {
  store %0, zero<float2>
  return
}
fn main(%0: uint3 sys(SV_DispatchThreadID 0)) -> void {
  %1 = load @all : structured<float2x2c, rw>
  %2 = buf_ptr %1, uint(0) : ptr<storage, float2x2c>
  %3 = elem_ptr %2, uint(1) : ptr<storage, float2>
  %4 = elem_ptr %2, uint(0) : ptr<storage, float2>
  %5 = eq %0, zero<uint3> : bool3
  %6 = all %5 : bool
  %7 = select %6, %3, %4 : ptr<storage, float2>
  call change(%7)
  return
}
entry compute "main" main threads 1 1 1
"#;
    let why =
        "slag does not support the address of a row of a matrix that is stored by columns yet";
    assert_eq!(
        errors(Lang::Spirv, text),
        [("S0001".to_string(), why.to_string())]
    );
    // An address that is known at last is no problem.
    let known = text.replace("select %6,", "select true,");
    assert_eq!(errors(Lang::Spirv, &known), []);
}

/// Every element is chosen for itself, which no target does for a whole matrix.
#[test]
fn a_choice_between_the_elements_of_matrices_is_made_by_rows() {
    check(
        Lang::Hlsl,
        r#"
fn main(%0/on: bool2x2, %1/a: float2x2, %2/b: float2x2) -> float2x2 {
  %3 = select %0, %1, %2 : float2x2
  return %3
}
"#,
        r#"
        fn main(%0/on: bool2x2, %1/a: float2x2, %2/b: float2x2) -> float2x2 {
          %3 = elem %0, uint(0) : bool2
          %4 = elem %1, uint(0) : float2
          %5 = elem %2, uint(0) : float2
          %6 = select %3, %4, %5 : float2
          %7 = elem %0, uint(1) : bool2
          %8 = elem %1, uint(1) : float2
          %9 = elem %2, uint(1) : float2
          %10 = select %7, %8, %9 : float2
          %11 = make %6, %10 : float2x2
          return %11
        }
        "#,
    );
}

/// The language has them, but no target can express them in these places.
#[test]
fn what_no_target_can_express_is_reported() {
    let main = |declarations: &str, code: &str| {
        format!(
            "{declarations}\nfn main(%0: uint3 sys(SV_DispatchThreadID 0)) -> void {{\n{code}  return\n}}\n\
             entry compute \"main\" main threads 1 1 1\n"
        )
    };
    let only = |lang, text: &str| {
        let all = errors(lang, text);
        assert_eq!(all.len(), 1, "{all:?}");
        all[0].1.clone()
    };
    assert_eq!(
        only(
            Lang::Spirv,
            &main(
                "param @texts: ptr<device, string> in uniform",
                "  %1 = load @texts : ptr<device, string>\n  %2 = load %1 : string\n  printf \"%s\", %2\n",
            )
        ),
        "slag does not support a text that is known only when the shader runs yet"
    );
    // The host puts a pointer and a count there, and not the elements.
    let tail = "struct Tail { n: uint, rest: float[] }
param @k: cbuffer<$Tail> in handle
param @b: structured<float, rw> in handle";
    let read = "  %1 = load @k : cbuffer<$Tail>
  %2 = const_ptr %1 : ptr<uniform, $Tail>
  %3 = field_ptr.1 %2 : ptr<uniform, float[]>
  %4 = elem_ptr %3, uint(1) : ptr<uniform, float>
  %5 = load %4 : float
  %6 = load @b : structured<float, rw>
  %7 = buf_ptr %6, uint(0) : ptr<storage, float>
  store %7, %5
";
    assert_eq!(
        only(Lang::Metal, &main(tail, read)),
        "slag does not support an array without a length among other data on metal yet"
    );
    // The content of a buffer cannot end with one, also when a pointer to the same type can.
    let open = "slag does not support an array without a length among other data, \
                unless it is at the end of what a pointer points to, yet";
    for declarations in [
        "param @k: cbuffer<$Tail> in handle\nparam @b: structured<float, rw> in handle",
        "param @l: ptr<device, $Tail> in uniform\nparam @k: cbuffer<$Tail> in handle\nparam @b: structured<float, rw> in handle",
    ] {
        let text = main(
            &format!("struct Tail {{ n: uint, rest: float[] }}\n{declarations}"),
            read,
        );
        assert_eq!(only(Lang::Spirv, &text), open);
    }
    let nested = "struct Tail { n: uint, rest: float[] }\nstruct Out { first: float, t: $Tail }
param @k: ptr<device, $Out> in uniform\nparam @b: structured<float, rw> in handle";
    let code = "  %1 = load @k : ptr<device, $Out>
  %2 = field_ptr.0 %1 : ptr<device, float>
  %3 = load %2 : float
  %6 = load @b : structured<float, rw>
  %7 = buf_ptr %6, uint(0) : ptr<storage, float>
  store %7, %3
";
    // A struct inside another cannot either, but SPIR-V leaves such arrays out of what a pointer points to.
    assert_eq!(only(Lang::Glsl, &main(nested, code)), open);
    assert_eq!(errors(Lang::Spirv, &main(nested, code)), []);
    let whole = "struct Tail { n: uint, rest: float[] }\nparam @l: ptr<device, $Tail> in uniform";
    let load = "  %1 = load @l : ptr<device, $Tail>\n  %2 = load %1 : $Tail\n  store %1, %2\n";
    let all = errors(Lang::Spirv, &main(whole, load));
    assert_eq!(
        all[0].1,
        "slag does not support an array without a length as a value yet"
    );
    let raw = "struct Tail { n: uint, rest: float[] }\nparam @r: bytes<rw> in handle";
    let load = "  %1 = load @r : bytes<rw>\n  %2 = byte_load %1, uint(0) : $Tail\n  byte_store %1, uint(8), %2\n";
    assert_eq!(
        errors(Lang::Spirv, &main(raw, load))[0].1,
        "slag does not support an array without a length as a value yet"
    );
    let block = "struct All { these: structured<uint, rw>[] }
param @p: block<$All> in handle";
    let write = "  %1 = load @p : block<$All>
  %2 = const_ptr %1 : ptr<uniform, $All>
  %3 = field_ptr.0 %2 : ptr<uniform, structured<uint, rw>[]>
  %4 = elem_ptr %3, uint(1) : ptr<uniform, structured<uint, rw>>
  %5 = load %4 : structured<uint, rw>
  %6 = buf_ptr %5, uint(0) : ptr<storage, uint>
  store %6, uint(1)
";
    assert_eq!(
        only(Lang::Metal, &main(block, write)),
        "slag does not support an array without a length in a parameter block on Metal yet"
    );
}

/// The host can leave out what the core library asks for, but no other target has such textures.
#[test]
fn only_direct3d_notes_how_textures_are_sampled() {
    let text = "param @f: tex<2d, float4, min_mip> in handle
param @t: tex<2d, float4> in handle
param @s: sampler in handle
fn main() -> float4 sys(SV_Target 0) {
  %0 = load @f : tex<2d, float4, min_mip>
  %1 = load @t : tex<2d, float4>
  %2 = load @s : sampler
  tex_feedback.level %0, %1, %2, zero<float2>, float(0.0)
  return zero<float4>
}
entry fragment \"main\" main
";
    let what = "only Direct3D has textures that note how others are sampled";
    for lang in [Lang::Spirv, Lang::Glsl, Lang::Metal, Lang::Wgsl] {
        let all = errors(lang, text);
        assert_eq!(all, [("E41400".into(), what.into())], "{lang:?}");
    }
    assert_eq!(errors(Lang::Dxil, text), []);
}

/// Generic code has such parameters. They take up no place, and there is nothing in them to read or write.
#[test]
fn a_parameter_without_data_vanishes() {
    let text = |code: &str| {
        format!(
            r#"
struct Empty {{ }}
struct Outer {{ e: $Empty, all: $Empty[2] }}
param @loose: $Outer in uniform
param @unused: cbuffer<$Empty> in handle
param @k: cbuffer<$Outer> in handle
param @list: structured<$Outer, rw> in handle
param @many: structured<$Empty, rw>[] in handle
param @out: structured<uint, rw> in handle
fn main(%0: uint3 sys(SV_DispatchThreadID 0)) -> void {{
  %1 = swizzle.x %0 : uint
{code}
  %40 = load @out : structured<uint, rw>
  %41 = buf_ptr %40, uint(0) : ptr<storage, uint>
  store %41, %1
  return
}}
entry compute "main" main threads 1 1 1
"#
        )
    };
    let quiet = text(
        "  %2 = load @k : cbuffer<$Outer>
  %3 = const_ptr %2 : ptr<uniform, $Outer>
  %4 = field_ptr.1 %3 : ptr<uniform, $Empty[2]>
  %5 = elem_ptr %4, %1 : ptr<uniform, $Empty>
  %6 = load %5 : $Empty
  %7 = load @loose : $Outer
  %8 = load @list : structured<$Outer, rw>
  %9 = buf_ptr %8, %1 : ptr<storage, $Outer>
  store %9, %7
  %10 = field_ptr.0 %9 : ptr<storage, $Empty>
  store %10, %6
  %11 = elem_ptr @many, %1 : ptr<handle, structured<$Empty, rw>>
  %12 = load %11 : structured<$Empty, rw>
  %13 = buf_ptr %12, %1 : ptr<storage, $Empty>
  store %13, %6",
    );
    for lang in [Lang::Spirv, Lang::Hlsl, Lang::Metal, Lang::Wgsl] {
        let (m, names) = legal(lang, &quiet);
        let params = m
            .globals
            .iter()
            .filter(|(_, g)| g.kind == GlobalKind::Param);
        let left: Vec<_> = params.map(|(_, g)| names.get(g.name)).collect();
        assert_eq!(left, ["out"], "{lang:?}");
        let ops = m.funcs.iter().map(|(_, f)| f.body.insts.len());
        assert!(ops.sum::<usize>() < 10, "{}", print(&m, &names));
    }
    let length = text("  %2 = load @list : structured<$Outer, rw>\n  %3 = buf_len %2 : uint");
    let used = length.replace("store %41, %1", "store %41, %3");
    assert_eq!(
        errors(Lang::Spirv, &used)[0].1,
        "slag does not support the length or the counter of a buffer without any data yet"
    );
}

/// Languages without empty structs lose the field, and the numbers of the ones behind it change also in memory that threads share.
#[test]
fn fields_behind_one_without_content_keep_their_values() {
    check(
        Lang::Glsl,
        r#"
struct Empty { }
struct Slot { nothing: $Empty, count: uint, sum: uint }
shared @slot: $Slot in shared
fn main() -> void {
  %0 = field_ptr.2 @slot : ptr<shared, uint>
  store %0, uint(7)
  return
}
"#,
        r#"
struct Slot { count: uint, sum: uint }
shared @slot: $Slot in shared
fn main() -> void {
  %0 = field_ptr.1 @slot : ptr<shared, uint>
  store %0, uint(7)
  return
}
"#,
    );
}

/// The code of a block counts its arguments, so one without data leaves something in its place.
#[test]
fn a_block_keeps_the_numbers_of_its_arguments() {
    check(
        Lang::Spirv,
        r#"
struct Empty { }
struct Both { e: $Empty, x: int }
fn main(%0: $Empty, %1: $Both, %2: ptr<local, $Both>) -> int {
  %3 = asm "OpStore &1 $0; result = OpCopyObject $$2 $3" %0, %2, undef<$Both>, %1 : $Both
  %4 = field.1 %3 : int
  return %4
}
entry compute "main" main threads 1 1 1
"#,
        r#"
struct Both { x: int }
fn main(%0: $Both, %1: ptr<local, $Both>) -> int {
  %2 = asm "OpStore &1 $0; result = OpCopyObject $$2 $3" undef<void>, %1, undef<$Both>, %0 : $Both
  %3 = field.0 %2 : int
  return %3
}
entry compute "main" main threads 1 1 1
"#,
    );
}
