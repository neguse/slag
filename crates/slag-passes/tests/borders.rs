//! Matrices in what a program in HLSL shows to others.

use crate::common::*;
use slag_base::Diags;
use slag_ir::*;
use slag_passes::{borders, calls, compact, lone, split, tidy};

/// Gives others their types, and leaves the simplest form of what the functions do.
fn settled(text: &str) -> String {
    let (mut m, names) = read(text);
    let mut diags = Diags::new();
    let receivers = borders::receivers(&m);
    let order = calls::callees_first(&m, &names, &mut diags).unwrap();
    calls::inline(
        &mut m,
        &order,
        &mut Room::unlimited(),
        &mut diags,
        |_, f| receivers.contains(&f),
    )
    .unwrap();
    borders::settle(&mut m, &mut Room::unlimited(), &mut diags).unwrap();
    lone::unwrap_arrays(&mut m);
    let (mut t, funcs) = split(&mut m);
    for (_, f) in funcs.iter_mut() {
        tidy::tidy(&mut f.body, &mut t, true);
    }
    let order = calls::callees_first(&m, &names, &mut diags).unwrap();
    let m: Module<Mono> = compact::compact(&m, &order);
    let problems = verify(&m, &names);
    let text = print(&m, &names).to_string();
    assert!(problems.is_empty(), "{problems:#?}\n{text}");
    text
}

/// The code does not grow with the length of an array.
#[test]
fn long_arrays_move_in_a_loop() {
    expect(
        &settled(
            r#"
shared @turns: float2x3[-1] in shared
fn main(%0/i: uint sys(SV_GroupIndex 0)) -> void {
  %1 = elem_ptr @turns, %0 : ptr<shared, float2x3>
  store %1, zero<float2x3>
  dispatch_mesh uint(1), uint(1), uint(1), @turns
  return
}
entry amplification "main" main threads 2 1 1 params(0) note(void)
"#,
        ),
        r#"
shared @turns#0: float2x3[4294967295] in shared
shared @turns#1: float2x3[4294967295 by 24] in shared
fn main(%0/i: uint sys(SV_GroupIndex 0)) -> void {
  %1 = elem_ptr @turns#0, %0 : ptr<shared, float2x3>
  store %1, zero<float2x3>
  barrier.sync.shared
  loop^3 (%2: uint = uint(0)) {
    %3 = lt %2, uint(4294967295) : bool
    if^5 %3 {
      break^5
    } else {
      break^3
    }
    %4 = elem_ptr @turns#0, %2 : ptr<shared, float2x3>
    %5 = elem_ptr @turns#1, %2 : ptr<shared, float2x3>
    %6 = load %4 : float2x3
    store %5, %6
    continue^3
  } step () {
    %7 = add %2, uint(1) : uint
    next^3 %7
  }
  dispatch_mesh uint(1), uint(1), uint(1), @turns#1
  return
}
entry amplification "main" main threads 2 1 1
"#,
    );
    // Short arrays inside of each other hold just as many.
    let nested = settled(
        r#"
shared @turns: float2x3[16][16][16][16][16][16] in shared
fn main() -> void {
  %0 = load @turns : float2x3[16][16][16][16][16][16]
  store @turns, %0
  dispatch_mesh uint(1), uint(1), uint(1), @turns
  return
}
entry amplification "main" main threads 2 1 1 params() note(void)
"#,
    );
    assert!(nested.lines().count() < 2000, "{nested}");
}

