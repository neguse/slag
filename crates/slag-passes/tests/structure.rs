//! Jumps in the form of structured languages.

mod common;

use common::*;
use slag_base::Names;
use slag_ir::*;
use slag_passes::*;

fn structured(m: &Module<Mono>, names: &Names, first: bool) -> Module<Mono> {
    let mut new = m.clone();
    let (mut t, funcs) = split(&mut new);
    for (id, f) in funcs.iter_mut() {
        if first {
            clean(&mut f.body, &mut t);
        } else {
            cases::join_cases(&mut f.body, &mut t);
        }
        structure::structure(&mut f.body, &mut t);
        if let Some(i) = unstructured_jump(&f.body) {
            let mut one = m.clone();
            let i = i.0;
            one.funcs[id].body = f.body.clone();
            panic!("jump {i}\n{}", print(&one, names));
        }
        tidy::tidy(&mut f.body, &mut t, true);
        assert_eq!(unstructured_jump(&f.body), None, "after tidying");
    }
    new
}

#[test]
fn random_programs_compute_the_same() {
    check_sizes(random::Options::default(), |m, n| {
        Some(structured(m, n, true))
    });
}

#[test]
fn random_programs_with_variables_compute_the_same() {
    check_sizes(random::Options::default(), |m, n| {
        Some(structured(m, n, false))
    });
}

fn check(text: &str, expected: &str) {
    let (m, names) = read(text);
    let new = structured(&m, &names, true);
    let problems = verify(&new, &names);
    assert!(problems.is_empty(), "{problems:#?}");
    expect(&print(&new, &names), expected);
}

#[test]
fn the_rest_of_a_block_moves_into_the_way_that_leads_there() {
    check(
        r#"
fn f(%0/x: float) -> float {
  %1 = block^0 : float {
    %2 = lt %0, float(0.0) : bool
    if^1 %2 { break^0 float(0.0) } else { break^1 }
    %3 = gt %0, float(1.0) : bool
    if^2 %3 { break^0 float(1.0) } else { break^2 }
    %4 = sin %0 : float
    break^0 %4
  }
  return %1
}
"#,
        r#"
        fn f(%0/x: float) -> float {
          %1 = lt %0, float(0.0) : bool
          %2 = if^1 %1 : float {
            break^1 float(0.0)
          } else {
            %3 = gt %0, float(1.0) : bool
            %4 = if^4 %3 : float {
              break^4 float(1.0)
            } else {
              %5 = sin %0 : float
              break^4 %5
            }
            break^1 %4
          }
          return %2
        }
        "#,
    );
}

#[test]
fn a_jump_out_of_two_loops_is_told_apart_from_the_end_of_the_inner_one() {
    check(
        r#"
fn f(%0/n: int) -> int {
  %1 = loop^0 (%2/i: int = int(0)) : int {
    %3 = lt %2, %0 : bool
    if^1 %3 { break^1 } else { break^0 int(-1) }
    loop^2 (%4/j: int = int(0)) {
      %5 = lt %4, %2 : bool
      if^3 %5 { break^3 } else { break^2 }
      %6 = mul %4, %2 : int
      %7 = eq %6, int(42) : bool
      if^4 %7 { break^0 %4 } else { break^4 }
      continue^2
    } step () {
      %8 = add %4, int(1) : int
      next^2 %8
    }
    continue^0
  } step () {
    %9 = add %2, int(1) : int
    next^0 %9
  }
  return %1
}
"#,
        r#"
        fn f(%0/n: int) -> int {
          %1 = loop^0 (%2/i: int = int(0)) : int {
            %3 = lt %2, %0 : bool
            if^2 %3 {
              break^2
            } else {
              break^0 int(-1)
            }
            %4, %5 = loop^5 (%6/j: int = int(0)) : bool, int {
              %7 = lt %6, %2 : bool
              if^7 %7 {
                break^7
              } else {
                break^5 false, undef<int>
              }
              %8 = mul %6, %2 : int
              %9 = eq %8, int(42) : bool
              if^12 %9 {
                break^5 true, %6
              } else {
                break^12
              }
              continue^5
            } step () {
              %10 = add %6, int(1) : int
              next^5 %10
            }
            if^18 %4 {
              break^0 %5
            } else {
              break^18
            }
            continue^0
          } step () {
            %11 = add %2, int(1) : int
            next^0 %11
          }
          return %1
        }
        "#,
    );
}

#[test]
fn a_condition_at_the_end_of_a_loop_moves_into_its_body() {
    check(
        r#"
fn f(%0/n: int) -> int {
  %1 = loop^0 (%2/i: int = int(0)) : int {
    continue^0
  } step () {
    %3 = add %2, int(3) : int
    %4 = lt %3, %0 : bool
    if^1 %4 { break^1 } else { break^0 %3 }
    next^0 %3
  }
  return %1
}
"#,
        r#"
        fn f(%0/n: int) -> int {
          %1 = loop^0 (%2/i: int = int(0)) : int {
            %3 = add %2, int(3) : int
            %4 = lt %3, %0 : bool
            if^3 %4 {
              break^3
            } else {
              break^0 %3
            }
            continue^0 %3
          } step (%5: int) {
            next^0 %5
          }
          return %1
        }
        "#,
    );
}
