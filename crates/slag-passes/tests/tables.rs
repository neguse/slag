//! Tables of constants, in which a program finds its way by an index.

mod common;

use common::*;
use slag_base::{Diags, Names};
use slag_ir::*;
use slag_passes::*;

/// Every language that Apple's compiler gets, some of them through a converter.
const TRANSLATED: [Lang; 4] = [Lang::Metal, Lang::Spirv, Lang::Wgsl, Lang::Glsl];

fn check_split(text: &str, expected: &str) {
    for lang in TRANSLATED {
        check_split_for(lang, text, expected);
    }
}
fn check_split_for(lang: Lang, text: &str, expected: &str) {
    let (mut m, mut names) = read(text);
    let mut diags = Diags::new();
    tables::split_tables(&mut m, &Platform::new(lang), &mut names, &mut diags).unwrap();
    assert_valid(&m, &names, "splitting");
    expect(print(&m, &names).as_ref(), expected);
}
/// Compares what is left when constants have been followed and what nobody needs is gone.
fn check_followed(text: &str, expected: &str) {
    let (mut m, mut names) = read(text);
    tables::fix_statics(&mut m);
    tables::follow_constants(&mut m, &mut names);
    assert_valid(&m, &names, "following constants");
    let (mut t, funcs) = split(&mut m);
    for (_, f) in funcs.iter_mut() {
        clean(&mut f.body, &mut t);
    }
    expect(print(&m, &names).as_ref(), expected);
}

/// Checks a program in which nothing can be followed.
fn check_kept(text: &str) {
    let (mut m, mut names) = read(text);
    let before = print(&m, &names);
    tables::fix_statics(&mut m);
    tables::follow_constants(&mut m, &mut names);
    expect(print(&m, &names).as_ref(), before.as_ref());
}

/// Follows constants through variables, and makes lists of the tables that are left.
fn followed(lang: Lang, m: &Module<Mono>, names: &mut Names) -> Module<Mono> {
    let mut m = m.clone();
    tables::fix_statics(&mut m);
    tables::follow_constants(&mut m, names);
    let mut diags = Diags::new();
    tables::split_tables(&mut m, &Platform::new(lang), names, &mut diags).unwrap();
    m
}

#[test]
fn random_programs_compute_the_same() {
    // Only with little else between them do many stores of the same variable meet.
    for (lists, lang) in [(40, Lang::Metal), (85, Lang::Spirv)] {
        let options = random::Options {
            lists,
            ..Default::default()
        };
        check_sizes(options, |m, names| Some(followed(lang, m, names)));
    }
}

#[test]
fn the_rows_of_a_table_come_one_after_the_other() {
    check_split(
        "
        const @k: half[3][2] in private = const<half[3][2]>{
          const<half[3]>{half(1.0), half(2.0), half(3.0)},
          const<half[3]>{half(4.0), half(5.0), half(6.0)}
        }
        fn get(%0/i: uint, %1/j: int) -> half {
          %2 = elem_ptr @k, %0 : ptr<private, half[3]>
          %3 = elem_ptr %2, %1 : ptr<private, half>
          %4 = load %3 : half
          return %4
        }
        ",
        "
        const @k#0: half[3][2] in private = const<half[3][2]>{const<half[3]>{half(1.0), half(2.0), half(3.0)}, const<half[3]>{half(4.0), half(5.0), half(6.0)}}
        const @k#1: half[6] in private = const<half[6]>{half(1.0), half(2.0), half(3.0), half(4.0), half(5.0), half(6.0)}
        fn get(%0/i: uint, %1/j: int) -> half {
          %2 = cast %1 : uint
          %3 = mul %0, uint(3) : uint
          %4 = add %3, %2 : uint
          %5 = elem_ptr @k#1, %4 : ptr<private, half>
          %6 = load %5 : half
          return %6
        }
        ",
    );
}

#[test]
fn every_field_gets_a_list_of_its_own() {
    check_split(
        "
        struct Bone { flags: bool2[2], weight: half, at: float3 }
        const @bones: $Bone[2] in private = const<$Bone[2]>{
          const<$Bone>{const<bool2[2]>{const<bool2>{true, false}, const<bool2>{false, true}}, half(1.0), const<float3>{float(1.0), float(2.0), float(3.0)}},
          const<$Bone>{const<bool2[2]>{const<bool2>{true, true}, const<bool2>{false, true}}, half(1.0), const<float3>{float(4.0), float(5.0), float(6.0)}}
        }
        fn get(%0/i: uint) -> float {
          %1 = elem_ptr @bones, %0 : ptr<private, $Bone>
          %2 = field_ptr.0 %1 : ptr<private, bool2[2]>
          %3 = elem_ptr %2, uint(1) : ptr<private, bool2>
          %4 = elem_ptr %3, %0 : ptr<private, bool>
          %5 = load %4 : bool
          %6 = field_ptr.1 %1 : ptr<private, half>
          %7 = load %6 : half
          %8 = field_ptr.2 %1 : ptr<private, float3>
          %9 = load %8 : float3
          %10 = swizzle.y %9 : float
          %11 = cast %7 : float
          %12 = add %10, %11 : float
          %13 = select %5, %12, float(0.0) : float
          return %13
        }
        ",
        "
        struct Bone { flags: bool2[2], weight: half, at: float3 }
        const @bones: $Bone[2] in private = const<$Bone[2]>{const<$Bone>{const<bool2[2]>{const<bool2>{true, false}, const<bool2>{false, true}}, half(1.0), const<float3>{float(1.0), float(2.0), float(3.0)}}, const<$Bone>{const<bool2[2]>{const<bool2>{true, true}, const<bool2>{false, true}}, half(1.0), const<float3>{float(4.0), float(5.0), float(6.0)}}}
        const @bones_flags: bool2[4] in private = const<bool2[4]>{const<bool2>{true, false}, const<bool2>{false, true}, const<bool2>{true, true}, const<bool2>{false, true}}
        const @bones_at: float3[2] in private = const<float3[2]>{const<float3>{float(1.0), float(2.0), float(3.0)}, const<float3>{float(4.0), float(5.0), float(6.0)}}
        fn get(%0/i: uint) -> float {
          %1 = mul %0, uint(2) : uint
          %2 = add %1, uint(1) : uint
          %3 = elem_ptr @bones_flags, %2 : ptr<private, bool2>
          %4 = elem_ptr %3, %0 : ptr<private, bool>
          %5 = load %4 : bool
          %6 = elem_ptr @bones_at, %0 : ptr<private, float3>
          %7 = load %6 : float3
          %8 = swizzle.y %7 : float
          %9 = cast half(1.0) : float
          %10 = add %8, %9 : float
          %11 = select %5, %10, float(0.0) : float
          return %11
        }
        ",
    );
}

