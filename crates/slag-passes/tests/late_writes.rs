//! Writes to a place that only the running shader knows.

mod common;

use common::*;
use slag_ir::*;
use slag_passes::late_writes;

fn settled(text: &str) -> String {
    let (mut m, names) = read(text);
    late_writes::settle(&mut m);
    let problems = verify(&m, &names);
    let text = print(&m, &names).to_string();
    assert!(problems.is_empty(), "{problems:#?}\n{text}");
    text
}

fn check(text: &str, expected: &str) {
    expect(&settled(text), expected);
}

fn unchanged(text: &str) {
    check(text, text);
}

/// The values of all places stay what they were, and nothing is left that the compiler refuses.
#[test]
fn random_programs_compute_the_same() {
    let (mut all, mut changed) = (0, 0);
    check_sizes(random::Options::default(), |m, names| {
        let mut new = m.clone();
        late_writes::settle(&mut new);
        let text = print(&new, names);
        all += 1;
        changed += usize::from(text != print(m, names));
        let mut again = new.clone();
        late_writes::settle(&mut again);
        assert_eq!(text, print(&again, names));
        Some(new)
    });
    assert!(
        changed > all / 8,
        "only {changed} of {all} have such writes"
    );
}

/// Every component gets a value, the new one or its own.
#[test]
fn all_components_of_a_vector_are_written() {
    check(
        "
static @color: float3 in private
fn f(%0/i: uint, %1/x: float) -> void {
  %2 = elem_ptr @color, %0 : ptr<private, float>
  store %2, %1
  return
}
",
        "
static @color: float3 in private
fn f(%0/i: uint, %1/x: float) -> void {
  %2 = elem_ptr @color, %0 : ptr<private, float>
  %3 = load @color : float3
  %4 = splat %0 : uint3
  %5 = eq %4, const<uint3>{uint(0), uint(1), uint(2)} : bool3
  %6 = splat %1 : float3
  %7 = select %5, %6, %3 : float3
  store @color, %7
  return
}
",
    );
}

/// The rows of a matrix are chosen one by one, whatever part of the row is written.
#[test]
fn all_rows_of_a_matrix_are_written() {
    check(
        "
static @turn: float2x2 in private
fn f(%0/i: int, %1/k: int, %2/x: float, %3/v: float2) -> void {
  %4 = elem_ptr @turn, %0 : ptr<private, float2>
  store %4, %3
  %5 = elem_ptr %4, int(1) : ptr<private, float>
  store %5, %2
  %6 = elem_ptr %4, %1 : ptr<private, float>
  store %6, %2
  return
}
",
        "
static @turn: float2x2 in private
fn f(%0/i: int, %1/k: int, %2/x: float, %3/v: float2) -> void {
  %4 = elem_ptr @turn, %0 : ptr<private, float2>
  %5 = elem_ptr @turn, int(0) : ptr<private, float2>
  %6 = load %5 : float2
  %7 = eq %0, int(0) : bool
  %8 = select %7, %3, %6 : float2
  store %5, %8
  %9 = elem_ptr @turn, int(1) : ptr<private, float2>
  %10 = load %9 : float2
  %11 = eq %0, int(1) : bool
  %12 = select %11, %3, %10 : float2
  store %9, %12
  %13 = elem_ptr %4, int(1) : ptr<private, float>
  %14 = elem_ptr @turn, int(0) : ptr<private, float2>
  %15 = load %14 : float2
  %16 = with_elem %15, int(1), %2 : float2
  %17 = eq %0, int(0) : bool
  %18 = select %17, %16, %15 : float2
  store %14, %18
  %19 = elem_ptr @turn, int(1) : ptr<private, float2>
  %20 = load %19 : float2
  %21 = with_elem %20, int(1), %2 : float2
  %22 = eq %0, int(1) : bool
  %23 = select %22, %21, %20 : float2
  store %19, %23
  %24 = elem_ptr %4, %1 : ptr<private, float>
  %25 = elem_ptr @turn, int(0) : ptr<private, float2>
  %26 = load %25 : float2
  %27 = splat %1 : int2
  %28 = eq %27, const<int2>{int(0), int(1)} : bool2
  %29 = splat %2 : float2
  %30 = select %28, %29, %26 : float2
  %31 = eq %0, int(0) : bool
  %32 = select %31, %30, %26 : float2
  store %25, %32
  %33 = elem_ptr @turn, int(1) : ptr<private, float2>
  %34 = load %33 : float2
  %35 = splat %1 : int2
  %36 = eq %35, const<int2>{int(0), int(1)} : bool2
  %37 = splat %2 : float2
  %38 = select %36, %37, %34 : float2
  %39 = eq %0, int(1) : bool
  %40 = select %39, %38, %34 : float2
  store %33, %40
  return
}
",
    );
}

/// A row that is known is a vector like any other.
#[test]
fn a_component_of_a_known_row() {
    check(
        "
static @turn: float2x2 in private
fn f(%0/i: int, %1/x: float) -> void {
  %2 = elem_ptr @turn, int(1) : ptr<private, float2>
  %3 = elem_ptr %2, %0 : ptr<private, float>
  store %3, %1
  return
}
",
        "
static @turn: float2x2 in private
fn f(%0/i: int, %1/x: float) -> void {
  %2 = elem_ptr @turn, int(1) : ptr<private, float2>
  %3 = elem_ptr %2, %0 : ptr<private, float>
  %4 = elem_ptr @turn, int(1) : ptr<private, float2>
  %5 = load %4 : float2
  %6 = splat %0 : int2
  %7 = eq %6, const<int2>{int(0), int(1)} : bool2
  %8 = splat %1 : float2
  %9 = select %7, %8, %5 : float2
  store %4, %9
  return
}
",
    );
}

