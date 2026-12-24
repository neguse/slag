//! Values that are computed once instead of again and again.

mod common;

use common::*;
use slag_base::Names;
use slag_ir::*;
use slag_passes::*;

fn once(m: &Module<Mono>, _: &mut Names) -> Module<Mono> {
    let mut m = m.clone();
    once::compute_once(&mut m);
    m
}

fn once_text(source: &str) -> String {
    let (m, mut names) = read(source);
    let new = once(&m, &mut names);
    assert_valid(&new, &names, "computing once");
    print(&new, &names).to_string()
}

#[test]
fn random_programs_compute_the_same() {
    check_sizes(random::Options::default(), |m, n| Some(once(m, n)));
}

/// The place of a pixel is needed twice in a round, and is not the same in the next one.
#[test]
fn a_repeated_value_gets_the_first_result() {
    let text = once_text(
        r#"
fn f(%0/p: uint, %1/n: uint) -> uint {
  %2 = add %0, %1 : uint
  %3 = loop^1 (%4: uint = uint(0)) : uint {
    %5 = add %0, %1 : uint
    %6 = mul %5, %4 : uint
    %7 = mul %2, %4 : uint
    %8 = add %6, %7 : uint
    %9 = lt %8, %1 : bool
    if^2 %9 {
      break^2
    } else {
      break^1 %8
    }
    continue^1 %8
  } step (%10: uint) {
    %11 = mul %2, %10 : uint
    next^1 %11
  }
  return %3
}
"#,
    );
    expect(
        &text,
        r#"
            fn f(%0/p: uint, %1/n: uint) -> uint {
              %2 = add %0, %1 : uint
              %3 = loop^1 (%4: uint = uint(0)) : uint {
                %5 = mul %2, %4 : uint
                %6 = add %5, %5 : uint
                %7 = lt %6, %1 : bool
                if^5 %7 {
                  break^5
                } else {
                  break^1 %6
                }
                continue^1 %6
              } step (%8: uint) {
                %9 = mul %2, %8 : uint
                next^1 %9
              }
              return %3
            }
        "#,
    );
}

/// A value of one branch was never computed when the other one runs.
#[test]
fn branches_share_only_what_comes_before_them() {
    let text = once_text(
        r#"
fn f(%0/a: float, %1/c: bool) -> float {
  %2 = if^1 %1 : float {
    %3 = sin %0 : float
    break^1 %3
  } else {
    %4 = sin %0 : float
    %5 = neg %4 : float
    break^1 %5
  }
  %6 = sin %0 : float
  %7 = add %2, %6 : float
  return %7
}
"#,
    );
    expect(
        &text,
        r#"
            fn f(%0/a: float, %1/c: bool) -> float {
              %2 = if^0 %1 : float {
                %3 = sin %0 : float
                break^0 %3
              } else {
                %4 = sin %0 : float
                %5 = neg %4 : float
                break^0 %5
              }
              %6 = sin %0 : float
              %7 = add %2, %6 : float
              return %7
            }
        "#,
    );
}

/// Memory can change in between, except for that of constant buffers.
/// The reads of those stay where they are, but what is computed from them is the same.
#[test]
fn only_constant_memory_gives_the_same_again() {
    let text = once_text(
        r#"
param @c: float in uniform
param @b: structured<float, rw, scalar> in handle bind(buffer 0 0)
fn main() -> void {
  %0 = load @b : structured<float, rw, scalar>
  %1 = buf_ptr %0, uint(0) : ptr<storage, float>
  %2 = load %1 : float
  %3 = load @c : float
  %4 = mul %3, float(2.0) : float
  store %1, %4
  %5 = load %1 : float
  %6 = load @c : float
  %7 = mul %6, float(2.0) : float
  %8 = add %5, %2 : float
  %9 = add %8, %7 : float
  store %1, %9
  return
}
entry compute "main" main threads 1 1 1
"#,
    );
    expect(
        &text,
        r#"
            param @c: float in uniform
            param @b: structured<float, rw, scalar> in handle bind(buffer 0 0)
            fn main() -> void {
              %0 = load @b : structured<float, rw, scalar>
              %1 = buf_ptr %0, uint(0) : ptr<storage, float>
              %2 = load %1 : float
              %3 = load @c : float
              %4 = mul %3, float(2.0) : float
              store %1, %4
              %5 = load %1 : float
              %6 = load @c : float
              %7 = add %5, %2 : float
              %8 = add %7, %4 : float
              store %1, %8
              return
            }
            entry compute "main" main threads 1 1 1
        "#,
    );
}

/// Precise arithmetic may not be replaced by a result that a compiler may have changed.
#[test]
fn precise_arithmetic_is_a_work_of_its_own() {
    let text = once_text(
        r#"
fn f(%0/a: float, %1/b: float) -> float {
  %2 = mul %0, %1 : float
  %3 = mul!1 %0, %1 : float
  %4 = mul!1 %0, %1 : float
  %5 = sub %3, %4 : float
  %6 = add %5, %2 : float
  return %6
}
"#,
    );
    expect(
        &text,
        r#"
            fn f(%0/a: float, %1/b: float) -> float {
              %2 = mul %0, %1 : float
              %3 = mul!1 %0, %1 : float
              %4 = sub %3, %3 : float
              %5 = add %4, %2 : float
              return %5
            }
        "#,
    );
}

/// GLSL looks for the mark in the index itself, so what is computed from a marked value stays where it is used.
#[test]
fn a_marked_index_stays_where_it_is_used() {
    let source = r#"
fn f(%0/i: uint) -> uint {
  %1 = add %0, uint(1) : uint
  %2 = nonuniform %1 : uint
  %3 = mul %2, uint(2) : uint
  %4 = nonuniform %1 : uint
  %5 = mul %4, uint(2) : uint
  %6 = add %3, %5 : uint
  return %6
}
"#;
    expect(&once_text(source), source);
}

/// Such a value is known before the program runs, and a variable would only hide it.
#[test]
fn arithmetic_with_constants_alone_stays_where_it_is_used() {
    let source = r#"
fn f(%0/a: float) -> float {
  %1 = div float(1), float(0) : float
  %2 = mul %0, %1 : float
  %3 = div float(1), float(0) : float
  %4 = mul %2, %3 : float
  %5 = mul %0, %1 : float
  %6 = add %4, %5 : float
  return %6
}
"#;
    expect(
        &once_text(source),
        r#"
            fn f(%0/a: float) -> float {
              %1 = div float(1.0), float(0.0) : float
              %2 = mul %0, %1 : float
              %3 = div float(1.0), float(0.0) : float
              %4 = mul %2, %3 : float
              %5 = add %4, %2 : float
              return %5
            }
        "#,
    );
}
