//! Calls, and functions in the place of calls.

mod common;

use common::*;
use slag_base::{Diags, Names};
use slag_ir::*;
use slag_passes::*;

fn inlined(
    m: &Module<Mono>,
    names: &Names,
    wanted: impl Fn(&Module<Mono>, FuncId) -> bool,
) -> Module<Mono> {
    let mut m = m.clone();
    let mut diags = Diags::new();
    let order = calls::callees_first(&m, names, &mut diags).unwrap();
    calls::copy_arguments(&mut m);
    calls::inline(&mut m, &order, &mut Room::unlimited(), &mut diags, wanted).unwrap();
    let (mut t, funcs) = split(&mut m);
    for (_, f) in funcs.iter_mut() {
        clean(&mut f.body, &mut t);
    }
    m
}

#[test]
fn random_programs_compute_the_same_when_all_calls_are_expanded() {
    check_sizes(random::Options::default(), |m, names| {
        let m = inlined(m, names, |_, _| true);
        assert!(!print(&m, names).contains("call "));
        Some(m)
    });
}

#[test]
fn random_programs_compute_the_same_when_some_calls_are_expanded() {
    check_sizes(random::Options::default(), |m, names| {
        Some(inlined(m, names, |_, f| f.0 == 0))
    });
}

#[test]
fn recursion_is_reported_at_the_call_that_closes_the_circle() {
    let (m, names) = read(
        r#"
fn f(%0: int) -> int { %1 = call g(%0) : int; return %1 }
fn g(%0: int) -> int { %1 = call f(%0) : int; return %1 }
entry compute "main" f threads 1 1 1
"#,
    );
    let mut diags = Diags::new();
    assert!(calls::callees_first(&m, &names, &mut diags).is_none());
    let d = diags.iter().next().unwrap();
    assert_eq!(
        format!("{}: {}", d.code, d.message),
        "E55201: 'f' calls itself, which shaders cannot do"
    );
}

#[test]
fn a_reference_into_a_buffer_is_expanded_at_the_call() {
    let (m, names) = read(
        r#"
param @buf: structured<uint[4], rw> in handle bind(descriptor 0 0)
fn bump(%0/p: ref ptr<storage, uint[4]>, %1/i: uint) -> uint {
  %2 = elem_ptr %0, %1 : ptr<storage, uint>
  %3 = atomic.add.device %2, uint(1) : uint
  return %3
}
fn main(%0/i: uint) -> void {
  %1 = load @buf : structured<uint[4], rw>
  %2 = buf_ptr %1, %0 : ptr<storage, uint[4]>
  %3 = call bump(%2, %0) : uint
  return
}
"#,
    );
    expect(
        &print(&inlined(&m, &names, |_, _| false), &names),
        r#"
        param @buf: structured<uint[4], rw, target> in handle bind(descriptor 0 0)
        fn bump(%0/p: ref ptr<storage, uint[4]>, %1/i: uint) -> uint {
          %2 = elem_ptr %0, %1 : ptr<storage, uint>
          %3 = atomic.add.device %2, uint(1) : uint
          return %3
        }
        fn main(%0/i: uint) -> void {
          %1 = load @buf : structured<uint[4], rw, target>
          %2/p = buf_ptr %1, %0 : ptr<storage, uint[4]>
          %3 = elem_ptr %2, %0 : ptr<storage, uint>
          %4 = atomic.add.device %3, uint(1) : uint
          return
        }
        "#,
    );
}

