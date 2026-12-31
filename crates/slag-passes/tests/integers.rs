//! Integers that the next compiler would calculate in another way.

use crate::common::*;
use slag_ir::*;
use slag_passes::*;

fn settled(m: &Module<Mono>, lang: Lang) -> Module<Mono> {
    let mut m = m.clone();
    integers::settle(&mut m, &Platform::new(lang));
    m
}

fn check(lang: Lang, source: &str, expected: &str) {
    let (m, names) = read(source);
    let new = settled(&m, lang);
    assert_valid(&new, &names, "the integers");
    expect(print(&new, &names).as_ref(), expected);
}

fn check_untouched(langs: &[Lang], source: &str) {
    let (m, names) = read(source);
    for &lang in langs {
        let new = settled(&m, lang);
        expect(print(&new, &names).as_ref(), print(&m, &names).as_ref());
    }
}

fn first() -> u64 {
    std::env::var("SLAG_FIRST_PROGRAM").map_or(1, |s| s.parse().unwrap())
}

/// The evaluator stops when a calculation that was left as it is gets too large.
fn check_programs(lang: Lang) {
    let n = programs();
    for (size, functions, share) in [(5, 1, 1), (12, 2, 2), (30, 3, 4)] {
        let options = random::Options {
            size,
            functions,
            undefined: false,
            ..random::Options::default()
        };
        check_random_for(Some(lang), options, first(), n / share, |m, _| {
            Some(settled(m, lang))
        });
    }
    let seeds = first()..first() + 5 * n;
    check_made(
        Some(lang),
        seeds,
        edges::module,
        edges::arguments,
        |m, _| Some(settled(m, lang)),
    );
}

#[test]
fn random_programs_give_metal_nothing_that_it_calculates_differently() {
    check_programs(Lang::Metal);
}

#[test]
fn random_programs_give_direct3d_nothing_that_it_calculates_differently() {
    check_programs(Lang::Hlsl);
}

#[test]
fn random_programs_give_webgpu_nothing_that_it_calculates_differently() {
    check_programs(Lang::Wgsl);
}

/// `i + 1 > i` is always true for a compiler that takes for granted that no sum gets too large.
#[test]
fn a_sum_that_can_get_too_large_is_calculated_without_its_signs() {
    let source = r#"
        fn f(%0/x: int, %1/y: int) -> bool {
          %2/next = add %0, int(1) : int
          %3 = gt %2, %0 : bool
          %4 = mul %2, %1 : int
          %5 = sub %4, %0 : int
          %6/turned = neg %5 : int
          %7 = lt %6, int(0) : bool
          %8 = and %3, %7 : bool
          return %8
        }
    "#;
    check(
        Lang::Metal,
        source,
        r#"
        fn f(%0/x: int, %1/y: int) -> bool {
          %2 = cast %0 : uint
          %3 = add %2, uint(1) : uint
          %4/next = cast %3 : int
          %5 = gt %4, %0 : bool
          %6 = cast %4 : uint
          %7 = cast %1 : uint
          %8 = mul %6, %7 : uint
          %9 = cast %8 : int
          %10 = cast %0 : uint
          %11 = sub %8, %10 : uint
          %12 = cast %11 : int
          %13 = neg %11 : uint
          %14/turned = cast %13 : int
          %15 = lt %14, int(0) : bool
          %16 = and %5, %15 : bool
          return %16
        }
        "#,
    );
    // What reads WGSL writes sums for Metal in this way by itself.
    check_untouched(&[Lang::Wgsl], source);
}

