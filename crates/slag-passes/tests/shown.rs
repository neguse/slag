//! What a debugger learns about the variables of the source.

mod common;

use common::*;
use slag_ir::*;
use slag_passes::*;

/// What a function looks like after its variables have become values, for an output that describes them.
fn told(text: &str) -> String {
    let (mut m, names) = read(text);
    shown::settle(&mut m, Some(&Platform::new(Lang::Spirv)));
    let (mut t, funcs) = split(&mut m);
    for (_, f) in funcs.iter_mut() {
        clean(&mut f.body, &mut t);
    }
    let problems = verify(&m, &names);
    let text = print(&m, &names).to_string();
    assert!(problems.is_empty(), "{problems:#?}\n{text}");
    text
}

#[test]
fn a_struct_is_told_part_by_part() {
    expect(
        &told(
            r#"
struct Pair { a: float, b: int[2] }
fn main(%0/x: float) -> void {
  %1 = var "p"!1 : ptr<local, $Pair>
  %2 = field_ptr.0 %1 : ptr<local, float>
  store %2, %0
  %3 = field_ptr.1 %1 : ptr<local, int[2]>
  %4 = elem_ptr %3, int(1) : ptr<local, int>
  store %4, int(4)
  %5 = load %1 : $Pair
  store %1, %5
  return
}
"#,
        ),
        r#"
struct Pair { a: float, b: int[2] }
fn main(%0/x: float) -> void {
  %1 = shown "p" : $Pair
  tell %1, %0, uint(0)
  tell %1, int(4), uint(1), uint(1)
  %2 = make undef<int>, int(4) : int[2]
  %3 = make %0, %2 : $Pair
  tell %1, %3
  return
}
"#,
    );
}

/// Whoever reads the code from the top to the bottom comes to a place from another one than the program does.
#[test]
fn values_are_told_anew_where_ways_part_and_meet() {
    expect(
        &told(
            r#"
fn main(%0/n: int, %1/c: bool) -> int {
  %2 = var "s"!1 : ptr<local, int>
  store %2, int(0)
  %3 = var "i"!1 : ptr<local, int>
  store %3, int(0)
  loop^1 () {
    %4 = load %3 : int
    %5 = lt %4, %0 : bool
    if^2 %5 {
      break^2
    } else {
      break^1
    }
    %6 = load %2 : int
    %7 = add %6, %4 : int
    store %2, %7
    continue^1
  } step () {
    %8 = load %3 : int
    %9 = add %8, int(1) : int
    store %3, %9
    next^1
  }
  if^3 %1 {
    store %2, int(1)
    break^3
  } else {
    store %3, int(2)
    break^3
  }
  %10 = load %2 : int
  return %10
}
"#,
        ),
        r#"
fn main(%0/n: int, %1/c: bool) -> int {
  %2 = shown "s" : int
  tell %2, int(0)
  %3 = shown "i" : int
  tell %3, int(0)
  %4/s, %5/i = loop^4 (%6/s: int = int(0), %7/i: int = int(0)) : int, int {
    tell %2, %6
    tell %3, %7
    %8 = lt %7, %0 : bool
    if^8 %8 {
      break^8
    } else {
      break^4 %6, %7
    }
    %9/s = add %6, %7 : int
    tell %2, %9
    continue^4 %9
  } step (%10/s: int) {
    tell %2, %10
    tell %3, %7
    %11/i = add %7, int(1) : int
    tell %3, %11
    next^4 %10, %11
  }
  tell %2, %4
  tell %3, %5
  %12/s, %13/i = if^21 %1 : int, int {
    tell %2, int(1)
    break^21 int(1), %5
  } else {
    tell %2, %4
    tell %3, %5
    tell %3, int(2)
    break^21 %4, int(2)
  }
  tell %2, %12
  tell %3, %13
  return %12
}
"#,
    );
}

/// One that is memory as a whole keeps its mark. If only a part is, the variable learns where this part lies.
#[test]
fn what_stays_in_memory_is_told_once() {
    expect(
        &told(
            r#"
struct Set { count: int, all: float[4] }
fn pick(%0/k: int) -> float {
  %1 = var "s"!1 : ptr<local, $Set>
  %2 = field_ptr.0 %1 : ptr<local, int>
  store %2, %0
  %3 = field_ptr.1 %1 : ptr<local, float[4]>
  %4 = elem_ptr %3, %0 : ptr<local, float>
  store %4, float(1)
  %5 = var "a"!1 : ptr<local, float[4]>
  %6 = elem_ptr %5, %0 : ptr<local, float>
  store %6, float(2)
  %7 = elem_ptr %3, int(1) : ptr<local, float>
  %8 = load %7 : float
  return %8
}
"#,
        ),
        r#"
struct Set { count: int, all: float[4] }
fn pick(%0/k: int) -> float {
  %1 = shown "s" : $Set
  %2 = var "s" : ptr<local, float[4]>
  tell %1, %2, uint(1)
  tell %1, %0, uint(0)
  %3 = elem_ptr %2, %0 : ptr<local, float>
  store %3, float(1.0)
  %4 = var "a"!1 : ptr<local, float[4]>
  %5 = elem_ptr %4, %0 : ptr<local, float>
  store %5, float(2.0)
  %6 = elem_ptr %2, int(1) : ptr<local, float>
  %7 = load %6 : float
  return %7
}
"#,
    );
}