/// The inner function gets the same address, so it has to vanish too.
#[test]
fn a_reference_that_is_passed_on_is_expanded_in_every_function() {
    let (m, names) = read(
        r#"
param @buf: structured<uint, rw> in handle bind(descriptor 0 0)
fn main(%0/i: uint) -> void {
  %1 = load @buf : structured<uint, rw>
  %2 = buf_ptr %1, %0 : ptr<storage, uint>
  call outer(%2)
  %3 = var : ptr<local, uint[2]>
  %4 = elem_ptr %3, %0 : ptr<local, uint>
  call keep(%4)
  return
}
fn outer(%0/p: ref ptr<storage, uint>) -> void {
  call inner(%0, uint(1))
  %1 = var : ptr<local, uint>
  call set(%1)
  return
}
fn inner(%0/p: ref ptr<storage, uint>, %1/n: uint) -> void {
  store %0, %1
  return
}
fn keep(%0/p: ref ptr<local, uint>) -> void {
  call set(%0)
  return
}
fn set(%0/p: ref ptr<local, uint>) -> void {
  store %0, uint(5)
  return
}
"#,
    );
    expect(
        &print(&inlined(&m, &names, |_, _| false), &names),
        r#"
        param @buf: structured<uint, rw, target> in handle bind(descriptor 0 0)
        fn main(%0/i: uint) -> void {
          %1 = load @buf : structured<uint, rw, target>
          %2/p = buf_ptr %1, %0 : ptr<storage, uint>
          store %2, uint(1)
          %3 = var : ptr<local, uint>
          call set(%3)
          return
        }
        fn outer(%0/p: ref ptr<storage, uint>) -> void {
          store %0, uint(1)
          %1 = var : ptr<local, uint>
          call set(%1)
          return
        }
        fn inner(%0/p: ref ptr<storage, uint>, %1/n: uint) -> void {
          store %0, %1
          return
        }
        fn keep(%0/p: ref ptr<local, uint>) -> void {
          store %0, uint(5)
          return
        }
        fn set(%0/p: ref ptr<local, uint>) -> void {
          store %0, uint(5)
          return
        }
        "#,
    );
}

/// `keep` could give the address of its parameter away, and the program writes there after the call. `set` cannot, so it gets a copy as the source language says.
#[test]
fn a_function_with_pointers_gets_the_variable_itself() {
    let (mut m, names) = read(
        r#"
fn main() -> void {
  %0/own = var : ptr<local, int[2]>
  %1 = elem_ptr %0, int(1) : ptr<local, int>
  %2 = call keep(%1) : ptr<device, int>
  store %2, int(9)
  call set(%1)
  return
}
fn keep(%0/v: inout ptr<local, int>) -> ptr<device, int> {
  %1 = ptr_cast %0 : ptr<device, int>
  return %1
}
fn set(%0/v: out ptr<local, int>) -> void {
  store %0, int(7)
  return
}
"#,
    );
    calls::copy_arguments(&mut m);
    let text = print(&m, &names);
    expect(
        &text[..text.find("fn keep").unwrap()],
        r#"
        fn main() -> void {
          %0/own = var : ptr<local, int[2]>
          %1 = elem_ptr %0, int(1) : ptr<local, int>
          %2 = call keep(%1) : ptr<device, int>
          store %2, int(9)
          %3 = var : ptr<local, int>
          call set(%3)
          %4 = load %3 : int
          store %1, %4
          return
        }
        "#,
    );
}

