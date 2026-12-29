//! Cleaning up bodies.

mod common;

use common::*;
use slag_base::Names;
use slag_ir::*;
use slag_passes::*;

fn cleaned(m: &Module<Mono>, _: &mut Names) -> Module<Mono> {
    let mut m = m.clone();
    let (mut t, funcs) = split(&mut m);
    for (_, f) in funcs.iter_mut() {
        clean(&mut f.body, &mut t);
    }
    m
}

#[test]
fn random_programs_compute_the_same() {
    check_sizes(random::Options::default(), |m, n| Some(cleaned(m, n)));
}

/// The text of the module after cleaning.
fn clean_text(source: &str) -> String {
    let (m, mut names) = read(source);
    let new = cleaned(&m, &mut names);
    assert_valid(&new, &names, "cleaning");
    print(&new, &names).to_string()
}

#[test]
fn a_variable_becomes_loop_parameters_and_results() {
    let text = clean_text(
        r#"
fn sum(%0/n: int) -> int {
  %1 = var "s" : ptr<local, int>
  %2 = var "i" : ptr<local, int>
  store %1, int(0)
  store %2, int(0)
  loop^1 () {
    %3 = load %2 : int
    %4 = lt %3, %0 : bool
    if^2 %4 {
      break^2
    } else {
      break^1
    }
    %5 = load %1 : int
    %6 = bitand %3, int(1) : int
    %7 = eq %6, int(0) : bool
    if^3 %7 {
      continue^1
    } else {
      break^3
    }
    %8 = add %5, %3 : int
    store %1, %8
    continue^1
  } step () {
    %9 = load %2 : int
    %10 = add %9, int(1) : int
    store %2, %10
    next^1
  }
  %11 = load %1 : int
  return %11
}
"#,
    );
    expect(
        &text,
        r#"
            fn sum(%0/n: int) -> int {
              %1/s = loop^0 (%2/s: int = int(0), %3/i: int = int(0)) : int {
                %4 = lt %3, %0 : bool
                if^2 %4 {
                  break^2
                } else {
                  break^0 %2
                }
                %5 = bitand %3, int(1) : int
                %6 = eq %5, int(0) : bool
                if^7 %6 {
                  continue^0 %2
                } else {
                  break^7
                }
                %7/s = add %2, %3 : int
                continue^0 %7
              } step (%8/s: int) {
                %9/i = add %3, int(1) : int
                next^0 %8, %9
              }
              return %1
            }
            "#,
    );
}

#[test]
fn an_array_with_an_unknown_index_stays_in_memory_and_its_neighbour_does_not() {
    let text = clean_text(
        r#"
struct S { a: int[4], n: int }
fn f(%0/i: int) -> int {
  %1 = var "s" : ptr<local, $S>
  %2 = field_ptr.0 %1 : ptr<local, int[4]>
  store %2, zero<int[4]>
  %3 = field_ptr.1 %1 : ptr<local, int>
  store %3, %0
  %4 = elem_ptr %2, %0 : ptr<local, int>
  store %4, int(7)
  %5 = load %3 : int
  %6 = elem_ptr %2, %5 : ptr<local, int>
  %7 = load %6 : int
  return %7
}
"#,
    );
    expect(
        &text,
        r#"
            struct S { a: int[4], n: int }
            fn f(%0/i: int) -> int {
              %1 = var "s" : ptr<local, int[4]>
              store %1, zero<int[4]>
              %2 = elem_ptr %1, %0 : ptr<local, int>
              store %2, int(7)
              %3 = elem_ptr %1, %0 : ptr<local, int>
              %4 = load %3 : int
              return %4
            }
            "#,
    );
}