/// A texture has no bits that a debugger could read, and what lowering has made for itself has no name in the source.
#[test]
fn other_variables_go_away_as_before() {
    expect(
        &told(
            r#"
param @map: tex<2d, float4> in handle
fn main(%0/x: float) -> float4 {
  %1 = var "t"!1 : ptr<local, tex<2d, float4>>
  %2 = load @map : tex<2d, float4>
  store %1, %2
  %3 = var "unused"!1 : ptr<local, float>
  store %3, %0
  %4 = var "plain" : ptr<local, float>
  store %4, %0
  %5 = load %1 : tex<2d, float4>
  %6 = tex_load %5, const<int2>{int(0), int(0)}, int(0) : float4
  return %6
}
"#,
        ),
        r#"
param @map: tex<2d, float4> in handle
fn main(%0/x: float) -> float4 {
  %1/t = load @map : tex<2d, float4>
  %2 = shown "unused" : float
  tell %2, %0
  %3 = tex_load %1, const<int2>{int(0), int(0)}, int(0) : float4
  return %3
}
"#,
    );
}

/// The parameter of a function that stands in the place of its call is a second name for a part of the caller's variable.
#[test]
fn a_borrowed_place_has_the_names_of_both_functions() {
    let (mut m, names) = read(
        r#"
struct Pair { a: float, b: float }
fn main() -> float {
  %0 = var "p"!1 : ptr<local, $Pair>
  %1 = field_ptr.0 %0 : ptr<local, float>
  store %1, float(1)
  %2 = field_ptr.1 %0 : ptr<local, float>
  store %2, float(2)
  call grow(%2)
  %3 = load %0 : $Pair
  %4 = field.1 %3 : float
  return %4
}
fn grow(%0/v: inout ptr<local, float>) -> void {
  %1 = load %0 : float
  %2 = mul %1, float(2) : float
  store %0, %2
  return
}
"#,
    );
    // Only functions of the user have a place, and only their names help somebody who reads the source.
    let all: Vec<FuncId> = m.funcs.ids().collect();
    for f in all {
        m.funcs[f].span = slag_base::Span::at(slag_base::Loc(1), 1);
    }
    let mut diags = slag_base::Diags::new();
    shown::settle(&mut m, Some(&Platform::new(Lang::Dxil)));
    let order = calls::callees_first(&m, &names, &mut diags).unwrap();
    calls::inline(
        &mut m,
        &order,
        &mut Room::unlimited(),
        &mut diags,
        |_, _| true,
    )
    .unwrap();
    let main = *order.last().unwrap();
    let (mut t, funcs) = split(&mut m);
    clean(&mut funcs[main].body, &mut t);
    let m: Module<Mono> = compact::compact(&m, &[main]);
    assert_eq!(verify(&m, &names), slag_base::List::new());
    expect(
        print(&m, &names).as_str(),
        r#"
struct Pair { a: float, b: float }
fn main() -> float {
  %0 = shown "p" : $Pair
  tell %0, float(1.0), uint(0)
  tell %0, float(2.0), uint(1)
  %1 = shown "v" : float
  tell %1, float(2.0)
  tell %1, float(4.0)
  tell %0, float(4.0), uint(1)
  return float(4.0)
}
"#,
    );
}

/// Fields without data leave a struct. What a debugger learned about the ones behind them has to follow.
#[test]
fn parts_keep_their_place_when_others_leave_the_struct() {
    let (mut m, names) = read(
        r#"
struct Mark { }
struct Pair { mark: $Mark, a: float, b: int[2] }
fn main(%0/x: float) -> void {
  %1 = shown "p" : $Pair
  tell %1, %0, uint(1)
  tell %1, int(4), uint(2), uint(1)
  %2 = shown "nothing" : $Mark
  tell %2, undef<$Mark>
  return
}
"#,
    );
    values::legalize_types(&mut m, &Platform::new(Lang::Spirv));
    assert_eq!(verify(&m, &names), slag_base::List::new());
    expect(
        print(&m, &names).as_str(),
        r#"
struct Mark { }
struct Pair#1 { mark: $Mark, a: float, b: int[2] }
struct Pair#2 { a: float, b: int[2] }
fn main(%0/x: float) -> void {
  %1 = shown "p" : $Pair#2
  tell %1, %0, uint(0)
  tell %1, int(4), uint(1), uint(1)
  return
}
"#,
    );
}