/// Each matrix of an array moves by itself, and the array has a distance only where others see it.
#[test]
fn a_stage_takes_and_gives_matrices_one_by_one() {
    expect(
        &settled(
            r#"
struct V { place: float4 sys(SV_Position 0), turns: float2x3[2] io(TURN 0 loc 0) }
static @kept: float2x3[2] in private
fn main(%0/turns: float2x3[2] io(TURN 0 loc 0), %1/i: uint sys(SV_VertexID 0)) -> $V {
  %2 = elem %0, %1 : float2x3
  %3 = elem %2, int(1) : float3
  %4 = make %3, float(1.0) : float4
  store @kept, %0
  %5 = elem_ptr @kept, %1 : ptr<private, float2x3>
  store %5, zero<float2x3>
  %6 = load @kept : float2x3[2]
  %7 = make %4, %6 : $V
  return %7
}
entry vertex "main" main params(0, 1)
"#,
        ),
        r#"
struct V { place: float4 sys(SV_Position 0), turns: float2x3[2 by 24] io(TURN 0 loc 0) }
static @kept: float2x3[2] in private
fn main(%0: float2x3[2 by 24] io(TURN 0 loc 0), %1/i: uint sys(SV_VertexID 0)) -> $V {
  %2 = elem %0, uint(0) : float2x3
  %3 = elem %0, uint(1) : float2x3
  %4/turns = make %2, %3 : float2x3[2]
  %5 = elem %0, %1 : float2x3
  %6 = elem %5, int(1) : float3
  %7 = make %6, float(1.0) : float4
  store @kept, %4
  %8 = elem_ptr @kept, %1 : ptr<private, float2x3>
  store %8, zero<float2x3>
  %9 = load @kept : float2x3[2]
  %10 = elem %9, uint(0) : float2x3
  %11 = elem %9, uint(1) : float2x3
  %12 = make %10, %11 : float2x3[2 by 24]
  %13 = make %7, %12 : $V
  return %13
}
entry vertex "main" main
"#,
    );
}

/// What is written to a payload is there at once, because a call in the middle can end the shader.
#[test]
fn a_payload_changes_where_the_program_changes_it() {
    expect(
        &settled(
            r#"
struct Said { turn: float2x3c, turns: float2x3[2], far: float }
struct Hit { at: float2 }
fn turn(%0/said: inout ptr<local, $Said>, %1/v: float3) -> void {
  %2 = field_ptr.0 %0 : ptr<local, float2x3c>
  %3 = elem_ptr %2, int(1) : ptr<local, float3>
  store %3, %1
  end_hit.ignore
  return
}
fn main(%0/said: inout ptr<local, $Said>, %1/at: $Hit) -> void {
  %2 = field_ptr.1 %0 : ptr<local, float2x3[2]>
  %3 = elem_ptr %2, int(1) : ptr<local, float2x3>
  %4 = elem_ptr %3, int(0) : ptr<local, float3>
  %5 = load %4 : float3
  call turn(%0, %5)
  %6 = field_ptr.2 %0 : ptr<local, float>
  store %6, float(1.0)
  return
}
entry anyhit "main" main params(0, 1)
"#,
        ),
        r#"
struct Said { turn: float2x3c, turns: float2x3[2 by 24], far: float }
struct Hit { at: float2 }
fn main(%0/said: inout ptr<local, $Said>, %1/at: $Hit) -> void {
  %2 = field_ptr.1 %0 : ptr<local, float2x3[2 by 24]>
  %3 = elem_ptr %2, int(1) : ptr<local, float2x3>
  %4 = var : ptr<local, float2x3>
  %5 = load %3 : float2x3
  store %4, %5
  %6 = elem_ptr %4, int(0) : ptr<local, float3>
  %7/v = load %6 : float3
  %8 = field_ptr.0 %0 : ptr<local, float2x3c>
  %9 = var : ptr<local, float2x3c>
  %10 = load %8 : float2x3c
  store %9, %10
  %11 = elem_ptr %9, int(1) : ptr<local, float3>
  store %11, %7
  %12 = load %9 : float2x3c
  store %8, %12
  end_hit.ignore
  %13 = field_ptr.2 %0 : ptr<local, float>
  store %13, float(1.0)
  return
}
entry anyhit "main" main
"#,
    );
}