/// The other elements are reached from the pointer, although nothing names them.
#[test]
fn an_array_stays_whole_when_a_pointer_leads_to_an_element() {
    let source = "
struct Pair { list: int[2], other: int }
fn f(%0/i: int) -> int {
  %1/a = var : ptr<local, $Pair>
  %2 = field_ptr.0 %1 : ptr<local, int[2]>
  %3 = elem_ptr %2, int(0) : ptr<local, int>
  store %3, %0
  %4 = elem_ptr %2, int(1) : ptr<local, int>
  store %4, int(7)
  %5 = field_ptr.1 %1 : ptr<local, int>
  store %5, int(8)
  %6 = ptr_cast %3 : ptr<device, int>
  %7 = ptr_offset %6, %0 : ptr<device, int>
  %8 = load %7 : int
  %9 = load %5 : int
  %10 = add %8, %9 : int
  return %10
}
";
    expect(
        &clean_text(source),
        "
        struct Pair { list: int[2], other: int }
        fn f(%0/i: int) -> int {
          %1 = var : ptr<local, int[2]>
          %2 = elem_ptr %1, int(0) : ptr<local, int>
          store %2, %0
          %3 = elem_ptr %1, int(1) : ptr<local, int>
          store %3, int(7)
          %4 = ptr_cast %2 : ptr<device, int>
          %5 = ptr_offset %4, %0 : ptr<device, int>
          %6 = load %5 : int
          %7 = add %6, int(8) : int
          return %7
        }
        ",
    );
}

#[test]
fn cases_that_fall_through_share_one_region() {
    let text = clean_text(
        r#"
fn f(%0/x: int) -> int {
  %1 = var "r" : ptr<local, int>
  store %1, int(1)
  switch^1 %0 {
    case int(0) {
      fallthrough
    }
    case int(1) {
      store %1, int(5)
      fallthrough
    }
    case int(2) {
      %2 = load %1 : int
      %3 = mul %2, %0 : int
      store %1, %3
      break^1
    }
    case default {
      break^1
    }
  }
  %4 = load %1 : int
  return %4
}
"#,
    );
    expect(
        &text,
        r#"
            fn f(%0/x: int) -> int {
              %1/r = switch^0 %0 : int {
                case int(0), int(1), int(2) {
                  %2 = switch^1 %0 : uint {
                    case int(0), int(1), default {
                      break^1 uint(0)
                    }
                    case int(2) {
                      break^1 uint(1)
                    }
                  }
                  %3 = le %2, uint(0) : bool
                  %4/r = select %3, int(5), int(1) : int
                  %5/r = mul %4, %0 : int
                  break^0 %5
                }
                case default {
                  break^0 int(1)
                }
              }
              return %1
            }
            "#,
    );
}

#[test]
fn known_conditions_and_unused_code_disappear() {
    let text = clean_text(
        r#"
struct P { x: float, y: float }
const @table: float2[2] in private = const<float2[2]>{const<float2>{float(1.0), float(2.0)}, const<float2>{float(3.0), float(4.0)}}
fn f(%0/v: float3) -> float2 {
  %1 = lt int(3), int(2) : bool
  %2 = if^1 %1 : float {
    %3 = sin float(1.0) : float
    break^1 %3
  } else {
    %4 = make float(8.0), float(0.5) : $P
    %5 = field.1 %4 : float
    break^1 %5
  }
  %6 = loop^2 (%7: float = %2, %8: int = int(0)) : float {
    %9 = eq %8, int(4) : bool
    if^3 %9 {
      break^2 %7
    } else {
      break^3
    }
    continue^2 %7
  } step (%10: float) {
    %11 = add %8, int(1) : int
    next^2 %10, %11
  }
  %12 = elem_ptr @table, int(1) : ptr<private, float2>
  %13 = load %12 : float2
  %14 = swizzle.zy %0 : float2
  %15 = swizzle.y %14 : float
  %16 = make %6, %15 : float2
  %17 = mul %16, %13 : float2
  return %17
}
"#,
    );
    expect(
        &text,
        r#"
            struct P { x: float, y: float }
            const @table: float2[2] in private = const<float2[2]>{const<float2>{float(1.0), float(2.0)}, const<float2>{float(3.0), float(4.0)}}
            fn f(%0/v: float3) -> float2 {
              %1 = swizzle.y %0 : float
              %2 = make float(0.5), %1 : float2
              %3 = mul %2, const<float2>{float(3.0), float(4.0)} : float2
              return %3
            }
            "#,
    );
}

