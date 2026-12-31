//! Jumps in the form of structured languages.

use crate::common::*;
use slag_base::Names;
use slag_ir::*;
use slag_passes::*;

const SPIRV: Jumps = Jumps {
    skips_switch: true,
    step_can_end: false,
};
const OLD_HLSL: Jumps = Jumps {
    skips_switch: false,
    step_can_end: true,
};

fn structured(m: &Module<Mono>, names: &Names, first: bool, jumps: Jumps) -> Module<Mono> {
    let mut new = m.clone();
    let (mut t, funcs) = split(&mut new);
    for (id, f) in funcs.iter_mut() {
        if first {
            clean(&mut f.body, &mut t);
        } else {
            cases::join_cases(&mut f.body, &mut t);
        }
        structure::structure(&mut f.body, &mut t, jumps);
        if let Some(i) = unstructured_jump(&f.body, jumps) {
            // The body speaks of types and constants that only the new tables have.
            let mut one = Module {
                types: t.types.clone(),
                consts: t.consts.clone(),
                ..m.clone()
            };
            let i = i.0;
            one.funcs[id].body = f.body.clone();
            panic!("jump {i}\n{}", print(&one, names));
        }
        tidy::tidy(&mut f.body, &mut t, true);
        if let Some(i) = unstructured_jump(&f.body, jumps) {
            // The body speaks of types and constants that only the new tables have.
            let mut one = Module {
                types: t.types.clone(),
                consts: t.consts.clone(),
                ..m.clone()
            };
            let i = i.0;
            one.funcs[id].body = f.body.clone();
            panic!("jump {i} after tidying\n{}", print(&one, names));
        }
    }
    new
}

#[test]
fn random_programs_compute_the_same() {
    check_sizes(random::Options::default(), |m, n| {
        Some(structured(m, n, true, SPIRV))
    });
}

/// The compiler for older versions of HLSL refuses a `continue` in a `switch`.
#[test]
fn random_programs_without_a_continue_in_a_switch_compute_the_same() {
    let mut found = 0;
    check_sizes(random::Options::default(), |m, n| {
        let usual = structured(m, n, true, SPIRV);
        let mut all = usual.funcs.iter();
        found += usize::from(all.any(|(_, f)| unstructured_jump(&f.body, OLD_HLSL).is_some()));
        Some(structured(m, n, true, OLD_HLSL))
    });
    assert!(found > 0, "no program has such a jump");
}

#[test]
fn random_programs_with_variables_compute_the_same() {
    check_sizes(random::Options::default(), |m, n| {
        Some(structured(m, n, false, SPIRV))
    });
}

fn check(text: &str, expected: &str) {
    check_with(text, SPIRV, expected);
}