/// The caller sees the numbers of a matrix where its type says, so a function of its own stands between.
#[test]
fn an_exported_function_has_one_in_front_of_it() {
    expect(
        &settled(
            r#"
struct Pair { a: float2x3, b: float2x3c }
fn turn(%0/pair: inout ptr<local, $Pair>, %1/m: float2x3) -> float2x3 export 32767 {
  %2 = field_ptr.1 %0 : ptr<local, float2x3c>
  %3 = elem_ptr %2, int(1) : ptr<local, float3>
  %4 = elem %1, int(0) : float3
  store %3, %4
  %5 = field_ptr.0 %0 : ptr<local, float2x3>
  %6 = load %5 : float2x3
  return %6
}
"#,
        ),
        r#"
struct Pair#0 { a: float2x3, b: float2x3c }
struct Pair#1 { a: float2x3, b: float2x3c }
fn turn#0(%0/pair: inout ptr<local, $Pair#0>, %1/m: float2x3) -> float2x3 {
  %2 = field_ptr.1 %0 : ptr<local, float2x3c>
  %3 = elem_ptr %2, int(1) : ptr<local, float3>
  %4 = elem %1, int(0) : float3
  store %3, %4
  %5 = field_ptr.0 %0 : ptr<local, float2x3>
  %6 = load %5 : float2x3
  return %6
}
fn turn#1(%0/pair: inout ptr<local, $Pair#1>, %1/m: float2x3) -> float2x3 export 32767 {
  %2 = var "pair" : ptr<local, $Pair#0>
  %3 = field_ptr.0 %0 : ptr<local, float2x3>
  %4 = load %3 : float2x3
  %5 = field_ptr.1 %0 : ptr<local, float2x3c>
  %6 = load %5 : float2x3c
  %7 = make %4, %6 : $Pair#0
  store %2, %7
  %8 = call turn#0(%2, %1) : float2x3
  %9 = field_ptr.0 %2 : ptr<local, float2x3>
  %10 = field_ptr.0 %0 : ptr<local, float2x3>
  %11 = load %9 : float2x3
  store %10, %11
  %12 = field_ptr.1 %2 : ptr<local, float2x3c>
  %13 = field_ptr.1 %0 : ptr<local, float2x3c>
  %14 = load %12 : float2x3c
  store %13, %14
  return %8
}
"#,
    );
}

/// Other threads see the variable of the program, so what goes to the mesh shaders is a copy of it.
#[test]
fn shared_memory_is_copied_for_mesh_shaders() {
    expect(
        &settled(
            r#"
struct Work { turns: float2x3[2], count: uint }
static @work: $Work in shared
static @more: $Work in shared
static @kept: $Work in private
fn main(%0/i: uint sys(SV_GroupIndex 0)) -> void {
  %1 = field_ptr.0 @work : ptr<shared, float2x3[2]>
  %2 = elem_ptr %1, %0 : ptr<shared, float2x3>
  %3 = elem_ptr %2, int(0) : ptr<shared, float3>
  store %3, const<float3>{float(1.0), float(2.0), float(3.0)}
  dispatch_mesh uint(1), uint(1), uint(1), @work
  return
}
fn other() -> void {
  %0 = load @kept : $Work
  store @more, %0
  dispatch_mesh uint(1), uint(1), uint(1), @more
  return
}
entry amplification "main" main threads 2 1 1 params(0)
entry amplification "other" other threads 2 1 1
"#,
        ),
        r#"
struct Work#0 { turns: float2x3[2], count: uint }
struct Work#1 { turns: float2x3[2 by 24], count: uint }
static @work#0: $Work#0 in shared
static @more: $Work#1 in shared
static @kept: $Work#0 in private
static @work#3: $Work#1 in shared
fn main(%0/i: uint sys(SV_GroupIndex 0)) -> void {
  %1 = field_ptr.0 @work#0 : ptr<shared, float2x3[2]>
  %2 = elem_ptr %1, %0 : ptr<shared, float2x3>
  %3 = elem_ptr %2, int(0) : ptr<shared, float3>
  store %3, const<float3>{float(1.0), float(2.0), float(3.0)}
  barrier.sync.shared
  %4 = field_ptr.0 @work#0 : ptr<shared, float2x3[2]>
  %5 = field_ptr.0 @work#3 : ptr<shared, float2x3[2 by 24]>
  %6 = elem_ptr %4, uint(0) : ptr<shared, float2x3>
  %7 = elem_ptr %5, uint(0) : ptr<shared, float2x3>
  %8 = load %6 : float2x3
  store %7, %8
  %9 = elem_ptr %4, uint(1) : ptr<shared, float2x3>
  %10 = elem_ptr %5, uint(1) : ptr<shared, float2x3>
  %11 = load %9 : float2x3
  store %10, %11
  %12 = field_ptr.1 @work#0 : ptr<shared, uint>
  %13 = field_ptr.1 @work#3 : ptr<shared, uint>
  %14 = load %12 : uint
  store %13, %14
  dispatch_mesh uint(1), uint(1), uint(1), @work#3
  return
}
fn other() -> void {
  %0 = load @kept : $Work#0
  %1 = field.0 %0 : float2x3[2]
  %2 = field_ptr.0 @more : ptr<shared, float2x3[2 by 24]>
  %3 = elem %1, uint(0) : float2x3
  %4 = elem_ptr %2, uint(0) : ptr<shared, float2x3>
  store %4, %3
  %5 = elem %1, uint(1) : float2x3
  %6 = elem_ptr %2, uint(1) : ptr<shared, float2x3>
  store %6, %5
  %7 = field.1 %0 : uint
  %8 = field_ptr.1 @more : ptr<shared, uint>
  store %8, %7
  dispatch_mesh uint(1), uint(1), uint(1), @more
  return
}
entry amplification "main" main threads 2 1 1
entry amplification "other" other threads 2 1 1
"#,
    );
}