#[test]
fn a_row_that_is_used_as_a_whole_is_put_together() {
    check_split(
        "
        struct Row { a: half[2], b: float }
        const @rows: $Row[2] in private = const<$Row[2]>{
          const<$Row>{const<half[2]>{half(1.0), half(2.0)}, float(3.0)},
          const<$Row>{const<half[2]>{half(4.0), half(5.0)}, float(6.0)}
        }
        const @long: uint8_t[20][2] in private = const<uint8_t[20][2]>{
          zero<uint8_t[20]>,
          const<uint8_t[20]>{uint8_t(1), uint8_t(2), uint8_t(3), uint8_t(4), uint8_t(5), uint8_t(6), uint8_t(7), uint8_t(8), uint8_t(9), uint8_t(10), uint8_t(11), uint8_t(12), uint8_t(13), uint8_t(14), uint8_t(15), uint8_t(16), uint8_t(17), uint8_t(18), uint8_t(19), uint8_t(20)}
        }
        fn row(%0/i: uint) -> $Row {
          %1 = elem_ptr @rows, %0 : ptr<private, $Row>
          %2 = load %1 : $Row
          return %2
        }
        fn long_row(%0/i: uint) -> uint8_t[20] {
          %1 = elem_ptr @long, %0 : ptr<private, uint8_t[20]>
          %2 = load %1 : uint8_t[20]
          return %2
        }
        ",
        "
        struct Row { a: half[2], b: float }
        const @rows: $Row[2] in private = const<$Row[2]>{const<$Row>{const<half[2]>{half(1.0), half(2.0)}, float(3.0)}, const<$Row>{const<half[2]>{half(4.0), half(5.0)}, float(6.0)}}
        const @long#1: uint8_t[20][2] in private = const<uint8_t[20][2]>{zero<uint8_t[20]>, const<uint8_t[20]>{uint8_t(1), uint8_t(2), uint8_t(3), uint8_t(4), uint8_t(5), uint8_t(6), uint8_t(7), uint8_t(8), uint8_t(9), uint8_t(10), uint8_t(11), uint8_t(12), uint8_t(13), uint8_t(14), uint8_t(15), uint8_t(16), uint8_t(17), uint8_t(18), uint8_t(19), uint8_t(20)}}
        const @rows_a: half[4] in private = const<half[4]>{half(1.0), half(2.0), half(4.0), half(5.0)}
        const @rows_b: float[2] in private = const<float[2]>{float(3.0), float(6.0)}
        const @long#4: uint8_t[40] in private = const<uint8_t[40]>{uint8_t(0), uint8_t(0), uint8_t(0), uint8_t(0), uint8_t(0), uint8_t(0), uint8_t(0), uint8_t(0), uint8_t(0), uint8_t(0), uint8_t(0), uint8_t(0), uint8_t(0), uint8_t(0), uint8_t(0), uint8_t(0), uint8_t(0), uint8_t(0), uint8_t(0), uint8_t(0), uint8_t(1), uint8_t(2), uint8_t(3), uint8_t(4), uint8_t(5), uint8_t(6), uint8_t(7), uint8_t(8), uint8_t(9), uint8_t(10), uint8_t(11), uint8_t(12), uint8_t(13), uint8_t(14), uint8_t(15), uint8_t(16), uint8_t(17), uint8_t(18), uint8_t(19), uint8_t(20)}
        fn row(%0/i: uint) -> $Row {
          %1 = mul %0, uint(2) : uint
          %2 = elem_ptr @rows_a, %1 : ptr<private, half>
          %3 = load %2 : half
          %4 = mul %0, uint(2) : uint
          %5 = add %4, uint(1) : uint
          %6 = elem_ptr @rows_a, %5 : ptr<private, half>
          %7 = load %6 : half
          %8 = make %3, %7 : half[2]
          %9 = elem_ptr @rows_b, %0 : ptr<private, float>
          %10 = load %9 : float
          %11 = make %8, %10 : $Row
          return %11
        }
        fn long_row(%0/i: uint) -> uint8_t[20] {
          %1 = var : ptr<local, uint8_t[20]>
          loop^1 (%2: uint = uint(0)) {
            %3 = lt %2, uint(20) : bool
            if^3 %3 {
              break^3
            } else {
              break^1
            }
            %4 = mul %0, uint(20) : uint
            %5 = add %4, %2 : uint
            %6 = elem_ptr @long#4, %5 : ptr<private, uint8_t>
            %7 = load %6 : uint8_t
            %8 = elem_ptr %1, %2 : ptr<local, uint8_t>
            store %8, %7
            continue^1
          } step () {
            %9 = add %2, uint(1) : uint
            next^1 %9
          }
          %10 = load %1 : uint8_t[20]
          return %10
        }
        ",
    );
}

