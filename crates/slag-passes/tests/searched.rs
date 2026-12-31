//! What a program searches with an index that only the running shader knows lies in memory.

use crate::common::*;
use slag_base::Names;
use slag_ir::*;
use slag_passes::*;

fn settled(m: &Module<Mono>, lang: Lang, names: &mut Names) -> Module<Mono> {
    let mut m = m.clone();
    searched::index_memory(&mut m, &Platform::new(lang), names);
    m
}
fn check(lang: Lang, text: &str, expected: &str) {
    let (m, mut names) = read(text);
    let mut m = settled(&m, lang, &mut names);
    // The program does not take the parts out itself any more.
    let (mut t, funcs) = split(&mut m);
    for (_, f) in funcs.iter_mut() {
        clean(&mut f.body, &mut t);
    }
    assert_valid(&m, &names, "what is searched");
    expect(print(&m, &names).as_ref(), expected);
}

#[test]
fn random_programs_compute_the_same() {
    for (lists, lang) in [(40, Lang::Spirv), (0, Lang::Wgsl), (40, Lang::Metal)] {
        let options = random::Options {
            lists,
            ..Default::default()
        };
        let (mut all, mut changed) = (0, 0);
        check_sizes(options, |m, names| {
            let new = settled(m, lang, names);
            let count = |m: &Module<Mono>| {
                let insts = m.funcs.iter().flat_map(|(_, f)| f.body.insts.iter());
                insts.filter(|(_, i)| i.op == Op::ElemPtr).count()
            };
            all += 1;
            changed += usize::from(count(&new) > count(m));
            Some(new)
        });
        assert!(
            changed > all / 10,
            "only {changed} of {all} search something"
        );
    }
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

/// Direct3D takes any index for a cooperative matrix, but no variable of the program can be one.
#[test]
fn a_cooperative_matrix_is_no_table_of_direct3d() {
    let text = r#"
        fn main(%0/i: uint) -> float {
          %1 = elem zero<coopmat<float, 4, 16, sum, workgroup>>, %0 : float
          return %1
        }
        "#;
    check(Lang::Dxil, text, text);
    check(Lang::Hlsl, text, text);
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

/// A round would write all of it again otherwise.
#[test]
fn a_list_is_written_in_front_of_the_loops() {
    check(
        Lang::Spirv,
        "
        struct Item { count: uint, rows: float[4][2] }
        fn main(%0/s: $Item, %1/n: uint) -> float {
          %2 = loop^1 (%3/i: uint = uint(0), %4/sum: float = float(0)) : float {
            %5 = lt %3, %1 : bool
            if^2 %5 {
              break^2
            } else {
              break^1 %4
            }
            %6 = loop^3 (%7/k: uint = uint(0), %8/part: float = %4) : float {
              %9 = lt %7, %3 : bool
              if^4 %9 {
                break^4
              } else {
                break^3 %8
              }
              %10 = field.1 %0 : float[4][2]
              %11 = elem %10, uint(1) : float[4]
              %12 = elem %11, %7 : float
              %13 = add %8, %12 : float
              continue^3 %13
            } step (%14: float) {
              %15 = add %7, uint(1) : uint
              next^3 %15, %14
            }
            continue^1 %6
          } step (%16: float) {
            %17 = add %3, uint(1) : uint
            next^1 %17, %16
          }
          return %2
        }
        ",
        "
        struct Item { count: uint, rows: float[4][2] }
        fn main(%0/s: $Item, %1/n: uint) -> float {
          %2 = var : ptr<local, float[4]>
          %3 = field.1 %0 : float[4][2]
          %4 = elem %3, uint(1) : float[4]
          store %2, %4
          %5 = loop^4 (%6/i: uint = uint(0), %7/sum: float = float(0.0)) : float {
            %8 = lt %6, %1 : bool
            if^6 %8 {
              break^6
            } else {
              break^4 %7
            }
            %9 = loop^9 (%10/k: uint = uint(0), %11/part: float = %7) : float {
              %12 = lt %10, %6 : bool
              if^11 %12 {
                break^11
              } else {
                break^9 %11
              }
              %13 = elem_ptr %2, %10 : ptr<local, float>
              %14 = load %13 : float
              %15 = add %11, %14 : float
              continue^9 %15
            } step (%16: float) {
              %17 = add %10, uint(1) : uint
              next^9 %17, %16
            }
            continue^4 %9
          } step (%18: float) {
            %19 = add %6, uint(1) : uint
            next^4 %19, %18
          }
          return %5
        }
        ",
    );
}

/// The first place that needs it writes the variable for all others.
#[test]
fn each_part_has_one_variable() {
    check(
        Lang::Spirv,
        "
        struct Pair { a: float[4], b: float[4] }
        fn main(%0/s: $Pair, %1/i: uint, %2/c: bool) -> float {
          %3 = field.0 %0 : float[4]
          %4 = elem %3, uint(2) : float
          %5 = if^1 %2 : float {
            %6 = field.0 %0 : float[4]
            %7 = elem %6, %1 : float
            break^1 %7
          } else {
            %8 = field.1 %0 : float[4]
            %9 = elem %8, %1 : float
            %10 = add %1, uint(1) : uint
            %11 = field.0 %0 : float[4]
            %12 = elem %11, %10 : float
            %13 = add %9, %12 : float
            break^1 %13
          }
          %14 = add %4, %5 : float
          return %14
        }
        ",
        "
        struct Pair { a: float[4], b: float[4] }
        fn main(%0/s: $Pair, %1/i: uint, %2/c: bool) -> float {
          %3 = var : ptr<local, float[4]>
          %4 = var : ptr<local, float[4]>
          %5 = field.0 %0 : float[4]
          %6 = elem %5, uint(2) : float
          %7 = field.0 %0 : float[4]
          store %3, %7
          %8 = if^6 %2 : float {
            %9 = elem_ptr %3, %1 : ptr<local, float>
            %10 = load %9 : float
            break^6 %10
          } else {
            %11 = field.1 %0 : float[4]
            store %4, %11
            %12 = elem_ptr %4, %1 : ptr<local, float>
            %13 = load %12 : float
            %14 = add %1, uint(1) : uint
            %15 = elem_ptr %3, %14 : ptr<local, float>
            %16 = load %15 : float
            %17 = add %13, %16 : float
            break^6 %17
          }
          %18 = add %6, %8 : float
          return %18
        }
        ",
    );
}

/// What a loop hands to its rounds is not there in front of the loop, but it is there between two rounds.
#[test]
fn what_a_loop_hands_on_is_written_in_each_round() {
    check(
        Lang::Wgsl,
        "
        struct Item { count: uint, list: float[4] }
        fn main(%0/s: $Item, %1/i: uint) -> float {
          %2 = loop^1 (%3/now: $Item = %0) : float {
            %4 = field.1 %3 : float[4]
            %5 = elem %4, %1 : float
            %6 = lt %5, float(9) : bool
            if^2 %6 {
              break^2
            } else {
              break^1 %5
            }
            continue^1
          } step () {
            %7 = field.1 %3 : float[4]
            %8 = field.0 %3 : uint
            %9 = elem %7, %8 : float
            %10 = make %9, %9, %9, float(10) : float[4]
            %11 = make %8, %10 : $Item
            next^1 %11
          }
          return %2
        }
        ",
        "
        struct Item { count: uint, list: float[4] }
        fn main(%0/s: $Item, %1/i: uint) -> float {
          %2 = var : ptr<local, float[4]>
          %3 = loop^1 (%4/now: $Item = %0) : float {
            %5 = field.1 %4 : float[4]
            store %2, %5
            %6 = elem_ptr %2, %1 : ptr<local, float>
            %7 = load %6 : float
            %8 = lt %7, float(9.0) : bool
            if^7 %8 {
              break^7
            } else {
              break^1 %7
            }
            continue^1
          } step () {
            %9 = field.0 %4 : uint
            %10 = elem_ptr %2, %9 : ptr<local, float>
            %11 = load %10 : float
            %12 = make %11, %11, %11, float(10.0) : float[4]
            %13 = make %9, %12 : $Item
            next^1 %13
          }
          return %3
        }
        ",
    );
}

/// Nothing has set the list, so there is nothing to write into memory for it, and each of its parts is as unset as the whole.
#[test]
fn a_part_of_a_list_that_nothing_has_set_is_not_set() {
    let text = r#"
    fn main(%0/i: uint) -> float {
      %1 = loop^0 (%2: uint = uint(0)) : float {
        %3 = elem undef<float[3]>, %2 : float
        %4 = lt %2, %0 : bool
        if^1 %4 { break^1 } else { break^0 %3 }
        continue^0
      } step () {
        %5 = add %2, uint(1) : uint
        next^0 %5
      }
      return %1
    }
    "#;
    let expected = r#"
    fn main(%0/i: uint) -> float {
      %1 = loop^0 (%2: uint = uint(0)) : float {
        %3 = lt %2, %0 : bool
        if^2 %3 {
          break^2
        } else {
          break^0 undef<float>
        }
        continue^0
      } step () {
        %4 = add %2, uint(1) : uint
        next^0 %4
      }
      return %1
    }
    "#;
    for lang in [Lang::Spirv, Lang::Wgsl] {
        check(lang, text, expected);
    }
}