/// Between two calculations nobody needs the sign, and the user's name stays with the number.
#[test]
fn a_number_whose_sign_nobody_needs_stays_unsigned() {
    check(
        Lang::Hlsl,
        r#"
        fn f(%0/x: int, %1/y: uint) -> uint {
          %2/scaled = mul %0, int(3) : int
          %3/moved = add %2, int(1) : int
          %4 = cast %3 : uint
          %5 = add %4, %1 : uint
          return %5
        }
        "#,
        r#"
        fn f(%0/x: int, %1/y: uint) -> uint {
          %2 = cast %0 : uint
          %3/scaled = mul %2, uint(3) : uint
          %4/scaled = cast %3 : int
          %5 = add %3, uint(1) : uint
          %6/moved = cast %5 : int
          %7 = add %5, %1 : uint
          return %7
        }
        "#,
    );
}

/// The sign of a counter that never gets too large tells the compiler how often a loop runs.
#[test]
fn a_counter_that_a_condition_ends_stays_as_it_is() {
    check(
        Lang::Metal,
        r#"
        fn f(%0/n: int) -> int {
          %1 = loop^1 (%2/i: int = int(0), %3/sum: int = int(0)) : int {
            %4 = lt %2, %0 : bool
            if^2 %4 {
              break^2
            } else {
              break^1 %3
            }
            %5 = add %3, %2 : int
            continue^1 %5
          } step (%6: int) {
            %7 = add %2, int(1) : int
            next^1 %7, %6
          }
          return %1
        }
        "#,
        r#"
        fn f(%0/n: int) -> int {
          %1 = loop^0 (%2/i: int = int(0), %3/sum: int = int(0)) : int {
            %4 = lt %2, %0 : bool
            if^2 %4 {
              break^2
            } else {
              break^0 %3
            }
            %5 = cast %3 : uint
            %6 = cast %2 : uint
            %7 = add %5, %6 : uint
            %8 = cast %7 : int
            continue^0 %8
          } step (%9: int) {
            %10 = add %2, int(1) : int
            next^0 %10, %9
          }
          return %1
        }
        "#,
    );
}

/// Each round of the analysis finds out about one more of these variables, and it stops long before the last one.
#[test]
fn a_number_that_many_variables_hand_on_can_be_anything() {
    check(
        Lang::Metal,
        r#"
        fn f(%0/x: int, %1/n: uint) -> int {
          %2 = loop^1 (%3/i: uint = uint(0), %4/a: int = int(0), %5/b: int = int(0), %6/c: int = int(0), %7/d: int = int(0), %8/e: int = int(0), %9/f: int = int(0), %10/g: int = int(0), %11/h: int = int(0), %12/j: int = int(0), %13/k: int = int(0)) : int {
            %14 = lt %3, %1 : bool
            if^2 %14 {
              break^2
            } else {
              %15 = add %13, int(1) : int
              break^1 %15
            }
            continue^1
          } step () {
            %16 = add %3, uint(1) : uint
            next^1 %16, %0, %4, %5, %6, %7, %8, %9, %10, %11, %12
          }
          return %2
        }
        "#,
        r#"
        fn f(%0/x: int, %1/n: uint) -> int {
          %2 = loop^0 (%3/i: uint = uint(0), %4/a: int = int(0), %5/b: int = int(0), %6/c: int = int(0), %7/d: int = int(0), %8/e: int = int(0), %9/f: int = int(0), %10/g: int = int(0), %11/h: int = int(0), %12/j: int = int(0), %13/k: int = int(0)) : int {
            %14 = lt %3, %1 : bool
            if^2 %14 {
              break^2
            } else {
              %15 = cast %13 : uint
              %16 = add %15, uint(1) : uint
              %17 = cast %16 : int
              break^0 %17
            }
            continue^0
          } step () {
            %18 = add %3, uint(1) : uint
            next^0 %18, %0, %4, %5, %6, %7, %8, %9, %10, %11, %12
          }
          return %2
        }
        "#,
    );
}

