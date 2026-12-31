//! Numbers inside of lists and structs that compilers behind slag's output do not keep right.

mod common;

use common::*;
use slag_ir::*;
use slag_passes::*;

fn settled(m: &Module<Mono>, lang: Lang) -> Module<Mono> {
    let mut m = m.clone();
    inside::settle(&mut m, &Platform::new(lang));
    m
}
fn check(lang: Lang, text: &str, expected: &str) {
    let (m, names) = read(text);
    let m = settled(&m, lang);
    assert_valid(&m, &names, "what lies inside of lists and structs");
    expect(print(&m, &names).as_ref(), expected);
}
fn check_kept(langs: &[Lang], text: &str) {
    let (m, names) = read(text);
    for &lang in langs {
        check(lang, text, print(&m, &names).as_ref());
    }
}

#[test]
fn random_programs_compute_the_same() {
    for (lists, lang) in [(0, Lang::Spirv), (40, Lang::Glsl), (0, Lang::Wgsl)] {
        // Only whole variables are handed to functions by now.
        let options = random::Options {
            lists,
            part_arguments: false,
            ..Default::default()
        };
        let (mut all, mut changed) = (0, 0);
        check_sizes(options, |m, _| {
            let mut m = m.clone();
            // The test calls this function itself.
            let last = FuncId(m.funcs.len() as u32 - 1);
            m.funcs[last].inline = Inline::Exported(!0);
            let new = settled(&m, lang);
            all += 1;
            changed += usize::from(new.types.len() > m.types.len());
            Some(new)
        });
        assert!(changed > all / 4, "only {changed} of {all} have such lists");
    }
}

/// Each place where a truth value goes into something or comes out of it.
#[test]
fn truth_values_are_numbers_inside() {
    let text = "
        struct Flags { one: bool, some: bool3, list: bool[2] }
        fn main(%0/x: uint, %1/c: bool, %2/v: bool3) -> bool {
          %3/f = var : ptr<local, $Flags>
          %4 = make %1, true : bool[2]
          %5 = make %1, %2, %4 : $Flags
          store %3, %5
          %6 = field_ptr.0 %3 : ptr<local, bool>
          store %6, false
          %7 = field_ptr.1 %3 : ptr<local, bool3>
          store_swizzle.xz %7, const<bool2>{ true, false }
          %8 = elem_ptr %7, %0 : ptr<local, bool>
          store %8, %1
          %9 = load %8 : bool
          %10 = load %7 : bool3
          %11 = elem %10, %0 : bool
          %12 = load %3 : $Flags
          %13 = field.0 %12 : bool
          %14 = field.2 %12 : bool[2]
          %15 = elem %14, %0 : bool
          %16 = with_elem %14, int(1), %11 : bool[2]
          %17 = with_field.2 %12, %16 : $Flags
          store %3, %17
          %18 = select %9, %13, %15 : bool
          return %18
        }
        ";
    for lang in [Lang::Spirv, Lang::Glsl, Lang::Wgsl] {
        check(
            lang,
            text,
            "
            struct Flags#0 { one: bool, some: bool3, list: bool[2] }
            struct Flags#1 { one: uint, some: uint4, list: uint[2] }
            fn main(%0/x: uint, %1/c: bool, %2/v: bool3) -> bool {
              %3/f = var : ptr<local, $Flags#1>
              %4 = cast %1 : uint
              %5 = make %4, uint(1) : uint[2]
              %6 = cast %1 : uint
              %7 = cast %2 : uint3
              %8 = make %7, uint(0) : uint4
              %9 = make %6, %8, %5 : $Flags#1
              store %3, %9
              %10 = field_ptr.0 %3 : ptr<local, uint>
              store %10, uint(0)
              %11 = field_ptr.1 %3 : ptr<local, uint4>
              store_swizzle.xz %11, const<uint2>{uint(1), uint(0)}
              %12 = elem_ptr %11, %0 : ptr<local, uint>
              %13 = cast %1 : uint
              store %12, %13
              %14 = load %12 : uint
              %15 = cast %14 : bool
              %16 = load %11 : uint4
              %17 = swizzle.xyz %16 : uint3
              %18 = cast %17 : bool3
              %19 = elem %18, %0 : bool
              %20 = load %3 : $Flags#1
              %21 = field.0 %20 : uint
              %22 = cast %21 : bool
              %23 = field.2 %20 : uint[2]
              %24 = elem %23, %0 : uint
              %25 = cast %24 : bool
              %26 = cast %19 : uint
              %27 = with_elem %23, int(1), %26 : uint[2]
              %28 = with_field.2 %20, %27 : $Flags#1
              store %3, %28
              %29 = select %15, %22, %25 : bool
              return %29
            }
            ",
        );
    }
}