fn check_with(text: &str, jumps: Jumps, expected: &str) {
    let (m, names) = read(text);
    let new = structured(&m, &names, true, jumps);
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

const WAY_BACK: &str = r#"
fn f(%0/n: int) -> int {
  %1 = loop^0 (%2/i: int = int(0), %3/sum: int = int(0)) : int {
    %4 = lt %2, %0 : bool
    if^1 %4 { break^1 } else { break^0 %3 }
    %5 = switch^2 %2 : int {
      case int(1) { continue^0 %3 }
      case int(2) { break^2 int(5) }
      case default { break^2 %2 }
    }
    %6 = add %3, %5 : int
    continue^0 %6
  } step (%7: int) {
    %8 = add %2, int(1) : int
    next^0 %8, %7
  }
  return %1
}
"#;

#[test]
fn a_continue_stays_in_a_switch_where_the_language_allows_it() {
    check_with(
        WAY_BACK,
        SPIRV,
        r#"
        fn f(%0/n: int) -> int {
          %1 = loop^0 (%2/i: int = int(0), %3/sum: int = int(0)) : int {
            %4 = lt %2, %0 : bool
            if^2 %4 {
              break^2
            } else {
              break^0 %3
            }
            %5 = switch^5 %2 : int {
              case int(1) {
                continue^0 %3
              }
              case int(2) {
                break^5 int(5)
              }
              case default {
                break^5 %2
              }
            }
            %6 = add %3, %5 : int
            continue^0 %6
          } step (%7: int) {
            %8 = add %2, int(1) : int
            next^0 %8, %7
          }
          return %1
        }
        "#,
    );
}

/// The `switch` says how it was left, and the way back follows it.
#[test]
fn a_continue_moves_behind_the_switch_for_older_versions_of_hlsl() {
    check_with(
        WAY_BACK,
        OLD_HLSL,
        r#"
        fn f(%0/n: int) -> int {
          %1 = loop^0 (%2/i: int = int(0), %3/sum: int = int(0)) : int {
            %4 = lt %2, %0 : bool
            if^2 %4 {
              break^2
            } else {
              break^0 %3
            }
            %5, %6 = switch^5 %2 : int, bool {
              case int(1) {
                break^5 undef<int>, true
              }
              case int(2) {
                break^5 int(5), false
              }
              case default {
                break^5 %2, false
              }
            }
            if^9 %6 {
              continue^0 %3
            } else {
              break^9
            }
            %7 = add %3, %5 : int
            continue^0 %7
          } step (%8: int) {
            %9 = add %2, int(1) : int
            next^0 %9, %8
          }
          return %1
        }
        "#,
    );
}

/// In SPIR-V, the second region of a loop has to lead to the next round.
#[test]
fn a_step_that_ends_the_shader_moves_into_the_body() {
    check(
        r#"
fn f(%0/n: int) -> int {
  %1 = loop^0 (%2/i: int = int(0)) : int {
    %3 = lt %2, %0 : bool
    if^1 %3 { break^1 } else { break^0 %2 }
    continue^0
  } step () {
    end_hit.ignore
    unreachable
  }
  return %1
}
"#,
        r#"
fn f(%0/n: int) -> int {
  loop^0 () {
    %1 = lt int(0), %0 : bool
    if^2 %1 {
      break^2
    } else {
      break^0
    }
    end_hit.ignore
    unreachable
  } step () {
    unreachable
  }
  return int(0)
}
"#,
    );
}

/// Both ways through the condition at the end of the step leave it, so nothing comes behind it.
/// SPIR-V wants to see a way to the next round from there all the same, and its emitter makes one.
#[test]
fn a_block_in_a_step_can_have_a_place_that_nothing_reaches() {
    check(
        r#"
static @b: int in private = int(0)
fn f(%0/n: int) -> int {
  %1 = loop^0 (%2/i: int = int(0)) : int {
    %3 = lt %2, %0 : bool
    if^1 %3 { break^1 } else { break^0 %2 }
    continue^0
  } step () {
    %4 = block^2 : int {
      %5 = eq %2, int(3) : bool
      if^3 %5 {
        %6 = eq %0, int(5) : bool
        if^4 %6 {
          %7 = eq %0, int(6) : bool
          if^5 %7 { break^2 int(1) } else { break^5 }
          store @b, int(1)
          break^4
        } else {
          store @b, int(2)
          break^4
        }
        store @b, %2
        break^2 %2
      } else {
        break^3
      }
      break^2 int(4)
    }
    %8 = add %2, %4 : int
    next^0 %8
  }
  return %1
}
"#,
        r#"
static @b: int in private = int(0)
fn f(%0/n: int) -> int {
  %1 = loop^0 (%2/i: int = int(0)) : int {
    %3 = lt %2, %0 : bool
    if^2 %3 {
      break^2
    } else {
      break^0 %2
    }
    continue^0
  } step () {
    %4 = eq %2, int(3) : bool
    %5 = loop^7 () : int {
      if^8 %4 {
        %6 = eq %0, int(5) : bool
        if^10 %6 {
          %7 = eq %0, int(6) : bool
          if^12 %7 {
            break^7 int(1)
          } else {
            break^12
          }
          store @b, int(1)
          break^10
        } else {
          store @b, int(2)
          break^10
        }
        store @b, %2
        break^7 %2
      } else {
        break^7 int(4)
      }
      unreachable
    } step () {
      unreachable
    }
    %8 = add %2, %5 : int
    next^0 %8
  }
  return %1
}
"#,
    );
}

#[test]
fn a_step_that_can_end_the_shader_moves_into_the_body() {
    let text = r#"
fn f(%0/n: int) -> int {
  %1 = loop^0 (%2/i: int = int(0)) : int {
    %3 = lt %2, %0 : bool
    if^1 %3 { break^1 } else { break^0 %2 }
    %4 = eq %2, int(7) : bool
    if^2 %4 { continue^0 %4 } else { break^2 }
    %5 = eq %2, int(8) : bool
    continue^0 %5
  } step (%6: bool) {
    if^3 %6 { end_hit.ignore unreachable } else { break^3 }
    %7 = add %2, int(1) : int
    next^0 %7
  }
  return %1
}
"#;
    check(
        text,
        r#"
fn f(%0/n: int) -> int {
  %1 = loop^0 (%2/i: int = int(0)) : int {
    %3 = lt %2, %0 : bool
    if^2 %3 {
      break^2
    } else {
      break^0 %2
    }
    %4 = eq %2, int(7) : bool
    %5 = if^6 %4 : bool {
      break^6 %4
    } else {
      %6 = eq %2, int(8) : bool
      break^6 %6
    }
    if^10 %5 {
      end_hit.ignore
      unreachable
    } else {
      break^10
    }
    %7 = add %2, int(1) : int
    continue^0 %7
  } step (%8: int) {
    next^0 %8
  }
  return %1
}
"#,
    );
    check_with(
        text,
        OLD_HLSL,
        r#"
fn f(%0/n: int) -> int {
  %1 = loop^0 (%2/i: int = int(0)) : int {
    %3 = lt %2, %0 : bool
    if^2 %3 {
      break^2
    } else {
      break^0 %2
    }
    %4 = eq %2, int(7) : bool
    if^6 %4 {
      continue^0 %4
    } else {
      break^6
    }
    %5 = eq %2, int(8) : bool
    continue^0 %5
  } step (%6: bool) {
    if^11 %6 {
      end_hit.ignore
      unreachable
    } else {
      break^11
    }
    %7 = add %2, int(1) : int
    next^0 %7
  }
  return %1
}
"#,
    );
}