#[test]
fn a_condition_tells_which_sums_are_small_enough() {
    check(
        Lang::Metal,
        r#"
        fn f(%0/x: int, %1/y: int) -> int {
          %2 = gt %0, int(-100) : bool
          %3 = le %0, int(100) : bool
          %4 = and %2, %3 : bool
          %5 = if^1 %4 : int {
            %6 = add %0, int(7) : int
            %7 = add %6, %1 : int
            break^1 %7
          } else {
            %8 = add %0, int(7) : int
            break^1 %8
          }
          %9 = switch^2 %1 : int {
            case int(3), int(5) {
              %10 = mul %1, int(1000) : int
              break^2 %10
            }
            case default {
              %11 = mul %1, int(1000) : int
              break^2 %11
            }
          }
          %12 = bitand %5, int(255) : int
          %13 = shr %9, int(8) : int
          %14 = add %12, %13 : int
          return %14
        }
        "#,
        r#"
        fn f(%0/x: int, %1/y: int) -> int {
          %2 = gt %0, int(-100) : bool
          %3 = le %0, int(100) : bool
          %4 = and %2, %3 : bool
          %5 = if^3 %4 : int {
            %6 = add %0, int(7) : int
            %7 = cast %6 : uint
            %8 = cast %1 : uint
            %9 = add %7, %8 : uint
            %10 = cast %9 : int
            break^3 %10
          } else {
            %11 = cast %0 : uint
            %12 = add %11, uint(7) : uint
            %13 = cast %12 : int
            break^3 %13
          }
          %14 = switch^14 %1 : int {
            case int(3), int(5) {
              %15 = mul %1, int(1000) : int
              break^14 %15
            }
            case default {
              %16 = cast %1 : uint
              %17 = mul %16, uint(1000) : uint
              %18 = cast %17 : int
              break^14 %18
            }
          }
          %19 = bitand %5, int(255) : int
          %20 = shr %14, int(8) : int
          %21 = add %19, %20 : int
          return %21
        }
        "#,
    );
}

/// The compilers take only single numbers for ones that never get too large.
#[test]
fn vectors_stay_as_they_are() {
    let source = r#"
        fn f(%0/v: int3, %1/s: int16_t2) -> int {
          %2 = add %0, %0 : int3
          %3 = mul %1, %1 : int16_t2
          %4 = swizzle.x %3 : int16_t
          %5 = cast %4 : int
          %6 = swizzle.x %2 : int
          %7 = bitxor %6, %5 : int
          return %7
        }
    "#;
    check_untouched(&Lang::ALL, source);
}

/// C++ calculates with 32 bits, where nothing gets too large. HLSL stays with 16 bits, and there `i + 1 > i` is always true for DXC.
#[test]
fn small_numbers_are_rewritten_only_for_direct3d() {
    let source = r#"
        fn f(%0/s: int16_t) -> int16_t {
          %1 = add %0, int16_t(1) : int16_t
          %2 = gt %1, %0 : bool
          %3 = select %2, int16_t(1), %1 : int16_t
          return %3
        }
    "#;
    check_untouched(
        &[Lang::Metal, Lang::Spirv, Lang::Glsl, Lang::Wgsl, Lang::Dxil],
        source,
    );
    check(
        Lang::Hlsl,
        source,
        r#"
        fn f(%0/s: int16_t) -> int16_t {
          %1 = cast %0 : uint16_t
          %2 = add %1, uint16_t(1) : uint16_t
          %3 = cast %2 : int16_t
          %4 = gt %3, %0 : bool
          %5 = select %4, int16_t(1), %3 : int16_t
          return %5
        }
        "#,
    );
}

