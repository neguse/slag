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
    calls::inline(&mut m, &order, &mut diags, wanted).unwrap();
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
        "E55201: `f` calls itself, which shaders cannot do"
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
