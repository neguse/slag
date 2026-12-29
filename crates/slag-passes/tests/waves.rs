//! Threads exchange only what the target lets them exchange.

mod common;

use common::*;
use slag_base::{Diags, List};
use slag_ir::*;
use slag_passes::*;

fn check(platform: Platform, func: &str, expected: &str) {
    let (mut m, names) = read(func);
    waves::settle(&mut m, &platform);
    let order = calls::callees_first(&m, &names, &mut Diags::new()).unwrap();
    let m: Module<Mono> = compact::compact(&m, &order);
    let problems = verify(&m, &names);
    let text = print(&m, &names).to_string();
    assert!(problems.is_empty(), "{problems:#?}\n{text}");
    expect(&text, expected);
}

const TRUTH: &str = "
fn f(%0/x: bool2) -> bool2 export 32 {
  %1 = wave.or %0 : bool2
  %2 = wave.read_first %1 : bool2
  return %2
}
";

#[test]
fn truth_values_go_as_numbers() {
    for lang in [Lang::Metal, Lang::Wgsl] {
        check(
            Platform::new(lang),
            TRUTH,
            "
            fn f(%0/x: bool2) -> bool2 export 32 {
              %1 = cast %0 : uint2
              %2 = wave.or %1 : uint2
              %3 = cast %2 : bool2
              %4 = cast %3 : uint2
              %5 = wave.read_first %4 : uint2
              %6 = cast %5 : bool2
              return %6
            }
            ",
        );
    }
}

#[test]
fn bits_of_a_wave_are_joined_without_a_sign() {
    check(
        Platform::new(Lang::Hlsl),
        "
        fn f(%0/x: int, %1/y: int64_t, %2/z: uint, %3/mask: uint4) -> int export 32 {
            %4 = wave.xor %0 : int
            %5 = wave.and %1 : int64_t
            %6 = wave.or %2 : uint
            %7 = wave.prefix_and %4, %3 : int
            %8 = cast %5 : int
            %9 = cast %6 : int
            %10 = add %7, %8 : int
            %11 = add %10, %9 : int
            return %11
        }
        ",
        "
        fn f(%0/x: int, %1/y: int64_t, %2/z: uint, %3/mask: uint4) -> int export 32 {
          %4 = cast %0 : uint
          %5 = wave.xor %4 : uint
          %6 = cast %5 : int
          %7 = cast %1 : uint64_t
          %8 = wave.and %7 : uint64_t
          %9 = cast %8 : int64_t
          %10 = wave.or %2 : uint
          %11 = wave.prefix_and %6, %3 : int
          %12 = cast %9 : int
          %13 = cast %10 : int
          %14 = add %11, %12 : int
          %15 = add %14, %13 : int
          return %15
        }
        ",
    );
}

#[test]
fn a_question_stays_a_question() {
    let text = "
        fn f(%0/x: bool) -> bool export 32 {
          %1 = wave.all_true %0 : bool
          %2 = wave.quad_any %1 : bool
          return %2
        }
    ";
    for lang in [Lang::Metal, Lang::Wgsl, Lang::Hlsl, Lang::Dxil] {
        check(Platform::new(lang), text, text);
    }
}

const LANES: &str = "
fn f(%0/x: float2, %1/lane: int) -> float2 export 32 {
  %2 = wave.quad_read_lane %0, uint(2) : float2
  %3 = wave.quad_read_lane %2, %1 : float2
  return %3
}
";

#[test]
fn an_unknown_thread_of_a_quad_is_chosen_from_all_four() {
    let old = Platform {
        version: (1, 3),
        ..Platform::new(Lang::Spirv)
    };
    for platform in [Platform::new(Lang::Glsl), Platform::new(Lang::Wgsl), old] {
        check(
            platform,
            LANES,
            "
            fn f(%0/x: float2, %1/lane: int) -> float2 export 32 {
              %2 = wave.quad_read_lane %0, uint(2) : float2
              %3 = wave.quad_read_lane %2, int(0) : float2
              %4 = wave.quad_read_lane %2, int(1) : float2
              %5 = eq %1, int(1) : bool
              %6 = select %5, %4, %3 : float2
              %7 = wave.quad_read_lane %2, int(2) : float2
              %8 = eq %1, int(2) : bool
              %9 = select %8, %7, %6 : float2
              %10 = wave.quad_read_lane %2, int(3) : float2
              %11 = eq %1, int(3) : bool
              %12 = select %11, %10, %9 : float2
              return %12
            }
            ",
        );
    }
}

#[test]
fn targets_that_read_any_thread_of_a_quad_do_so() {
    for lang in [Lang::Spirv, Lang::Hlsl, Lang::Dxil, Lang::Metal] {
        check(Platform::new(lang), LANES, LANES);
    }
}

#[test]
fn clusters_have_a_size_that_is_a_power_of_two() {
    // The mask of a set of threads stands in the same place as the size of a cluster, and has none.
    let (m, _) = read(
        "
        fn f(%0/x: uint, %1/mask: uint4, %2/late: uint) -> uint export 32 {
          %3 = wave.sum %0, uint(3) : uint
          %4 = wave.max %3, uint(4294967295) : uint
          %5 = wave.rotate %4, uint(1), uint(0) : uint
          %6 = wave.rotate %5, uint(3), uint(8) : uint
          %7 = wave.sum %6, uint(1) : uint
          %8 = wave.prefix_sum %7, %1 : uint
          %9 = wave.sum %8, %2 : uint
          %10 = wave.sum %9 : uint
          return %10
        }
        ",
    );
    let funcs: List<FuncId> = m.funcs.ids().collect();
    let mut diags = Diags::new();
    waves::check(&m, &funcs, &mut diags);
    let said: Vec<String> = diags
        .iter()
        .map(|d| format!("{} {}", d.code, d.message))
        .collect();
    let of = |n: i32| format!("S0518 a cluster of {n} threads has an undefined result");
    assert_eq!(said, [of(3), of(-1), of(0)]);
}