/// One truth value in a struct is right everywhere, and so is what lies in nothing.
#[test]
fn single_truth_values_stay() {
    check_kept(
        &[Lang::Spirv, Lang::Glsl],
        "
        struct Maybe { is: bool, value: uint }
        fn main(%0/x: uint, %1/v: bool3) -> bool3 {
          %2/m = var : ptr<local, $Maybe>
          %3 = elem %1, %0 : bool
          %4 = make %3, %0 : $Maybe
          store %2, %4
          %5/w = var : ptr<local, bool3>
          store %5, %1
          %6 = load %5 : bool3
          return %6
        }
        ",
    );
}

/// Only SPIRV-Cross needs numbers in structs, and it does not see WGSL.
#[test]
fn wgsl_keeps_truth_values_outside_of_lists() {
    check_kept(
        &[Lang::Wgsl],
        "
        struct Flags { one: bool, some: bool3 }
        fn main(%0/x: uint, %1/v: bool3) -> bool {
          %2/f = var : ptr<local, $Flags>
          %3 = elem %1, %0 : bool
          %4 = make %3, %1 : $Flags
          store %2, %4
          %5 = field_ptr.1 %2 : ptr<local, bool3>
          %6 = load %5 : bool3
          %7 = elem %6, %0 : bool
          return %7
        }
        ",
    );
}

/// The other languages have truth values in structs, or nobody reads what slag writes in between.
#[test]
fn other_targets_keep_truth_values() {
    check_kept(
        &[Lang::Metal, Lang::Hlsl, Lang::Dxil],
        "
        struct Flags { some: bool2, list: bool[2] }
        fn main(%0/x: uint, %1/c: bool) -> bool {
          %2/f = var : ptr<local, $Flags>
          store %2, const<$Flags>{ const<bool2>{true, false}, const<bool[2]>{false, true} }
          %3 = field_ptr.1 %2 : ptr<local, bool[2]>
          %4 = elem_ptr %3, %0 : ptr<local, bool>
          store %4, %1
          %5 = load %4 : bool
          return %5
        }
        ",
    );
}

/// The numbers of a constant have to change with its type, also where a variable of the program starts with it.
#[test]
fn constants_take_the_new_form() {
    check(
        Lang::Spirv,
        "
        struct Flags { some: bool2, rows: bool3[2] }
        static @all: $Flags in private = const<$Flags>{ const<bool2>{true, false}, const<bool3[2]>{const<bool3>{true, true, false}, zero<bool3>} }
        const @table: bool[3] in private = const<bool[3]>{true, false, true}
        fn main(%0/x: uint) -> bool {
          %1 = elem_ptr @table, %0 : ptr<private, bool>
          %2 = load %1 : bool
          %3/f = var : ptr<local, $Flags>
          store %3, const<$Flags>{ const<bool2>{false, true}, zero<bool3[2]> }
          %4 = field_ptr.1 @all : ptr<private, bool3[2]>
          %5 = elem_ptr %4, %0 : ptr<private, bool3>
          store %5, const<bool3>{ false, true, true }
          %6 = elem_ptr %5, uint(2) : ptr<private, bool>
          %7 = load %6 : bool
          %8 = select %7, %2, true : bool
          return %8
        }
        ",
        "
        struct Flags#0 { some: bool2, rows: bool3[2] }
        struct Flags#1 { some: uint2, rows: uint4[2] }
        static @all: $Flags#1 in private = const<$Flags#1>{const<uint2>{uint(1), uint(0)}, const<uint4[2]>{const<uint4>{uint(1), uint(1), uint(0), uint(0)}, zero<uint4>}}
        const @table: bool[3] in private = const<bool[3]>{true, false, true}
        fn main(%0/x: uint) -> bool {
          %1 = elem_ptr @table, %0 : ptr<private, bool>
          %2 = load %1 : bool
          %3/f = var : ptr<local, $Flags#1>
          store %3, const<$Flags#1>{const<uint2>{uint(0), uint(1)}, zero<uint4[2]>}
          %4 = field_ptr.1 @all : ptr<private, uint4[2]>
          %5 = elem_ptr %4, %0 : ptr<private, uint4>
          store %5, const<uint4>{uint(0), uint(1), uint(1), uint(0)}
          %6 = elem_ptr %5, uint(2) : ptr<private, uint>
          %7 = load %6 : uint
          %8 = cast %7 : bool
          %9 = select %8, %2, true : bool
          return %9
        }
        ",
    );
}