#[test]
fn a_region_that_no_value_selects_disappears() {
    let text = clean_text(
        r#"
fn f(%0/x: int) -> int {
  %1 = switch^0 %0 : int {
    case { %2 = add %0, int(1) : int break^0 %2 }
    case int(3) { fallthrough }
    case { break^0 int(5) }
    case { break^0 int(6) }
    case default { break^0 int(7) }
  }
  return %1
}
"#,
    );
    expect(
        &text,
        r#"
        fn f(%0/x: int) -> int {
          %1 = switch^0 %0 : int {
            case int(3) {
              break^0 int(5)
            }
            case default {
              break^0 int(7)
            }
          }
          return %1
        }
        "#,
    );
}

#[test]
fn the_row_of_a_matrix_with_one_column_is_a_number() {
    let text = clean_text(
        r#"
fn f(%0/x: float) -> float2 {
  %1 = splat %0 : float2x1
  %2 = elem %1, uint(1) : float
  %3 = splat %0 : float2x3
  %4 = elem %3, uint(0) : float3
  %5 = swizzle.x %4 : float
  %6 = add %5, float(1.0) : float
  %7 = make %2, %6 : float2
  return %7
}
"#,
    );
    expect(
        &text,
        r#"
        fn f(%0/x: float) -> float2 {
          %1 = add %0, float(1.0) : float
          %2 = make %0, %1 : float2
          return %2
        }
        "#,
    );
}

/// The code of the chosen case goes on in the next one, so the switch cannot become that case alone.
/// The order in memory is part of the type, and it does not change what a row is.
#[test]
fn a_matrix_that_is_turned_twice_is_the_same() {
    let text = clean_text(
        r#"
fn f(%0/a: float2, %1/b: float2, %2/c: float2, %3/m: float3x2) -> float3 {
  %4 = make %0, %1, %2 : float3x2c
  %5 = transpose %4 : float2x3
  %6 = elem %5, int(1) : float3
  %7 = transpose %3 : float2x3c
  %8 = transpose %7 : float3x2
  %9 = elem %8, int(2) : float2
  %10 = swizzle.xxy %9 : float3
  %11 = add %6, %10 : float3
  return %11
}
"#,
    );
    expect(
        &text,
        r#"
fn f(%0/a: float2, %1/b: float2, %2/c: float2, %3/m: float3x2) -> float3 {
  %4 = make %0, %1, %2 : float3x2c
  %5 = transpose %4 : float2x3
  %6 = elem %5, int(1) : float3
  %7 = elem %3, int(2) : float2
  %8 = swizzle.xxy %7 : float3
  %9 = add %6, %8 : float3
  return %9
}
"#,
    );
}

#[test]
fn a_known_case_that_falls_through_keeps_the_next_one() {
    let text = clean_text(
        r#"
fn f(%0/x: int) -> int {
  %1 = var : ptr<local, int>
  store %1, %0
  switch^0 int(1) {
  case int(1) {
    store %1, int(5)
    fallthrough
  }
  case int(2) {
    %2 = load %1 : int
    %3 = add %2, %0 : int
    store %1, %3
    break^0
  }
  case default { break^0 }
  }
  %4 = load %1 : int
  return %4
}
"#,
    );
    expect(
        &text,
        r#"
        fn f(%0/x: int) -> int {
          %1 = add int(5), %0 : int
          return %1
        }
        "#,
    );
}