#[test]
fn a_table_that_was_read_as_a_whole_is_searched_in_the_lists_too() {
    check_split(
        "
        const @k: bool[2][2] in private = const<bool[2][2]>{const<bool[2]>{true, false}, const<bool[2]>{true, true}}
        fn all_of(%0/k: bool[2][2]) -> bool {
          %1 = elem %0, uint(0) : bool[2]
          %2 = elem %1, uint(1) : bool
          return %2
        }
        fn get(%0/i: uint) -> bool {
          %1 = load @k : bool[2][2]
          %2 = elem %1, %0 : bool[2]
          %3 = elem %2, %0 : bool
          %4 = call all_of(%1) : bool
          %5 = and %3, %4 : bool
          return %5
        }
        ",
        "
        const @k#0: bool[2][2] in private = const<bool[2][2]>{const<bool[2]>{true, false}, const<bool[2]>{true, true}}
        const @k#1: bool[4] in private = const<bool[4]>{true, false, true, true}
        fn all_of(%0/k: bool[2][2]) -> bool {
          %1 = elem %0, uint(0) : bool[2]
          %2 = elem %1, uint(1) : bool
          return %2
        }
        fn get(%0/i: uint) -> bool {
          %1 = load @k#0 : bool[2][2]
          %2 = mul %0, uint(2) : uint
          %3 = add %2, %0 : uint
          %4 = elem_ptr @k#1, %3 : ptr<private, bool>
          %5 = load %4 : bool
          %6 = call all_of(%1) : bool
          %7 = and %5, %6 : bool
          return %7
        }
        ",
    );
}

/// What Apple's compiler reads rightly stays as it is written.
#[test]
fn other_tables_stay() {
    let text = "
        struct Small { a: half, b: half }
        const @list: half[3] in private = const<half[3]>{half(1.0), half(2.0), half(3.0)}
        const @wide: float[2][2] in private = const<float[2][2]>{const<float[2]>{float(1.0), float(2.0)}, const<float[2]>{float(3.0), float(4.0)}}
        const @zeros: half[2][2] in private = zero<half[2][2]>
        const @known: $Small[2] in private = const<$Small[2]>{const<$Small>{half(1.0), half(2.0)}, const<$Small>{half(3.0), half(4.0)}}
        fn get(%0/i: uint) -> float {
          %1 = elem_ptr @list, %0 : ptr<private, half>
          %2 = load %1 : half
          %3 = elem_ptr @wide, %0 : ptr<private, float[2]>
          %4 = elem_ptr %3, %0 : ptr<private, float>
          %5 = load %4 : float
          %6 = elem_ptr @zeros, %0 : ptr<private, half[2]>
          %7 = elem_ptr %6, %0 : ptr<private, half>
          %8 = load %7 : half
          %9 = elem_ptr @known, uint(1) : ptr<private, $Small>
          %10 = field_ptr.1 %9 : ptr<private, half>
          %11 = load %10 : half
          %12 = add %2, %8 : half
          %13 = add %12, %11 : half
          %14 = cast %13 : float
          %15 = add %14, %5 : float
          return %15
        }
        ";
    let (m, names) = read(text);
    check_split(text, print(&m, &names).as_ref());
}

/// SPIRV-Cross would put a list of structs into a variable, where Apple's compiler loses numbers of any size.
#[test]
fn converters_get_no_tables_of_structs() {
    let text = "
        struct Lone { x: float }
        struct Pair { at: float2, all: float[2] }
        const @lone: $Lone[2][2] in private = const<$Lone[2][2]>{const<$Lone[2]>{zero<$Lone>, zero<$Lone>}, const<$Lone[2]>{zero<$Lone>, const<$Lone>{float(1.0)}}}
        const @pair: $Pair in private = const<$Pair>{const<float2>{float(1.0), float(2.0)}, const<float[2]>{float(3.0), float(4.0)}}
        fn get(%0/i: uint, %1/k: uint) -> float {
          %2 = elem_ptr @lone, %0 : ptr<private, $Lone[2]>
          %3 = elem_ptr %2, %1 : ptr<private, $Lone>
          %4 = field_ptr.0 %3 : ptr<private, float>
          %5 = load %4 : float
          %6 = field_ptr.1 @pair : ptr<private, float[2]>
          %7 = elem_ptr %6, %0 : ptr<private, float>
          %8 = load %7 : float
          %9 = add %5, %8 : float
          return %9
        }
        ";
    let (m, names) = read(text);
    for lang in [Lang::Metal, Lang::Wgsl] {
        check_split_for(lang, text, print(&m, &names).as_ref());
    }
    let split = "
        struct Lone { x: float }
        struct Pair { at: float2, all: float[2] }
        const @lone: $Lone[2][2] in private = const<$Lone[2][2]>{const<$Lone[2]>{zero<$Lone>, zero<$Lone>}, const<$Lone[2]>{zero<$Lone>, const<$Lone>{float(1.0)}}}
        const @pair: $Pair in private = const<$Pair>{const<float2>{float(1.0), float(2.0)}, const<float[2]>{float(3.0), float(4.0)}}
        const @lone_x: float[4] in private = const<float[4]>{float(0.0), float(0.0), float(0.0), float(1.0)}
        const @pair_all: float[2] in private = const<float[2]>{float(3.0), float(4.0)}
        fn get(%0/i: uint, %1/k: uint) -> float {
          %2 = mul %0, uint(2) : uint
          %3 = add %2, %1 : uint
          %4 = elem_ptr @lone_x, %3 : ptr<private, float>
          %5 = load %4 : float
          %6 = field_ptr.1 @pair : ptr<private, float[2]>
          %7 = elem_ptr @pair_all, %0 : ptr<private, float>
          %8 = load %7 : float
          %9 = add %5, %8 : float
          return %9
        }
        ";
    for lang in [Lang::Spirv, Lang::Glsl] {
        check_split_for(lang, text, split);
    }
}