/// Direct3D has instructions for both, and what reads WGSL keeps the signs only in `dot`.
#[test]
fn products_that_are_added_up_are_rewritten_where_they_become_c() {
    let source = r#"
        fn f(%0/a: int3, %1/b: int3, %2/n: int) -> int {
          %3 = dot %0, %1 : int
          %4 = mad %3, %2, int(5) : int
          return %4
        }
    "#;
    check(
        Lang::Metal,
        source,
        r#"
        fn f(%0/a: int3, %1/b: int3, %2/n: int) -> int {
          %3 = cast %0 : uint3
          %4 = cast %1 : uint3
          %5 = dot %3, %4 : uint
          %6 = cast %5 : int
          %7 = cast %2 : uint
          %8 = mad %5, %7, uint(5) : uint
          %9 = cast %8 : int
          return %9
        }
        "#,
    );
    check(
        Lang::Wgsl,
        source,
        r#"
        fn f(%0/a: int3, %1/b: int3, %2/n: int) -> int {
          %3 = cast %0 : uint3
          %4 = cast %1 : uint3
          %5 = dot %3, %4 : uint
          %6 = cast %5 : int
          %7 = mad %6, %2, int(5) : int
          return %7
        }
        "#,
    );
    check_untouched(&[Lang::Hlsl], source);
}

/// Metal's compiler rounds a number that it knows up to 2 to the 32nd, when it divides it.
#[test]
fn a_division_of_a_number_that_may_be_large_divides_its_half() {
    let source = r#"
        fn f(%0/a: uint, %1/b: uint) -> uint {
          %2/quotient = div %0, %1 : uint
          %3/rest = rem %0, %1 : uint
          %4 = bitxor %2, %3 : uint
          return %4
        }
    "#;
    check(
        Lang::Metal,
        source,
        r#"
        fn f(%0/a: uint, %1/b: uint) -> uint {
          %2 = shr %0, uint(1) : uint
          %3 = div %2, %1 : uint
          %4 = shl %3, uint(1) : uint
          %5 = mul %4, %1 : uint
          %6 = sub %0, %5 : uint
          %7 = ge %6, %1 : bool
          %8 = cast %7 : uint
          %9/quotient = add %4, %8 : uint
          %10 = shr %0, uint(1) : uint
          %11 = div %10, %1 : uint
          %12 = shl %11, uint(1) : uint
          %13 = mul %12, %1 : uint
          %14 = sub %0, %13 : uint
          %15 = ge %14, %1 : bool
          %16 = cast %15 : uint
          %17 = mul %1, %16 : uint
          %18/rest = sub %14, %17 : uint
          %19 = bitxor %9, %18 : uint
          return %19
        }
        "#,
    );
    check_untouched(&[Lang::Hlsl], source);
}

/// The division by a constant becomes a product, and a number that is small enough is not rounded.
#[test]
fn a_division_without_such_a_number_stays_as_it_is() {
    let source = r#"
        fn f(%0/a: uint, %1/b: uint, %2/v: uint2, %3/n: int) -> uint {
          %4 = div %0, uint(10) : uint
          %5 = bitand %0, uint(65535) : uint
          %6 = div %5, %1 : uint
          %7 = bitand %2, const<uint2>{ uint(255), uint(255) } : uint2
          %8 = rem %7, %2 : uint2
          %9 = swizzle.y %8 : uint
          %10 = div int(1000), %3 : int
          %11 = cast %10 : uint
          %12 = bitxor %4, %6 : uint
          %13 = bitxor %9, %11 : uint
          %14 = bitxor %12, %13 : uint
          return %14
        }
        // The largest numbers that are divided rightly.
        fn g(%0/a: uint, %1/b: uint) -> uint {
          %2 = min %0, uint(4294967167) : uint
          %3 = div %2, %1 : uint
          return %3
        }
        fn h(%0/a: int64_t, %1/b: int64_t) -> int64_t {
          %2 = clamp %0, int64_t(-4294967167), int64_t(4294967167) : int64_t
          %3 = div %2, %1 : int64_t
          return %3
        }
    "#;
    check_untouched(&Lang::ALL, source);
}

