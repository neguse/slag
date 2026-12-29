//! Variables that have no value for every part when something asks for one.

mod common;

use common::*;
use slag_ir::*;
use slag_passes::unwritten;

fn check(text: &str, expected: &str) {
    let (mut m, names) = read(text);
    unwritten::settle(&mut m);
    let problems = verify(&m, &names);
    let text = print(&m, &names).to_string();
    assert!(problems.is_empty(), "{problems:#?}\n{text}");
    expect(&text, expected);
}

fn unchanged(text: &str) {
    check(text, text);
}

/// A second run finds nothing, and all values stay what they were.
#[test]
fn random_programs_compute_the_same() {
    let mut changed = 0;
    check_sizes(random::Options::default(), |m, names| {
        let mut new = m.clone();
        unwritten::settle(&mut new);
        let text = print(&new, names);
        changed += usize::from(text != print(m, names));
        let mut again = new.clone();
        unwritten::settle(&mut again);
        assert_eq!(text, print(&again, names));
        Some(new)
    });
    assert!(changed > 0, "no program has such a variable");
}

/// The caller sees a value on every way, also where the source writes none.
#[test]
fn a_parameter_that_some_way_leaves_alone_begins_as_zero() {
    check(
        "
struct Kept { n: int, all: float[2] }
fn f(%0/x: float, %1/kept: out ptr<local, $Kept>) -> void {
  %2 = field_ptr.0 %1 : ptr<local, int>
  store %2, int(1)
  %3 = lt %0, float(0.0) : bool
  if^0 %3 { return } else { break^0 }
  %4 = field_ptr.1 %1 : ptr<local, float[2]>
  store %4, zero<float[2]>
  return
}
",
        "
struct Kept { n: int, all: float[2] }
fn f(%0/x: float, %1/kept: out ptr<local, $Kept>) -> void {
  store %1, zero<$Kept>
  %2 = field_ptr.0 %1 : ptr<local, int>
  store %2, int(1)
  %3 = lt %0, float(0.0) : bool
  if^4 %3 {
    return
  } else {
    break^4
  }
  %4 = field_ptr.1 %1 : ptr<local, float[2]>
  store %4, zero<float[2]>
  return
}
",
    );
}

/// No zero stands where the function writes to the whole, to all fields or gives the variable to a function that writes to it.
#[test]
fn a_parameter_that_every_way_writes_to_stays() {
    unchanged(
        "
struct Kept { n: int, all: float[2] }
fn whole(%0/kept: out ptr<local, $Kept>) -> void {
  store %0, zero<$Kept>
  return
}
fn fields(%0/x: float, %1/kept: out ptr<local, $Kept>) -> void {
  %2 = lt %0, float(0.0) : bool
  if^1 %2 {
    break^1
  } else {
    break^1
  }
  %3 = field_ptr.0 %1 : ptr<local, int>
  %4 = field_ptr.1 %1 : ptr<local, float[2]>
  store %3, int(1)
  store %4, zero<float[2]>
  return
}
fn passed(%0/kept: out ptr<local, $Kept>) -> void {
  call whole(%0)
  return
}
",
    );
}

/// The compiler wants a value for every part of what a call gives an `inout` parameter.
#[test]
fn a_variable_that_a_call_reads_begins_as_zero() {
    check(
        "
struct Stack { all: uint[4], top: int }
fn pop(%0/s: inout ptr<local, $Stack>) -> void {
  %1 = field_ptr.1 %0 : ptr<local, int>
  store %1, int(0)
  return
}
fn partly(%0/x: uint) -> void {
  %1/s = var : ptr<local, $Stack>
  %2 = field_ptr.0 %1 : ptr<local, uint[4]>
  %3 = elem_ptr %2, uint(1) : ptr<local, uint>
  store %3, %0
  %4 = field_ptr.1 %1 : ptr<local, int>
  store %4, int(1)
  call pop(%1)
  return
}
fn wholly(%0/x: uint) -> void {
  %1/s = var : ptr<local, $Stack>
  store %1, zero<$Stack>
  call pop(%1)
  %2/unread = var : ptr<local, $Stack>
  %3 = field_ptr.1 %2 : ptr<local, int>
  store %3, int(1)
  return
}
",
        "
struct Stack { all: uint[4], top: int }
fn pop(%0/s: inout ptr<local, $Stack>) -> void {
  %1 = field_ptr.1 %0 : ptr<local, int>
  store %1, int(0)
  return
}
fn partly(%0/x: uint) -> void {
  %1/s = var : ptr<local, $Stack>
  store %1, zero<$Stack>
  %2 = field_ptr.0 %1 : ptr<local, uint[4]>
  %3 = elem_ptr %2, uint(1) : ptr<local, uint>
  store %3, %0
  %4 = field_ptr.1 %1 : ptr<local, int>
  store %4, int(1)
  call pop(%1)
  return
}
fn wholly(%0/x: uint) -> void {
  %1/s = var : ptr<local, $Stack>
  store %1, zero<$Stack>
  call pop(%1)
  %2/unread = var : ptr<local, $Stack>
  %3 = field_ptr.1 %2 : ptr<local, int>
  store %3, int(1)
  return
}
",
    );
}
