//! Indexes that are known and lead outside of what they choose from.

use crate::common::*;
use slag_base::{Diags, List, Loc, Names, Severity};
use slag_ir::*;
use slag_passes::*;

/// What a step says about a module in which every instruction has a place of its own, and the module after it.
fn after<R>(
    source: &str,
    step: impl Fn(&mut Module<Mono>, &[FuncId], &Names, &mut Diags) -> R,
) -> (String, String) {
    let (mut m, names) = read(source);
    let mut diags = Diags::new();
    let mut places = 1..;
    for (_, f) in m.funcs.iter_mut() {
        for (_, i) in f.body.insts.iter_mut() {
            i.loc = Loc(places.next().unwrap());
        }
    }
    let order: List<FuncId> = m.funcs.ids().collect();
    step(&mut m, &order, &names, &mut diags);
    assert_valid(&m, &names, "the step");
    let said = diags.iter().map(|d| {
        let kind = match d.severity {
            Severity::Error => "error",
            _ => "warning",
        };
        format!("{kind} {} {}\n", d.code, d.message)
    });
    (said.collect(), print(&m, &names).to_string())
}

const FUNCTIONS: &str = r#"
struct S { few: float[3], rows: float2x3 }
fn other(%0/p: inout ptr<local, float>) -> void {
  return
}
fn values(%0/a: float[3], %1/v: float3, %2/i: int) -> float {
  %3 = elem %0, int(2) : float
  %4 = elem %0, int(3) : float
  %5 = elem %1, int(-1) : float
  %6 = elem %0, %2 : float
  %7 = with_elem %0, int(5), %3 : float[3]
  %8 = elem %7, int(0) : float
  %9 = add %4, %5 : float
  %10 = add %6, %8 : float
  %11 = add %9, %10 : float
  return %11
}
fn places(%0/x: float) -> float {
  %1/s = var : ptr<local, $S>
  %2 = field_ptr.0 %1 : ptr<local, float[3]>
  %3 = elem_ptr %2, uint(3) : ptr<local, float>
  store %3, %0
  call other(%3)
  %4 = load %3 : float
  %5 = field_ptr.1 %1 : ptr<local, float2x3>
  %6 = elem_ptr %5, uint(2) : ptr<local, float3>
  store_swizzle.xy %6, zero<float2>
  %7 = elem_ptr %6, uint(1) : ptr<local, float>
  store %7, %0
  return %4
}
"#;

#[test]
fn what_is_wrong_for_every_call_is_an_error() {
    let (said, text) = after(FUNCTIONS, outside::report);
    assert_eq!(
        said,
        "\
error E30029 index 3 is outside of 'float[3]', which has 3 elements
error E30029 index -1 is outside of 'float3', which has 3 components
error E30029 index 5 is outside of 'float[3]', which has 3 elements
error E30029 index 3 is outside of 'float[3]', which has 3 elements
error E30029 index 2 is outside of 'float2x3', which has 2 rows
"
    );
    let (m, names) = read(FUNCTIONS);
    assert_eq!(text, print(&m, &names).to_string());
}

/// A function that gets such an address writes to a variable that nobody else sees.
#[test]
fn what_only_some_call_makes_wrong_is_left_out() {
    let (said, text) = after(FUNCTIONS, outside::leave_out);
    assert_eq!(said.lines().count(), 5, "{said}");
    assert!(said.lines().all(|l| l.starts_with("warning E30029 ")));
    expect(
        &text,
        r#"
        struct S { few: float[3], rows: float2x3 }
        fn other(%0/p: inout ptr<local, float>) -> void {
          return
        }
        fn values(%0/a: float[3], %1/v: float3, %2/i: int) -> float {
          %3 = elem %0, int(2) : float
          %4 = elem %0, %2 : float
          %5 = elem %0, int(0) : float
          %6 = add undef<float>, undef<float> : float
          %7 = add %4, %5 : float
          %8 = add %6, %7 : float
          return %8
        }
        fn places(%0/x: float) -> float {
          %1/s = var : ptr<local, $S>
          %2 = field_ptr.0 %1 : ptr<local, float[3]>
          %3 = var : ptr<local, float>
          store %3, %0
          call other(%3)
          %4 = load %3 : float
          %5 = field_ptr.1 %1 : ptr<local, float2x3>
          %6 = var : ptr<local, float3>
          store_swizzle.xy %6, zero<float2>
          %7 = elem_ptr %6, uint(1) : ptr<local, float>
          store %7, %0
          return %4
        }
        "#,
    );
}