/// The fourth number is always zero, and nothing in the source can reach it.
#[test]
fn vectors_of_three_get_a_fourth_number() {
    let text = "
        struct Ray { from: float3, to: float3, at: float[2] }
        fn main(%0/x: uint, %1/v: float3) -> float3 {
          %2/r = var : ptr<local, $Ray>
          store %2, const<$Ray>{ const<float3>{float(0), float(1), float(0)}, zero<float3>, const<float[2]>{float(1), float(2)} }
          %3 = field_ptr.0 %2 : ptr<local, float3>
          store %3, %1
          %4 = field_ptr.1 %2 : ptr<local, float3>
          store_swizzle.zx %4, const<float2>{ float(3), float(4) }
          %5 = elem_ptr %4, %0 : ptr<local, float>
          store %5, float(5)
          %6 = field_ptr.2 %2 : ptr<local, float[2]>
          %7 = elem_ptr %6, %0 : ptr<local, float>
          %8 = load %7 : float
          %9 = load %4 : float3
          %10 = make %8, %9 : float4
          %11 = swizzle.xyw %10 : float3
          return %11
        }
        ";
    for lang in [Lang::Spirv, Lang::Glsl, Lang::Wgsl] {
        check(
            lang,
            text,
            "
            struct Ray#0 { from: float3, to: float3, at: float[2] }
            struct Ray#1 { from: float4, to: float4, at: float[2] }
            fn main(%0/x: uint, %1/v: float3) -> float3 {
              %2/r = var : ptr<local, $Ray#1>
              store %2, const<$Ray#1>{const<float4>{float(0.0), float(1.0), float(0.0), float(0.0)}, zero<float4>, const<float[2]>{float(1.0), float(2.0)}}
              %3 = field_ptr.0 %2 : ptr<local, float4>
              %4 = make %1, float(0.0) : float4
              store %3, %4
              %5 = field_ptr.1 %2 : ptr<local, float4>
              store_swizzle.zx %5, const<float2>{float(3.0), float(4.0)}
              %6 = elem_ptr %5, %0 : ptr<local, float>
              store %6, float(5.0)
              %7 = field_ptr.2 %2 : ptr<local, float[2]>
              %8 = elem_ptr %7, %0 : ptr<local, float>
              %9 = load %8 : float
              %10 = load %5 : float4
              %11 = swizzle.xyz %10 : float3
              %12 = make %9, %11 : float4
              %13 = swizzle.xyw %12 : float3
              return %13
            }
            ",
        );
    }
    check_kept(&[Lang::Metal, Lang::Hlsl, Lang::Dxil], text);
}

/// A variable of its own has nothing behind it, and constants in which a shader only looks for something are never copied.
#[test]
fn vectors_of_three_stay_without_a_copy() {
    check_kept(
        &[Lang::Spirv, Lang::Glsl, Lang::Wgsl],
        "
        struct Pair { a: float3, b: float3 }
        const @table: float3[2] in private = const<float3[2]>{const<float3>{float(0), float(1), float(0)}, zero<float3>}
        fn main(%0/x: uint, %1/v: float3) -> $Pair {
          %2 = elem_ptr @table, %0 : ptr<private, float3>
          %3 = load %2 : float3
          %4/w = var : ptr<local, float3>
          store %4, %1
          %5 = elem_ptr %4, %0 : ptr<local, float>
          store %5, float(1)
          %6 = load %4 : float3
          %7 = make %3, %6 : $Pair
          return %7
        }
        ",
    );
}

/// What a host or another shader reads has the form that the reflection shows.
#[test]
fn types_that_others_see_stay() {
    check_kept(
        &[Lang::Spirv, Lang::Glsl, Lang::Wgsl],
        "
        struct Item [std430 size 32 align 16] { v: float3 @0, w: float3 @16 }
        param @items: structured<$Item, rw, std430> in handle bind(descriptor 0 0)
        fn give(%0/x: uint, %1/rows: float3[2], %2/set: bool[3]) -> float3 export 65535 {
          %3/copy = var : ptr<local, float3[2]>
          store %3, %1
          %4 = elem_ptr %3, %0 : ptr<local, float3>
          %5 = load %4 : float3
          %6 = load @items : structured<$Item, rw, std430>
          %7 = buf_ptr %6, %0 : ptr<storage, $Item>
          %8 = field_ptr.1 %7 : ptr<storage, float3>
          store %8, %5
          %9 = elem %2, %0 : bool
          %10 = select %9, %5, zero<float3> : float3
          return %10
        }
        ",
    );
}

/// What a type needs in the file says nothing about what is in it. But a type that the target has already declared stays, and so do the types of its fields wherever they are.
#[test]
fn only_types_of_the_target_stay() {
    let text = |words: &str| {
        format!(
            "
        struct Pair {words}{{ a: float3[1], b: float3[1] }}
        fn main(%0/v: float3) -> float3 {{
          %1 = make %0 : float3[1]
          %2 = make %1, %1 : $Pair
          %3 = elem.0 %1, uint(0) : float3
          %4 = field.1 %2 : float3[1]
          %5 = elem %4, uint(0) : float3
          %6 = add %3, %5 : float3
          return %6
        }}
        "
        )
    };
    let langs = [Lang::Spirv, Lang::Glsl, Lang::Wgsl];
    check_kept(&langs, &text("native \"Pair\" "));
    for lang in langs {
        let new = |words: &str| {
            let (m, names) = read(&text(words));
            let m = settled(&m, lang);
            assert_valid(&m, &names, "a struct with words for its file");
            print(&m, &names).as_ref().replace(words, "")
        };
        let words = "glsl_extension \"GL_EXT_shader_16bit_storage\" ";
        assert!(new("").contains("float4[1]"), "{}", new(""));
        assert_eq!(new(words), new(""));
    }
}