/// The compiler of Direct3D makes one list of the rows itself.
#[test]
fn direct3d_keeps_its_tables() {
    let text = "
        const @k: half[2][2] in private = const<half[2][2]>{const<half[2]>{half(1.0), half(2.0)}, const<half[2]>{half(3.0), half(4.0)}}
        fn get(%0/i: uint) -> half {
          %1 = elem_ptr @k, %0 : ptr<private, half[2]>
          %2 = elem_ptr %1, %0 : ptr<private, half>
          %3 = load %2 : half
          return %3
        }
        ";
    let (m, names) = read(text);
    for lang in [Lang::Hlsl, Lang::Dxil] {
        check_split_for(lang, text, print(&m, &names).as_ref());
    }
}

#[test]
fn a_variable_with_one_constant_is_this_constant() {
    check_followed(
        "
        struct Kernel { weights: float[3], scale: float }
        const @whole: $Kernel in private = const<$Kernel>{const<float[3]>{float(1.0), float(2.0), float(3.0)}, float(4.0)}
        static @fixed: float[2] in private = const<float[2]>{float(5.0), float(6.0)}
        static @changed: float[2] in private = const<float[2]>{float(7.0), float(8.0)}
        fn get(%0/i: uint) -> float {
          %1/weights = var \"weights\" : ptr<local, float[3]>
          %2 = field_ptr.0 @whole : ptr<private, float[3]>
          %3 = load %2 : float[3]
          store %1, %3
          %4 = elem_ptr %1, %0 : ptr<local, float>
          %5 = load %4 : float
          %6 = elem_ptr @fixed, %0 : ptr<private, float>
          %7 = load %6 : float
          %8 = elem_ptr @changed, %0 : ptr<private, float>
          store %8, float(9.0)
          %9 = add %5, %7 : float
          return %9
        }
        ",
        "
        struct Kernel { weights: float[3], scale: float }
        const @whole: $Kernel in private = const<$Kernel>{const<float[3]>{float(1.0), float(2.0), float(3.0)}, float(4.0)}
        const @fixed: float[2] in private = const<float[2]>{float(5.0), float(6.0)}
        static @changed: float[2] in private = const<float[2]>{float(7.0), float(8.0)}
        const @weights: float[3] in private = const<float[3]>{float(1.0), float(2.0), float(3.0)}
        fn get(%0/i: uint) -> float {
          %1 = elem_ptr @weights, %0 : ptr<private, float>
          %2 = load %1 : float
          %3 = elem_ptr @fixed, %0 : ptr<private, float>
          %4 = load %3 : float
          %5 = elem_ptr @changed, %0 : ptr<private, float>
          store %5, float(9.0)
          %6 = add %2, %4 : float
          return %6
        }
        ",
    );
}

#[test]
fn a_variable_with_several_constants_is_a_number() {
    check_followed(
        "
        const @first: float[2] in private = const<float[2]>{float(1.0), float(2.0)}
        const @second: float[2] in private = const<float[2]>{float(1.0), float(3.0)}
        fn get(%0/i: uint, %1/is_wide: bool) -> float {
          %2/k = var \"k\" : ptr<local, float[2]>
          %3 = load @first : float[2]
          store %2, %3
          if^1 %1 {
            %4 = load @second : float[2]
            store %2, %4
            break^1
          } else {
            break^1
          }
          %5 = elem_ptr %2, %0 : ptr<local, float>
          %6 = load %5 : float
          return %6
        }
        ",
        "
        const @first: float[2] in private = const<float[2]>{float(1.0), float(2.0)}
        const @second: float[2] in private = const<float[2]>{float(1.0), float(3.0)}
        const @k: float[2][2] in private = const<float[2][2]>{const<float[2]>{float(1.0), float(2.0)}, const<float[2]>{float(1.0), float(3.0)}}
        fn get(%0/i: uint, %1/is_wide: bool) -> float {
          %2/k = select %1, uint(1), uint(0) : uint
          %3 = elem_ptr @k, %2 : ptr<private, float[2]>
          %4 = elem_ptr %3, %0 : ptr<private, float>
          %5 = load %4 : float
          return %5
        }
        ",
    );
}