const SHARED: &str = r#"
static @few: uint[3] in shared
static @pairs: uint2[2] in shared
fn main() -> void {
  %0 = elem_ptr @few, uint(3) : ptr<shared, uint>
  %1 = atomic.add %0, uint(1) : uint
  %2 = elem_ptr @few, uint(0) : ptr<shared, uint>
  store %2, %1
  %3 = elem_ptr @pairs, uint(2) : ptr<shared, uint2>
  %4 = elem_ptr %3, uint(1) : ptr<shared, uint>
  %5 = load %4 : uint
  store %4, uint(7)
  store %2, %5
  return
}
entry compute "main" main threads 4 1 1
"#;

#[test]
fn nothing_is_changed_in_shared_memory() {
    let (said, text) = after(SHARED, outside::leave_out);
    assert_eq!(said.lines().count(), 2, "{said}");
    expect(
        &text,
        r#"
        static @few: uint[3] in shared
        static @pairs: uint2[2] in shared
        fn main() -> void {
          %0 = elem_ptr @few, uint(0) : ptr<shared, uint>
          %1 = elem_ptr @few, uint(0) : ptr<shared, uint>
          store %1, undef<uint>
          %2 = elem_ptr @pairs, uint(0) : ptr<shared, uint2>
          %3 = elem_ptr %2, uint(1) : ptr<shared, uint>
          store %1, undef<uint>
          return
        }
        entry compute "main" main threads 4 1 1
        "#,
    );
}

const MESH: &str = r#"
struct V { place: float4 sys(SV_Position 0) }
fn main(%0/v: outlet<vertices, $V[3]>, %1/n: outlet<indices, uint3[1]>, %2/k: uint) -> void {
  mesh_counts uint(4), uint(1)
  mesh_counts %2, uint(2)
  outlet_set %0, uint(3), zero<$V>
  outlet_set %0, uint(2), zero<$V>
  %3 = outlet_ptr %1, uint(1) : ptr<output, uint3>
  store %3, zero<uint3>
  return
}
entry mesh "main" main threads 3 1 1 setup(gives triangle, vertices 3, primitives 1)
"#;

/// Upstream says nothing about these, so the shader has to stay one that works.
#[test]
fn a_mesh_gives_only_what_it_has_room_for() {
    let (said, _) = after(MESH, outside::report);
    assert_eq!(said, "");
    let (said, text) = after(MESH, outside::leave_out);
    assert_eq!(
        said,
        "\
warning S0805 this mesh shader gives 4 vertices, but has room for 3
warning S0805 this mesh shader gives 2 primitives, but has room for 1
warning E30029 index 3 is outside of this list, which has 3 elements
warning E30029 index 1 is outside of this list, which has 1 element
"
    );
    expect(
        &text,
        r#"
        struct V { place: float4 sys(SV_Position 0) }
        fn main(%0/v: outlet<vertices, $V[3]>, %1/n: outlet<indices, uint3[1]>, %2/k: uint) -> void {
          mesh_counts uint(3), uint(1)
          mesh_counts %2, uint(1)
          outlet_set %0, uint(2), zero<$V>
          %3 = outlet_ptr %1, uint(0) : ptr<output, uint3>
          return
        }
        entry mesh "main" main threads 3 1 1 setup(gives triangle, vertices 3, primitives 1)
        "#,
    );
}