/// An array that is a whole variable can be written to, so one in a struct becomes such a variable for a moment.
#[test]
fn an_array_in_a_struct_goes_out_and_back() {
    check(
        "
struct Part { v: float2[3], n: int }
struct Set { parts: $Part[2] }
fn f(%0/set: ptr<local, $Set>, %1/i: int, %2/k: int, %3/x: float) -> void {
  %4 = field_ptr.0 %0 : ptr<local, $Part[2]>
  %5 = elem_ptr %4, int(1) : ptr<local, $Part>
  %6 = field_ptr.0 %5 : ptr<local, float2[3]>
  %7 = elem_ptr %6, %1 : ptr<local, float2>
  %8 = elem_ptr %7, %2 : ptr<local, float>
  store %8, %3
  return
}
",
        "
struct Part { v: float2[3], n: int }
struct Set { parts: $Part[2] }
fn f(%0/set: ptr<local, $Set>, %1/i: int, %2/k: int, %3/x: float) -> void {
  %4 = field_ptr.0 %0 : ptr<local, $Part[2]>
  %5 = elem_ptr %4, int(1) : ptr<local, $Part>
  %6 = field_ptr.0 %5 : ptr<local, float2[3]>
  %7 = elem_ptr %6, %1 : ptr<local, float2>
  %8 = elem_ptr %7, %2 : ptr<local, float>
  %9 = field_ptr.0 %0 : ptr<local, $Part[2]>
  %10 = elem_ptr %9, int(1) : ptr<local, $Part>
  %11 = field_ptr.0 %10 : ptr<local, float2[3]>
  %12 = var : ptr<local, float2[3]>
  %13 = load %11 : float2[3]
  store %12, %13
  %14 = elem_ptr %12, %1 : ptr<local, float2>
  %15 = load %14 : float2
  %16 = splat %2 : int2
  %17 = eq %16, const<int2>{int(0), int(1)} : bool2
  %18 = splat %3 : float2
  %19 = select %17, %18, %15 : float2
  store %14, %19
  %20 = load %12 : float2[3]
  store %11, %20
  return
}
",
    );
}

/// A value with another number at a place is made in the same way.
#[test]
fn values_with_another_component() {
    check(
        "
fn f(%0/v: float2, %1/m: float2x2, %2/list: float[2], %3/i: int, %4/x: float) -> float {
  %5 = with_elem %0, %3, %4 : float2
  %6 = with_elem %1, %3, %5 : float2x2
  %7 = with_elem %2, %3, %4 : float[2]
  %8 = elem %6, int(0) : float2
  %9 = elem %8, int(0) : float
  %10 = elem %7, int(1) : float
  %11 = add %9, %10 : float
  return %11
}
",
        "
fn f(%0/v: float2, %1/m: float2x2, %2/list: float[2], %3/i: int, %4/x: float) -> float {
  %5 = splat %3 : int2
  %6 = eq %5, const<int2>{int(0), int(1)} : bool2
  %7 = splat %4 : float2
  %8 = select %6, %7, %0 : float2
  %9 = elem %1, int(0) : float2
  %10 = eq %3, int(0) : bool
  %11 = select %10, %8, %9 : float2
  %12 = elem %1, int(1) : float2
  %13 = eq %3, int(1) : bool
  %14 = select %13, %8, %12 : float2
  %15 = make %11, %14 : float2x2
  %16 = with_elem %2, %3, %4 : float[2]
  %17 = elem %15, int(0) : float2
  %18 = elem %17, int(0) : float
  %19 = elem %16, int(1) : float
  %20 = add %18, %19 : float
  return %20
}
",
    );
}

/// The compiler writes out the rounds of a loop by itself if it can count them, and there the numbers are constants.
#[test]
fn loops_whose_rounds_are_known() {
    let source = |end: &str, flags: &str| {
        format!(
            "
static @color: float3 in private
fn f(%0/n: int) -> void {{
  loop^0{flags} (%1/i: int = int(0)) {{
    %2 = lt %1, {end} : bool
    if^2 %2 {{
      break^2
    }} else {{
      break^0
    }}
    %3 = elem_ptr @color, %1 : ptr<private, float>
    store %3, float(1.0)
    continue^0
  }} step () {{
    %4 = add %1, int(1) : int
    next^0 %4
  }}
  return
}}
"
        )
    };
    unchanged(&source("int(3)", ""));
    // Nobody can count these.
    assert!(settled(&source("%0", "")).contains("store @color"));
    // The source says that the loop has to stay one, `[loop]`.
    assert!(settled(&source("int(3)", "!2")).contains("store @color"));
}

/// The compiler takes these as they are.
#[test]
fn writes_that_stay() {
    // An array that is a whole variable, also with a struct in it, and constants.
    unchanged(
        "
struct Part { v: float2, n: int }
static @parts: $Part[4] in private
fn f(%0/i: int, %1/x: float) -> void {
  %2 = elem_ptr @parts, %0 : ptr<private, $Part>
  %3 = field_ptr.0 %2 : ptr<private, float2>
  %4 = elem_ptr %3, int(1) : ptr<private, float>
  store %4, %1
  return
}
",
    );
    // Another thread may write to the other components at the same time.
    unchanged(
        "
shared @found: float4[2] in shared
fn f(%0/all: ptr<device, float4>, %1/i: int, %2/x: float) -> void {
  %3 = elem_ptr @found, int(0) : ptr<shared, float4>
  %4 = elem_ptr %3, %1 : ptr<shared, float>
  store %4, %2
  %5 = elem_ptr %0, %1 : ptr<device, float>
  store %5, %2
  return
}
",
    );
}