/// DXC takes the only element of an array for the array when the struct has a matrix.
#[test]
fn a_single_struct_with_a_matrix_is_no_array() {
    expect(
        &settled(
            r#"
struct V { turn: float2x3 io(TURN 0 loc 0), far: float io(FAR 0 loc 2) }
struct One { turn: float2x3, far: float }
struct Few { ones: $One[1], lengths: float[1] }
static @few: $Few in private = zero<$Few>
fn main(%0/vs: $V[1], %1/i: uint sys(SV_PrimitiveID 0)) -> float3 io(B 0 loc 0) {
  %2 = elem %0, uint(0) : $V
  %3 = field.0 %2 : float2x3
  %4 = field.1 %2 : float
  %5 = make %3, %4 : $One
  %6 = make %5 : $One[1]
  %7 = field_ptr.0 @few : ptr<private, $One[1]>
  store %7, %6
  %8 = elem_ptr %7, %1 : ptr<private, $One>
  %9 = field_ptr.0 %8 : ptr<private, float2x3>
  %10 = elem_ptr %9, int(1) : ptr<private, float3>
  %11 = load %10 : float3
  return %11
}
entry geometry "main" main setup(takes point, gives point, vertices 1, instances 1) params(0, 1)
"#,
        ),
        r#"
struct Few { ones: $One, lengths: float[1] }
struct One { turn: float2x3, far: float }
struct V { turn: float2x3 io(TURN 0 loc 0), far: float io(FAR 0 loc 2) }
static @few: $Few in private = zero<$Few>
fn main(%0/vs: $V[1], %1/i: uint sys(SV_PrimitiveID 0)) -> float3 io(B 0 loc 0) {
  %2 = elem %0, uint(0) : $V
  %3 = field.0 %2 : float2x3
  %4 = field.1 %2 : float
  %5 = make %3, %4 : $One
  %6 = field_ptr.0 @few : ptr<private, $One>
  store %6, %5
  %7 = field_ptr.0 %6 : ptr<private, float2x3>
  %8 = elem_ptr %7, int(1) : ptr<private, float3>
  %9 = load %8 : float3
  return %9
}
entry geometry "main" main setup(takes point, gives point, vertices 1, instances 1)
"#,
    );
}