#[test]
fn leaving_early_disappears_when_nothing_is_left_to_do() {
    let text = clean_text(
        r#"
param @o: structured<int, rw, target> in handle
fn pass(%0/x: int) -> void {
  %1 = lt %0, int(3) : bool
  if^1 %1 {
    return
  } else {
    break^1
  }
  %2 = eq %0, int(4) : bool
  if^2 %2 {
    %3 = eq %0, int(5) : bool
    if^3 %3 {
      return
    } else {
      break^3
    }
    %4 = add %0, int(1) : int
    break^2
  } else {
    break^2
  }
  return
}
fn keep(%0/x: int) -> void {
  %1 = lt %0, int(3) : bool
  block^1 {
    if^2 %1 {
      break^1
    } else {
      break^2
    }
    %2 = add %0, int(1) : int
    break^1
  }
  if^3 %1 {
    return
  } else {
    break^3
  }
  %3 = load @o : structured<int, rw, target>
  %4 = buf_ptr %3, int(0) : ptr<storage, int>
  store %4, %0
  return
}
"#,
    );
    expect(
        &text,
        r#"
            param @o: structured<int, rw, target> in handle
            fn pass(%0/x: int) -> void {
              return
            }
            fn keep(%0/x: int) -> void {
              %1 = lt %0, int(3) : bool
              if^1 %1 {
                return
              } else {
                break^1
              }
              %2 = load @o : structured<int, rw, target>
              %3 = buf_ptr %2, int(0) : ptr<storage, int>
              store %3, %0
              return
            }
            "#,
    );
}

/// A device may read the smallest numbers of `half` as zero, but every one keeps those of the types with 8 bits.
#[test]
fn the_smallest_numbers_of_eight_bits_are_calculated() {
    let text = clean_text(
        r#"
fn read() -> float4 {
  %0 = cast float(0.001953125) : FloatE4M3
  %1 = cast %0 : float
  %2 = cast float(0.0009765625) : FloatE4M3
  %3 = cast %2 : float
  %4 = cast float(0.0000152587890625) : FloatE5M2
  %5 = cast %4 : float
  %6 = cast float(0.000000059604644775390625) : half
  %7 = cast %6 : float
  %8 = make %1, %3, %5, %7 : float4
  return %8
}
"#,
    );
    expect(
        &text,
        r#"
        fn read() -> float4 {
          %0 = cast float(5.9604645e-8) : half
          %1 = cast %0 : float
          %2 = make float(0.001953125), float(0.0), float(1.5258789e-5), %1 : float4
          return %2
        }
"#,
    );
}

#[test]
fn comparing_with_a_known_truth_value_leaves_the_condition() {
    let text = clean_text(
        "
fn f(%0/x: bool, %1/v: bool2) -> bool {
  %2 = eq %0, true : bool
  %3 = ne false, %2 : bool
  %4 = eq false, %3 : bool
  %5 = ne %1, const<bool2>{true, true} : bool2
  %6 = all %5 : bool
  %7 = and %4, %6 : bool
  %8 = eq %7, %0 : bool
  return %8
}
",
    );
    expect(
        &text,
        "
        fn f(%0/x: bool, %1/v: bool2) -> bool {
          %2 = not %0 : bool
          %3 = not %1 : bool2
          %4 = all %3 : bool
          %5 = and %2, %4 : bool
          %6 = eq %5, %0 : bool
          return %6
        }
        ",
    );
}

/// `!x` of an integer is an integer again, so `if (!x)` turns a truth value into a number and back.
#[test]
fn a_truth_value_becomes_the_last_type_at_once() {
    let text = clean_text(
        "
fn f(%0/x: bool, %1/v: bool2, %2/n: int) -> float2 {
  %3 = cast %0 : int
  %4 = cast %3 : bool
  %5 = cast %1 : uint2
  %6 = cast %5 : float2
  %7 = cast %2 : bool
  %8 = cast %7 : float
  %9 = select %4, %8, float(2.0) : float
  %10 = splat %9 : float2
  %11 = add %6, %10 : float2
  return %11
}
",
    );
    expect(
        &text,
        "
        fn f(%0/x: bool, %1/v: bool2, %2/n: int) -> float2 {
          %3 = cast %1 : float2
          %4 = cast %2 : bool
          %5 = cast %4 : float
          %6 = select %0, %5, float(2.0) : float
          %7 = splat %6 : float2
          %8 = add %3, %7 : float2
          return %8
        }
        ",
    );
}