/// What a variable holds when it is read counts, not what it held when the address was found.
#[test]
fn a_part_is_read_from_what_is_there_then() {
    check_followed(
        "
        fn get(%0/i: uint) -> float {
          %1/k = var \"k\" : ptr<local, float[2]>
          %2 = elem_ptr %1, %0 : ptr<local, float>
          store %1, const<float[2]>{float(1.0), float(2.0)}
          %3 = load %2 : float
          store %1, zero<float[2]>
          %4 = load %2 : float
          %5 = add %3, %4 : float
          return %5
        }
        ",
        "
        const @k: float[2][2] in private = const<float[2][2]>{const<float[2]>{float(1.0), float(2.0)}, zero<float[2]>}
        fn get(%0/i: uint) -> float {
          %1 = elem_ptr @k, uint(0) : ptr<private, float[2]>
          %2 = elem_ptr %1, %0 : ptr<private, float>
          %3 = load %2 : float
          %4 = elem_ptr @k, uint(1) : ptr<private, float[2]>
          %5 = elem_ptr %4, %0 : ptr<private, float>
          %6 = load %5 : float
          %7 = add %3, %6 : float
          return %7
        }
        ",
    );
}

#[test]
fn a_row_is_the_number_of_the_row() {
    check_followed(
        "
        struct Kernel { weights: float[2][2], scale: float }
        const @kernels: $Kernel[2] in private = const<$Kernel[2]>{
          const<$Kernel>{const<float[2][2]>{const<float[2]>{float(1.0), float(2.0)}, const<float[2]>{float(3.0), float(4.0)}}, float(5.0)},
          const<$Kernel>{zero<float[2][2]>, float(6.0)}
        }
        fn get(%0/i: uint, %1/j: int, %2/is_wide: bool) -> float {
          %3/row = var \"row\" : ptr<local, float[2]>
          store %3, const<float[2]>{float(7.0), float(8.0)}
          if^1 %2 {
            %4 = elem_ptr @kernels, %0 : ptr<private, $Kernel>
            %5 = field_ptr.0 %4 : ptr<private, float[2][2]>
            %6 = load %5 : float[2][2]
            %7 = elem %6, %1 : float[2]
            store %3, %7
            break^1
          } else {
            break^1
          }
          %8 = elem_ptr %3, %0 : ptr<local, float>
          %9 = load %8 : float
          return %9
        }
        ",
        "
        struct Kernel { weights: float[2][2], scale: float }
        const @kernels: $Kernel[2] in private = const<$Kernel[2]>{const<$Kernel>{const<float[2][2]>{const<float[2]>{float(1.0), float(2.0)}, const<float[2]>{float(3.0), float(4.0)}}, float(5.0)}, const<$Kernel>{zero<float[2][2]>, float(6.0)}}
        const @row: float[2][5] in private = const<float[2][5]>{const<float[2]>{float(7.0), float(8.0)}, const<float[2]>{float(1.0), float(2.0)}, const<float[2]>{float(3.0), float(4.0)}, zero<float[2]>, zero<float[2]>}
        fn get(%0/i: uint, %1/j: int, %2/is_wide: bool) -> float {
          %3/row = if^0 %2 : uint {
            %4 = cast %1 : uint
            %5 = mul %0, uint(2) : uint
            %6 = add %5, %4 : uint
            %7/row = add %6, uint(1) : uint
            break^0 %7
          } else {
            break^0 uint(0)
          }
          %8 = elem_ptr @row, %3 : ptr<private, float[2]>
          %9 = elem_ptr %8, %0 : ptr<private, float>
          %10 = load %9 : float
          return %10
        }
        ",
    );
}

#[test]
fn a_list_that_comes_out_of_a_choice_is_a_number() {
    check_followed(
        "
        fn get(%0/i: uint, %1/n: uint) -> float {
          %2 = switch^1 %1 : float[2] {
            case uint(1) {
              break^1 const<float[2]>{float(1.0), float(2.0)}
            }
            case default {
              break^1 zero<float[2]>
            }
          }
          %3, %4 = loop^2 (%5: uint = uint(0), %6: float[2] = %2, %7: float[2] = const<float[2]>{float(3.0), float(4.0)}) : float[2], float[2] {
            %8 = lt %5, %1 : bool
            if^3 %8 {
              break^3
            } else {
              break^2 %6, %7
            }
            continue^2
          } step () {
            %9 = add %5, uint(1) : uint
            next^2 %9, %7, %6
          }
          %10 = elem %3, %0 : float
          %11 = elem %4, %0 : float
          %12 = add %10, %11 : float
          return %12
        }
        ",
        "
        const @table: float[2][3] in private = const<float[2][3]>{const<float[2]>{float(1.0), float(2.0)}, zero<float[2]>, const<float[2]>{float(3.0), float(4.0)}}
        fn get(%0/i: uint, %1/n: uint) -> float {
          %2 = switch^0 %1 : uint {
            case uint(1) {
              break^0 uint(0)
            }
            case default {
              break^0 uint(1)
            }
          }
          %3, %4 = loop^3 (%5: uint = uint(0), %6: uint = %2, %7: uint = uint(2)) : uint, uint {
            %8 = lt %5, %1 : bool
            if^5 %8 {
              break^5
            } else {
              break^3 %6, %7
            }
            continue^3
          } step () {
            %9 = add %5, uint(1) : uint
            next^3 %9, %7, %6
          }
          %10 = elem_ptr @table, %3 : ptr<private, float[2]>
          %11 = elem_ptr @table, %4 : ptr<private, float[2]>
          %12 = elem_ptr %10, %0 : ptr<private, float>
          %13 = load %12 : float
          %14 = elem_ptr %11, %0 : ptr<private, float>
          %15 = load %14 : float
          %16 = add %13, %15 : float
          return %16
        }
        ",
    );
}