/// Only one number of those that come here is divided wrongly.
#[test]
fn a_single_number_is_enough_for_another_division() {
    let source = r#"
        fn f(%0/a: uint, %1/b: uint) -> uint {
          %2 = min %0, uint(4294967168) : uint
          %3 = div %2, %1 : uint
          return %3
        }
        fn g(%0/a: int64_t, %1/b: int64_t) -> int64_t {
          %2 = clamp %0, int64_t(-4294967168), int64_t(-1) : int64_t
          %3 = div %2, %1 : int64_t
          return %3
        }
        fn h(%0/a: uint64_t, %1/b: uint64_t) -> uint64_t {
          %2 = max %0, uint64_t(4294967295) : uint64_t
          %3 = div %2, %1 : uint64_t
          return %3
        }
    "#;
    let (m, names) = read(source);
    let text = print(&settled(&m, Lang::Metal), &names).to_string();
    let halves = text.matches("uint(1) : uint").count();
    // Each division shifts twice, and those with 64 bits also make the divisor at least one.
    assert_eq!(halves, 2 + 3 + 3, "{text}");
}

/// The compiler divides these with 32 bits when it finds out that both numbers are small.
#[test]
fn a_division_with_64_bits_chooses_by_the_size_of_the_numbers() {
    check(
        Lang::Metal,
        r#"
        fn f(%0/a: uint64_t, %1/b: uint64_t) -> uint64_t {
          %2/quotient = div %0, %1 : uint64_t
          return %2
        }
        fn g(%0/a: int64_t, %1/b: int64_t) -> int64_t {
          %2/quotient = div %0, %1 : int64_t
          return %2
        }
        fn h(%0/a: int64_t, %1/b: uint) -> int64_t {
          %2 = cast %1 : int64_t
          %3/rest = rem %0, %2 : int64_t
          return %3
        }
        "#,
        r#"
        fn f(%0/a: uint64_t, %1/b: uint64_t) -> uint64_t {
          %2 = bitor %0, %1 : uint64_t
          %3 = shr %2, uint64_t(32) : uint64_t
          %4 = eq %3, uint64_t(0) : bool
          %5 = div %0, %1 : uint64_t
          %6 = cast %0 : uint
          %7 = cast %1 : uint
          %8 = max %7, uint(1) : uint
          %9 = shr %6, uint(1) : uint
          %10 = div %9, %8 : uint
          %11 = shl %10, uint(1) : uint
          %12 = mul %11, %8 : uint
          %13 = sub %6, %12 : uint
          %14 = ge %13, %8 : bool
          %15 = cast %14 : uint
          %16 = add %11, %15 : uint
          %17 = cast %16 : uint64_t
          %18/quotient = select %4, %17, %5 : uint64_t
          return %18
        }
        fn g(%0/a: int64_t, %1/b: int64_t) -> int64_t {
          %2 = lt %0, int64_t(0) : bool
          %3 = lt %1, int64_t(0) : bool
          %4 = ne %2, %3 : bool
          %5 = cast %0 : uint64_t
          %6 = neg %5 : uint64_t
          %7 = select %2, %6, %5 : uint64_t
          %8 = cast %1 : uint64_t
          %9 = neg %8 : uint64_t
          %10 = select %3, %9, %8 : uint64_t
          %11 = bitor %7, %10 : uint64_t
          %12 = shr %11, uint64_t(32) : uint64_t
          %13 = eq %12, uint64_t(0) : bool
          %14 = div %7, %10 : uint64_t
          %15 = cast %7 : uint
          %16 = cast %10 : uint
          %17 = max %16, uint(1) : uint
          %18 = shr %15, uint(1) : uint
          %19 = div %18, %17 : uint
          %20 = shl %19, uint(1) : uint
          %21 = mul %20, %17 : uint
          %22 = sub %15, %21 : uint
          %23 = ge %22, %17 : bool
          %24 = cast %23 : uint
          %25 = add %20, %24 : uint
          %26 = cast %25 : uint64_t
          %27 = select %13, %26, %14 : uint64_t
          %28 = neg %27 : uint64_t
          %29 = select %4, %28, %27 : uint64_t
          %30/quotient = cast %29 : int64_t
          return %30
        }
        fn h(%0/a: int64_t, %1/b: uint) -> int64_t {
          %2 = cast %1 : int64_t
          %3 = lt %0, int64_t(0) : bool
          %4 = cast %0 : uint64_t
          %5 = neg %4 : uint64_t
          %6 = select %3, %5, %4 : uint64_t
          %7 = cast %1 : uint64_t
          %8 = bitor %6, %7 : uint64_t
          %9 = shr %8, uint64_t(32) : uint64_t
          %10 = eq %9, uint64_t(0) : bool
          %11 = rem %6, %7 : uint64_t
          %12 = cast %6 : uint
          %13 = cast %7 : uint
          %14 = max %13, uint(1) : uint
          %15 = shr %12, uint(1) : uint
          %16 = div %15, %14 : uint
          %17 = shl %16, uint(1) : uint
          %18 = mul %17, %14 : uint
          %19 = sub %12, %18 : uint
          %20 = ge %19, %14 : bool
          %21 = cast %20 : uint
          %22 = mul %14, %21 : uint
          %23 = sub %19, %22 : uint
          %24 = cast %23 : uint64_t
          %25 = select %10, %24, %11 : uint64_t
          %26 = neg %25 : uint64_t
          %27 = select %3, %26, %25 : uint64_t
          %28/rest = cast %27 : int64_t
          return %28
        }
        "#,
    );
}