/// Only a buffer may go on behind the element that its array names.
#[test]
fn the_only_element_has_every_index() {
    let (said, text) = after(
        r#"
struct S { list: int[1] }
param @b: structured<$S, rw, std430> in handle
const @k: int[1] in private = const<int[1]>{int(7)}
fn f(%0/a: int[1], %1/i: int, %2/two: int[2], %16/row: float1x3, %17/one: int1) -> int {
  %3/s = var : ptr<local, $S>
  %4 = field_ptr.0 %3 : ptr<local, int[1]>
  %5 = elem_ptr %4, %1 : ptr<local, int>
  store %5, %1
  %6 = elem_ptr @k, %1 : ptr<private, int>
  %7 = load %6 : int
  %8 = elem %0, %1 : int
  %9 = with_elem %0, %1, %8 : int[1]
  %10 = elem %2, %1 : int
  %18 = elem %16, %1 : float3
  %19 = elem %18, %1 : float
  %20 = elem %17, %1 : int
  %11 = load @b : structured<$S, rw, std430>
  %12 = buf_ptr %11, %1 : ptr<storage, $S>
  %13 = field_ptr.0 %12 : ptr<storage, int[1]>
  %14 = elem_ptr %13, %1 : ptr<storage, int>
  %15 = load %14 : int
  return %15
}
"#,
        |m, order, _, _| assert!(outside::name_only_elements(m, order)),
    );
    assert_eq!(said, "");
    expect(
        &text,
        r#"
        struct S { list: int[1] }
        param @b: structured<$S, rw, std430> in handle
        const @k: int[1] in private = const<int[1]>{int(7)}
        fn f(%0/a: int[1], %1/i: int, %2/two: int[2], %3/row: float1x3, %4/one: int1) -> int {
          %5/s = var : ptr<local, $S>
          %6 = field_ptr.0 %5 : ptr<local, int[1]>
          %7 = elem_ptr %6, uint(0) : ptr<local, int>
          store %7, %1
          %8 = elem_ptr @k, uint(0) : ptr<private, int>
          %9 = load %8 : int
          %10 = elem %0, uint(0) : int
          %11 = with_elem %0, uint(0), %10 : int[1]
          %12 = elem %2, %1 : int
          %13 = elem %3, uint(0) : float3
          %14 = elem %13, %1 : float
          %15 = elem %4, uint(0) : int
          %16 = load @b : structured<$S, rw, std430>
          %17 = buf_ptr %16, %1 : ptr<storage, $S>
          %18 = field_ptr.0 %17 : ptr<storage, int[1]>
          %19 = elem_ptr %18, %1 : ptr<storage, int>
          %20 = load %19 : int
          return %20
        }
        "#,
    );
}

/// Copies of one instruction have one place.
#[test]
fn each_place_is_told_once() {
    let told = |place: Loc| {
        let (mut m, names) = read(FUNCTIONS);
        put_all_at(&mut m, place);
        let order: List<FuncId> = m.funcs.ids().collect();
        let mut diags = Diags::new();
        outside::report(&mut m, &order, &names, &mut diags);
        let told: Vec<String> = diags.iter().map(|d| d.message.to_string()).collect();
        told
    };
    let one = told(Loc(1));
    let once: std::collections::BTreeSet<&String> = one.iter().collect();
    assert_eq!(one.len(), once.len(), "{one:?}");
    // Without places nobody knows which of them are one, so nothing is left out.
    let all = told(Loc::NONE);
    assert!(all.len() > one.len(), "{all:?}");
    assert!(one.iter().all(|m| all.contains(m)), "{all:?}");
}

/// The function has to stand in the place of its call then, and there the wrong index is left out.
#[test]
fn a_constant_of_a_call_that_leads_outside_of_an_array_is_found() {
    let (mut m, names) = read(
        "
fn chosen(%0/a: float[3], %1/i: int) -> float {
  %2 = cast %1 : uint
  %3 = elem %0, %2 : float
  return %3
}
fn passes(%0/a: float[3], %1/i: int) -> float {
  %2 = call chosen(%0, %1) : float
  return %2
}
fn place(%0/a: inout ptr<local, float[2]>, %1/i: int) -> void {
  %2 = elem_ptr %0, %1 : ptr<local, float>
  store %2, float(0.0)
  return
}
fn component(%0/v: float3, %1/i: int) -> float {
  %2 = elem %0, %1 : float
  return %2
}
fn right(%0/a: float[3], %1/i: int) -> float {
  %2 = elem %0, %1 : float
  return %2
}
fn main(%0/a: float[3], %1/i: int) -> float {
  %2 = call passes(%0, int(3)) : float
  %3 = call right(%0, int(2)) : float
  %4 = call right(%0, %1) : float
  %5/b = var : ptr<local, float[2]>
  call place(%5, int(-1))
  %6 = splat %2 : float3
  %7 = call component(%6, int(2)) : float
  %8 = add %3, %4 : float
  %9 = add %7, %8 : float
  return %9
}
",
    );
    let order: List<FuncId> = m.funcs.ids().collect();
    let found = outside::given(&mut m, &order);
    let mut found: Vec<&str> = found.iter().map(|&f| names.get(m.funcs[f].name)).collect();
    found.sort();
    assert_eq!(found, ["chosen", "passes", "place"]);
}