/// Each variable would have a copy of all rows.
#[test]
fn the_rows_of_a_large_table_are_not_repeated() {
    let text = "
        const @rows: float[2][9000] in private = zero<float[2][9000]>
        fn get(%0/i: uint, %1/is_wide: bool) -> float {
          %2/k = var \"k\" : ptr<local, float[2]>
          store %2, const<float[2]>{float(1.0), float(2.0)}
          if^1 %1 {
            %3 = elem_ptr @rows, %0 : ptr<private, float[2]>
            %4 = load %3 : float[2]
            store %2, %4
            break^1
          } else {
            break^1
          }
          %5 = elem_ptr %2, %0 : ptr<local, float>
          %6 = load %5 : float
          return %6
        }
        ";
    let (m, names) = read(text);
    check_followed(text, print(&m, &names).as_ref());
}

#[test]
fn a_variable_that_changes_stays_a_variable() {
    check_kept(
        "
        struct Kernel { weights: float[2], scale: float }
        fn get(%0/i: uint, %1/given: float[2]) -> float {
          %2/a = var \"a\" : ptr<local, float[2]>
          store %2, const<float[2]>{float(1.0), float(2.0)}
          %3 = elem_ptr %2, %0 : ptr<local, float>
          store %3, float(3.0)
          %4/b = var \"b\" : ptr<local, float[2]>
          store %4, const<float[2]>{float(1.0), float(2.0)}
          %5 = elem_ptr %4, %0 : ptr<local, float>
          %6 = load %5 : float
          store %4, %1
          %7/c = var \"c\" : ptr<local, float[2]>
          %8 = load %4 : float[2]
          store %7, %8
          %9 = load %3 : float
          %10 = load %5 : float
          %11 = elem_ptr %7, %0 : ptr<local, float>
          %12 = load %11 : float
          %13 = add %6, %9 : float
          %14 = add %10, %12 : float
          %15 = add %13, %14 : float
          return %15
        }
        ",
    );
}

/// The compilers behind the output would make such a table too, and one of them reads the wrong rows of it.
#[test]
fn a_variable_that_is_filled_part_by_part_is_a_constant() {
    check_followed(
        "
        fn get(%0/i: uint) -> float {
          %1/k = var \"k\" : ptr<local, float[2][3]>
          %2 = elem_ptr %1, uint(1) : ptr<local, float[2]>
          store %2, const<float[2]>{float(1.0), float(2.0)}
          %3 = elem_ptr %1, uint(2) : ptr<local, float[2]>
          %4 = elem_ptr %3, uint(0) : ptr<local, float>
          store %4, float(3.0)
          %5 = elem_ptr %3, uint(1) : ptr<local, float>
          store %5, float(4.0)
          %6 = elem_ptr %1, %0 : ptr<local, float[2]>
          %7 = elem_ptr %6, %0 : ptr<local, float>
          %8 = load %7 : float
          return %8
        }
        ",
        "
        const @k: float[2][3] in private = const<float[2][3]>{zero<float[2]>, const<float[2]>{float(1.0), float(2.0)}, const<float[2]>{float(3.0), float(4.0)}}
        fn get(%0/i: uint) -> float {
          %1 = elem_ptr @k, %0 : ptr<private, float[2]>
          %2 = elem_ptr %1, %0 : ptr<private, float>
          %3 = load %2 : float
          return %3
        }
        ",
    );
}

#[test]
fn components_are_parts_too() {
    check_followed(
        "
        struct Item { at: float3, on: bool }
        fn get(%0/i: uint) -> float {
          %1/k = var \"k\" : ptr<local, $Item[2]>
          store %1, zero<$Item[2]>
          %2 = elem_ptr %1, uint(0) : ptr<local, $Item>
          %3 = field_ptr.0 %2 : ptr<local, float3>
          store_swizzle.zx %3, const<float2>{float(1.0), float(2.0)}
          %4 = elem_ptr %1, uint(1) : ptr<local, $Item>
          %5 = field_ptr.0 %4 : ptr<local, float3>
          store_swizzle.y %5, float(3.0)
          %6 = elem_ptr %5, uint(2) : ptr<local, float>
          store %6, float(4.0)
          %7 = elem_ptr %1, %0 : ptr<local, $Item>
          %8 = field_ptr.0 %7 : ptr<local, float3>
          %9 = elem_ptr %8, %0 : ptr<local, float>
          %10 = load %9 : float
          return %10
        }
        ",
        "
        struct Item { at: float3, on: bool }
        const @k: $Item[2] in private = const<$Item[2]>{const<$Item>{const<float3>{float(2.0), float(0.0), float(1.0)}, false}, const<$Item>{const<float3>{float(0.0), float(3.0), float(4.0)}, false}}
        fn get(%0/i: uint) -> float {
          %1 = elem_ptr @k, %0 : ptr<private, $Item>
          %2 = field_ptr.0 %1 : ptr<private, float3>
          %3 = elem_ptr %2, %0 : ptr<private, float>
          %4 = load %3 : float
          return %4
        }
        ",
    );
}