#[test]
fn a_division_of_vectors_with_64_bits_has_a_condition_for_each_component() {
    let source = r#"
        fn f(%0/a: uint64_t2, %1/b: uint64_t2) -> uint64_t2 {
          %2 = rem %0, %1 : uint64_t2
          return %2
        }
    "#;
    // WGSL has no such numbers, and the user hears that about the type in the source.
    check_untouched(&[Lang::Wgsl, Lang::Hlsl], source);
    check(
        Lang::Metal,
        source,
        r#"
        fn f(%0/a: uint64_t2, %1/b: uint64_t2) -> uint64_t2 {
          %2 = swizzle.x %0 : uint64_t
          %3 = swizzle.x %1 : uint64_t
          %4 = bitor %2, %3 : uint64_t
          %5 = shr %4, uint64_t(32) : uint64_t
          %6 = eq %5, uint64_t(0) : bool
          %7 = rem %2, %3 : uint64_t
          %8 = cast %2 : uint
          %9 = cast %3 : uint
          %10 = max %9, uint(1) : uint
          %11 = shr %8, uint(1) : uint
          %12 = div %11, %10 : uint
          %13 = shl %12, uint(1) : uint
          %14 = mul %13, %10 : uint
          %15 = sub %8, %14 : uint
          %16 = ge %15, %10 : bool
          %17 = cast %16 : uint
          %18 = mul %10, %17 : uint
          %19 = sub %15, %18 : uint
          %20 = cast %19 : uint64_t
          %21 = select %6, %20, %7 : uint64_t
          %22 = swizzle.y %0 : uint64_t
          %23 = swizzle.y %1 : uint64_t
          %24 = bitor %22, %23 : uint64_t
          %25 = shr %24, uint64_t(32) : uint64_t
          %26 = eq %25, uint64_t(0) : bool
          %27 = rem %22, %23 : uint64_t
          %28 = cast %22 : uint
          %29 = cast %23 : uint
          %30 = max %29, uint(1) : uint
          %31 = shr %28, uint(1) : uint
          %32 = div %31, %30 : uint
          %33 = shl %32, uint(1) : uint
          %34 = mul %33, %30 : uint
          %35 = sub %28, %34 : uint
          %36 = ge %35, %30 : bool
          %37 = cast %36 : uint
          %38 = mul %30, %37 : uint
          %39 = sub %35, %38 : uint
          %40 = cast %39 : uint64_t
          %41 = select %26, %40, %27 : uint64_t
          %42 = make %21, %41 : uint64_t2
          return %42
        }
        "#,
    );
}