/// `list[n++] = a; list[n++] = b;` in a loop has to raise `n` by 2 in one step, or compilers behind slag do not see how far apart the elements are.
/// The sum of signed constants stays apart when it does not fit, because MSL leaves open what `x + (a + b)` is then.
#[test]
fn constants_of_several_steps_come_together() {
    let text = clean_text(
        "
fn main(%0/n: uint, %1/v: int3) -> uint {
  %2 = add %0, uint(1) : uint
  %3 = add uint(4294967295), %2 : uint
  %4 = add %3, uint(2) : uint
  %5 = sub %4, uint(3) : uint
  %6 = sub %5, uint(4) : uint
  %7 = mul %6, uint(6) : uint
  %8 = mul %7, uint(7) : uint
  %9 = bitand %8, uint(12) : uint
  %10 = bitand %9, uint(6) : uint
  %11 = add %1, const<int3>{int(1), int(1), int(1)} : int3
  %12 = add %11, const<int3>{int(2), int(2), int(2)} : int3
  %13 = swizzle.x %12 : int
  %14 = cast %13 : uint
  %15 = shl %14, uint(1) : uint
  %16 = shl %15, uint(1) : uint
  %17 = bitxor %10, %16 : uint
  %18 = add %13, int(2147483647) : int
  %19 = add %18, int(2) : int
  %20 = mul %13, int(65536) : int
  %21 = mul %20, int(-32769) : int
  %22 = add %19, %21 : int
  %23 = cast %22 : uint
  %24 = bitxor %17, %23 : uint
  return %24
}
",
    );
    assert_eq!(
        text,
        "\
fn main(%0/n: uint, %1/v: int3) -> uint {
  %2 = add %0, uint(2) : uint
  %3 = sub %2, uint(7) : uint
  %4 = mul %3, uint(42) : uint
  %5 = bitand %4, uint(4) : uint
  %6 = add %1, const<int3>{int(3), int(3), int(3)} : int3
  %7 = swizzle.x %6 : int
  %8 = cast %7 : uint
  %9 = shl %8, uint(1) : uint
  %10 = shl %9, uint(1) : uint
  %11 = bitxor %5, %10 : uint
  %12 = add %7, int(2147483647) : int
  %13 = add %12, int(2) : int
  %14 = mul %7, int(65536) : int
  %15 = mul %14, int(-32769) : int
  %16 = add %13, %15 : int
  %17 = cast %16 : uint
  %18 = bitxor %11, %17 : uint
  return %18
}
"
    );
}

/// Compilers for HLSL before shader model 6.0 lose what is in such a `switch`.
#[test]
fn a_switch_with_one_region_runs_it_for_every_value() {
    let text = clean_text(
        r#"
fn f(%0/x: int, %1/y: int) -> int {
  %2 = switch^0 %0 : int {
    case int(0), default {
      %3 = eq %1, int(3) : bool
      if^1 %3 { break^0 int(1) } else { break^1 }
      %4 = mul %0, %1 : int
      break^0 %4
    }
  }
  %5 = switch^2 %0 : int {
    case default { %6 = add %2, %1 : int break^2 %6 }
  }
  return %5
}
"#,
    );
    expect(
        &text,
        r#"
        fn f(%0/x: int, %1/y: int) -> int {
          %2 = block^0 : int {
            %3 = eq %1, int(3) : bool
            if^2 %3 {
              break^0 int(1)
            } else {
              break^2
            }
            %4 = mul %0, %1 : int
            break^0 %4
          }
          %5 = add %2, %1 : int
          return %5
        }
        "#,
    );
}