/// Only what somebody can see becomes a row of the table.
#[test]
fn each_look_at_a_variable_that_is_filled_finds_its_own_row() {
    check_followed(
        "
        fn get(%0/i: uint) -> int {
          %1/k = var \"k\" : ptr<local, int[2]>
          store %1, const<int[2]>{int(1), int(2)}
          %2 = elem_ptr %1, %0 : ptr<local, int>
          %3 = load %2 : int
          %4 = elem_ptr %1, uint(0) : ptr<local, int>
          store %4, int(3)
          %5 = elem_ptr %1, uint(1) : ptr<local, int>
          store %5, int(4)
          %6 = load %2 : int
          %7 = add %3, %6 : int
          return %7
        }
        ",
        "
        const @k: int[2][2] in private = const<int[2][2]>{const<int[2]>{int(1), int(2)}, const<int[2]>{int(3), int(4)}}
        fn get(%0/i: uint) -> int {
          %1 = elem_ptr @k, uint(0) : ptr<private, int[2]>
          %2 = elem_ptr %1, %0 : ptr<private, int>
          %3 = load %2 : int
          %4 = elem_ptr @k, uint(1) : ptr<private, int[2]>
          %5 = elem_ptr %4, %0 : ptr<private, int>
          %6 = load %5 : int
          %7 = add %3, %6 : int
          return %7
        }
        ",
    );
}

#[test]
fn a_branch_may_change_a_part() {
    check_followed(
        "
        fn get(%0/i: uint, %1/c: bool) -> int {
          %2/k = var \"k\" : ptr<local, int[2]>
          store %2, const<int[2]>{int(1), int(2)}
          if^1 %1 {
            %3 = elem_ptr %2, uint(0) : ptr<local, int>
            store %3, int(3)
            break^1
          } else {
            break^1
          }
          %4 = elem_ptr %2, %0 : ptr<local, int>
          %5 = load %4 : int
          return %5
        }
        ",
        "
        const @k: int[2][2] in private = const<int[2][2]>{const<int[2]>{int(1), int(2)}, const<int[2]>{int(3), int(2)}}
        fn get(%0/i: uint, %1/c: bool) -> int {
          %2/k = select %1, uint(1), uint(0) : uint
          %3 = elem_ptr @k, %2 : ptr<private, int[2]>
          %4 = elem_ptr %3, %0 : ptr<private, int>
          %5 = load %4 : int
          return %5
        }
        ",
    );
}

/// Here nobody knows what the first element is when the program stores the second one.
#[test]
fn a_part_that_is_stored_behind_different_ways_keeps_the_variable() {
    check_kept(
        "
        fn get(%0/i: uint, %1/c: bool) -> int {
          %2/k = var \"k\" : ptr<local, int[2]>
          store %2, const<int[2]>{int(1), int(2)}
          if^1 %1 {
            %3 = elem_ptr %2, uint(0) : ptr<local, int>
            store %3, int(3)
            break^1
          } else {
            break^1
          }
          %4 = elem_ptr %2, uint(1) : ptr<local, int>
          store %4, int(4)
          %5 = elem_ptr %2, %0 : ptr<local, int>
          %6 = load %5 : int
          return %6
        }
        ",
    );
}

/// The second case also begins where the first one ends.
#[test]
fn a_part_that_is_stored_where_another_case_goes_on_keeps_the_variable() {
    check_kept(
        "
        fn get(%0/i: uint, %1/n: int) -> int {
          %2/k = var \"k\" : ptr<local, int[2]>
          store %2, const<int[2]>{int(1), int(2)}
          switch^1 %1 {
          case int(0) {
            %3 = elem_ptr %2, uint(0) : ptr<local, int>
            store %3, int(3)
            fallthrough
          }
          case int(1) {
            %4 = elem_ptr %2, uint(1) : ptr<local, int>
            store %4, int(4)
            break^1
          }
          case default {
            break^1
          }
          }
          %5 = elem_ptr %2, %0 : ptr<local, int>
          %6 = load %5 : int
          return %6
        }
        ",
    );
}

/// What the program finds in the second element depends on the round.
#[test]
fn a_loop_that_changes_a_part_keeps_the_variable() {
    check_kept(
        "
        fn get(%0/i: uint, %1/n: int) -> int {
          %2/k = var \"k\" : ptr<local, int[2]>
          store %2, const<int[2]>{int(1), int(2)}
          %3 = loop^1 (%4/round: int = int(0), %5/sum: int = int(0)) : int {
            %6 = lt %4, %1 : bool
            if^2 %6 {
              break^2
            } else {
              break^1 %5
            }
            %7 = elem_ptr %2, uint(0) : ptr<local, int>
            store %7, int(3)
            %8 = elem_ptr %2, %0 : ptr<local, int>
            %9 = load %8 : int
            %10 = add %5, %9 : int
            %11 = elem_ptr %2, uint(1) : ptr<local, int>
            store %11, int(4)
            continue^1 %10
          } step (%12: int) {
            %13 = add %4, int(1) : int
            next^1 %13, %12
          }
          return %3
        }
        ",
    );
}