/// The copy keeps what the function does to it, so an `out` parameter gives no first number to it, and two references to one variable stay two to one.
#[test]
fn a_loop_counter_goes_to_a_function_as_a_copy() {
    let source = r#"
fn main() -> void {
  %0/i = var : ptr<local, int>
  %1/k = var : ptr<local, int>
  %2/kept = var : ptr<local, int>
  %3/all = var : ptr<local, int[2]>
  store %0, int(1)
  call set(%0, %1)
  call both(%0, %0)
  call set(%2, %2)
  call fill(%3)
  loop^4 () {
    %4 = load %0 : int
    %5 = lt %4, int(5) : bool
    if^6 %5 {
      break^6
    } else {
      break^4
    }
    continue^4
  } step () {
    %6 = load %0 : int
    %7 = load %1 : int
    %8 = add %6, %7 : int
    store %0, %8
    %9 = elem_ptr %3, int(1) : ptr<local, int>
    store %9, %8
    next^4
  }
  %10 = load %2 : int
  return
}
fn set(%0/a: inout ptr<local, int>, %1/b: out ptr<local, int>) -> void {
  store %1, int(2)
  return
}
fn both(%0/a: ref ptr<local, int>, %1/b: ref ptr<local, int>) -> void {
  store %1, int(3)
  return
}
fn fill(%0/all: inout ptr<local, int[2]>) -> void {
  return
}
"#;
    let (mut m, names) = read(source);
    calls::copy_counters(&mut m, &Platform::new(Lang::Spirv));
    assert!(verify(&m, &names).is_empty());
    let text = print(&m, &names);
    let end = text.find("fn set").unwrap();
    expect(
        &text[..end],
        r#"
        fn main() -> void {
          %0/i = var : ptr<local, int>
          %1/k = var : ptr<local, int>
          %2/kept = var : ptr<local, int>
          %3/all = var : ptr<local, int[2]>
          store %0, int(1)
          %4 = var : ptr<local, int>
          %5 = load %0 : int
          store %4, %5
          %6 = var : ptr<local, int>
          call set(%4, %6)
          %7 = load %4 : int
          store %0, %7
          %8 = load %6 : int
          store %1, %8
          %9 = var : ptr<local, int>
          %10 = load %0 : int
          store %9, %10
          call both(%9, %9)
          %11 = load %9 : int
          store %0, %11
          call set(%2, %2)
          call fill(%3)
          loop^22 () {
            %12 = load %0 : int
            %13 = lt %12, int(5) : bool
            if^25 %13 {
              break^25
            } else {
              break^22
            }
            continue^22
          } step () {
            %14 = load %0 : int
            %15 = load %1 : int
            %16 = add %14, %15 : int
            store %0, %16
            %17 = elem_ptr %3, int(1) : ptr<local, int>
            store %17, %16
            next^22
          }
          %18 = load %2 : int
          return
        }
        "#,
    );
    let (mut m, names) = read(source);
    let before = print(&m, &names);
    calls::copy_counters(&mut m, &Platform::new(Lang::Glsl));
    assert_eq!(print(&m, &names), before);
}

/// WGSL refuses a call that gives one variable twice when the function writes to it, also through a function in between.
/// Nothing is wrong with reading twice, or with two variables.
#[test]
fn functions_that_get_a_variable_twice_and_change_it_are_found() {
    let (m, names) = read(
        r#"
fn main() -> void {
  %0/a = var : ptr<local, int[2]>
  %1/b = var : ptr<local, int[2]>
  %2/c = var : ptr<local, int>
  %3 = call sums(%0, %0) : int
  call moves(%0, %1)
  call passes(%0, %1, %0)
  call sets(%2, %2)
  return
}
fn sums(%0/x: ref ptr<local, int[2]>, %1/y: ref ptr<local, int[2]>) -> int {
  %2 = elem_ptr %0, int(0) : ptr<local, int>
  %3 = load %2 : int
  return %3
}
fn moves(%0/x: ref ptr<local, int[2]>, %1/y: ref ptr<local, int[2]>) -> void {
  %2 = elem_ptr %0, int(0) : ptr<local, int>
  store %2, int(1)
  return
}
fn passes(%0/x: ref ptr<local, int[2]>, %1/y: ref ptr<local, int[2]>, %2/z: ref ptr<local, int[2]>) -> void {
  call keeps(%0, %1)
  call changes(%2, %0)
  return
}
fn keeps(%0/x: ref ptr<local, int[2]>, %1/y: ref ptr<local, int[2]>) -> void {
  store %1, zero<int[2]>
  return
}
fn changes(%0/x: ref ptr<local, int[2]>, %1/y: ref ptr<local, int[2]>) -> void {
  call clears(%1)
  return
}
fn clears(%0/x: ref ptr<local, int[2]>) -> void {
  store %0, zero<int[2]>
  return
}
fn sets(%0/x: ref ptr<local, int>, %1/y: ref ptr<local, int>) -> void {
  %2 = atomic.add %0, int(1) : int
  return
}
"#,
    );
    let order = calls::callees_first(&m, &names, &mut Diags::new()).unwrap();
    let found = calls::sharing(&m, &order);
    let mut found: Vec<&str> = found.iter().map(|&f| names.get(m.funcs[f].name)).collect();
    found.sort();
    assert_eq!(found, ["changes", "passes", "sets"]);
}