/// Each round begins with a new variable.
#[test]
fn a_variable_of_a_loop_is_filled_in_each_round() {
    check_followed(
        "
        fn get(%0/i: uint, %1/n: int) -> int {
          %2 = loop^1 (%3/round: int = int(0), %4/sum: int = int(0)) : int {
            %5 = lt %3, %1 : bool
            if^2 %5 {
              break^2
            } else {
              break^1 %4
            }
            %6/k = var \"k\" : ptr<local, int[2]>
            %7 = elem_ptr %6, uint(0) : ptr<local, int>
            store %7, int(3)
            %8 = elem_ptr %6, uint(1) : ptr<local, int>
            store %8, int(4)
            %9 = elem_ptr %6, %0 : ptr<local, int>
            %10 = load %9 : int
            %11 = add %4, %10 : int
            continue^1 %11
          } step (%12: int) {
            %13 = add %3, int(1) : int
            next^1 %13, %12
          }
          return %2
        }
        ",
        "
        const @k: int[2] in private = const<int[2]>{int(3), int(4)}
        fn get(%0/i: uint, %1/n: int) -> int {
          %2 = loop^0 (%3/round: int = int(0), %4/sum: int = int(0)) : int {
            %5 = lt %3, %1 : bool
            if^2 %5 {
              break^2
            } else {
              break^0 %4
            }
            %6 = elem_ptr @k, %0 : ptr<private, int>
            %7 = load %6 : int
            %8 = add %4, %7 : int
            continue^0 %8
          } step (%9: int) {
            %10 = add %3, int(1) : int
            next^0 %10, %9
          }
          return %2
        }
        ",
    );
}

/// One number that only the running shader knows is enough, also at a place that only it knows.
#[test]
fn a_variable_with_another_number_stays_a_variable() {
    for store in ["store %3, %0", "store %4, int(5)"] {
        let text = format!(
            "
        fn get(%0/x: int, %1/i: uint) -> int {{
          %2/k = var \"k\" : ptr<local, int[2]>
          store %2, const<int[2]>{{int(1), int(2)}}
          %3 = elem_ptr %2, uint(0) : ptr<local, int>
          %4 = elem_ptr %2, %1 : ptr<local, int>
          {store}
          %5 = load %4 : int
          return %5
        }}
        "
        );
        check_kept(&text);
    }
}

/// Nobody has to look for the only element of a list.
#[test]
fn the_only_element_is_found_at_once() {
    check_followed(
        "
        fn get(%0/i: uint, %1/j: uint) -> float {
          %2/k = var \"k\" : ptr<local, float[2][1]>
          %3 = elem_ptr %2, %0 : ptr<local, float[2]>
          store %3, const<float[2]>{float(1.0), float(2.0)}
          %4 = elem_ptr %2, %0 : ptr<local, float[2]>
          %5 = elem_ptr %4, %1 : ptr<local, float>
          %6 = load %5 : float
          return %6
        }
        ",
        "
        const @k: float[2][1] in private = const<float[2][1]>{const<float[2]>{float(1.0), float(2.0)}}
        fn get(%0/i: uint, %1/j: uint) -> float {
          %2 = elem_ptr @k, %0 : ptr<private, float[2]>
          %3 = elem_ptr %2, %1 : ptr<private, float>
          %4 = load %3 : float
          return %4
        }
        ",
    );
}

/// The list is gone, but the source has it, and a debugger stops at each of its lines.
#[test]
fn a_debugger_sees_each_part_that_is_stored() {
    check_followed(
        "
        fn get(%0/i: uint) -> float {
          %1/k = var!1 : ptr<local, float3[2]>
          %2 = elem_ptr %1, uint(1) : ptr<local, float3>
          store %2, const<float3>{float(1.0), float(2.0), float(3.0)}
          store_swizzle.zx %2, const<float2>{float(4.0), float(5.0)}
          store_swizzle.y %2, float(6.0)
          %3 = elem_ptr %1, %0 : ptr<local, float3>
          %4 = elem_ptr %3, %0 : ptr<local, float>
          %5 = load %4 : float
          return %5
        }
        ",
        "
        const @table: float3[2] in private = const<float3[2]>{zero<float3>, const<float3>{float(5.0), float(6.0), float(4.0)}}
        fn get(%0/i: uint) -> float {
          %1 = shown : float3[2]
          tell %1, const<float3>{float(1.0), float(2.0), float(3.0)}, uint(1)
          tell %1, float(4.0), uint(1), uint(2)
          tell %1, float(5.0), uint(1), uint(0)
          tell %1, float(6.0), uint(1), uint(1)
          %2 = elem_ptr @table, %0 : ptr<private, float3>
          %3 = elem_ptr %2, %0 : ptr<private, float>
          %4 = load %3 : float
          return %4
        }
        ",
    );
}

/// What nobody has chosen may be anything, so it does not need a row of its own.
#[test]
fn undefined_parts_are_zero_or_what_was_there() {
    check_followed(
        "
        fn get(%0/i: uint) -> int {
          %1/k = var \"k\" : ptr<local, int[3]>
          store %1, undef<int[3]>
          %2 = elem_ptr %1, uint(1) : ptr<local, int>
          store %2, int(4)
          %3 = elem_ptr %1, uint(2) : ptr<local, int>
          store %3, int(5)
          store %2, undef<int>
          %4 = elem_ptr %1, %0 : ptr<local, int>
          %5 = load %4 : int
          return %5
        }
        ",
        "
        const @k: int[3] in private = const<int[3]>{int(0), int(4), int(5)}
        fn get(%0/i: uint) -> int {
          %1 = elem_ptr @k, %0 : ptr<private, int>
          %2 = load %1 : int
          return %2
        }
        ",
    );
}
