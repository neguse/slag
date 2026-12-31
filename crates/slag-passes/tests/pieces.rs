//! Shaders that receive or make the vertices of a primitive.

use crate::common::*;
use slag_base::Diags;
use slag_ir::*;
use slag_passes::*;

/// The entry points in the form of a target, before anything replaces the variables that they use.
fn legal(lang: Lang, text: &str) -> (String, String) {
    let platform = newest(lang);
    let (mut m, mut names) = read(text);
    let mut diags = Diags::new();
    let done = pieces::inline_users(&mut m, &mut Room::unlimited(), &names, &mut diags).is_some()
        && entry::legalize_entries(&mut m, &platform, &mut names, &mut diags, &entry::Given)
            .is_some();
    let said = diags.iter().map(|d| format!("{} {}\n", d.code, d.message));
    let said: String = said.collect();
    if !done {
        return (String::new(), said);
    }
    let (mut t, funcs) = split(&mut m);
    for (_, f) in funcs.iter_mut() {
        clean(&mut f.body, &mut t);
    }
    let order = calls::callees_first(&m, &names, &mut diags).unwrap();
    let m: Module<Mono> = compact::compact(&m, &order);
    let problems = verify(&m, &names);
    let text = print(&m, &names).to_string();
    assert!(problems.is_empty(), "{problems:#?}\n{text}");
    (text, said)
}

fn check(lang: Lang, text: &str, expected: &str) {
    let (text, said) = legal(lang, text);
    assert_eq!(said, "");
    expect(&text, expected);
}

const STREAM: &str = r#"
struct A { uv: float2 io(UV 0), place: float4 sys(SV_Position 0) }
fn give(%0/to: inout ptr<local, outlet<triangles, $A>>, %1/a: $A) -> void {
  %2 = load %0 : outlet<triangles, $A>
  emit_vertex %2, %1
  return
}
fn main(%0/a: $A[3], %1/to: inout ptr<local, outlet<triangles, $A>> note(stream)) -> void {
  %2 = elem %0, int(1) : $A
  call give(%1, %2)
  %3 = load %1 : outlet<triangles, $A>
  end_strip %3
  return
}
entry geometry "main" main setup(takes triangle, gives triangle, vertices 3, instances 1) params(0, 1)
"#;

/// Vulkan has a variable for each member of a vertex, and an array of them for each member of those that arrive.
#[test]
fn a_stream_has_the_variables_of_one_vertex() {
    check(
        Lang::Spirv,
        STREAM,
        r#"
input @a.uv: float2[3] in input io(UV 0 loc 0) entry 0
input @a.place: float4[3] in input sys(SV_Position 0) entry 0
output @to.uv: float2 in output io(UV 0 loc 0) entry 0
output @to.place: float4 in output sys(SV_Position 0) entry 0
fn main() -> void {
  %0 = elem_ptr @a.uv, int(1) : ptr<input, float2>
  %1 = load %0 : float2
  %2 = elem_ptr @a.place, int(1) : ptr<input, float4>
  %3 = load %2 : float4
  store @to.uv, %1
  store @to.place, %3
  emit_vertex
  end_strip
  return
}
entry geometry "main" main setup(takes triangle, gives triangle, vertices 3, instances 1)
"#,
    );
}

/// Direct3D keeps the object to which the shader gives its vertices.
#[test]
fn a_stream_stays_a_parameter() {
    check(
        Lang::Hlsl,
        STREAM,
        r#"
struct A { uv: float2 io(UV 0 loc 0), place: float4 sys(SV_Position 0) }
fn main(%0/a: $A[3], %1/to: outlet<triangles, $A>) -> void {
  %2 = elem %0, int(1) : $A
  %3 = field.0 %2 : float2
  %4 = elem %0, int(1) : $A
  %5 = field.1 %4 : float4
  %6 = make %3, %5 : $A
  emit_vertex %1, %6
  end_strip %1
  return
}
entry geometry "main" main setup(takes triangle, gives triangle, vertices 3, instances 1)
"#,
    );
}

const PATCH: &str = r#"
struct A { uv: float2 io(UV 0) }
struct F { e: float[2] sys(SV_TessFactor 0), middle: float2 io(MIDDLE 0) }
fn fold(%0/made: $A[2] patch made) -> $F {
  %1 = elem %0, int(1) : $A
  %2 = field.0 %1 : float2
  %3 = swizzle.x %2 : float
  %4 = make float(1.0), %3 : float[2]
  %5 = elem %0, int(0) : $A
  %6 = field.0 %5 : float2
  %7 = make %4, %6 : $F
  return %7
}
fn main(%0/from: $A[2] patch received, %1/i: uint sys(SV_OutputControlPointID 0)) -> $A {
  %2 = sub uint(1), %1 : uint
  %3 = elem %0, %2 : $A
  return %3
}
entry hull "main" main setup(gives line, domain isoline, partitioning integer, vertices 2, patch fold) params(0, 1)
"#;

/// Vulkan has one function, which runs for each point.
/// Only the first run computes what the patch has once, after all of them have given their point.
#[test]
fn a_patch_follows_its_points() {
    check(
        Lang::Spirv,
        PATCH,
        r#"
input @from.uv: float2[2] in input io(UV 0 loc 0) entry 0
input @i: uint in input sys(SV_OutputControlPointID 0) entry 0
output @entryPointParam_main.uv: float2[2] in output io(UV 0 loc 0) entry 0
output @entryPointParam_fold.e: float[4] in output sys(SV_TessFactor 0 perpatch) entry 0
output @entryPointParam_fold.middle: float2 in output io(MIDDLE 0 loc 1 perpatch) entry 0
fn main() -> void {
  %0/i = load @i : uint
  %1 = sub uint(1), %0 : uint
  %2 = elem_ptr @from.uv, %1 : ptr<input, float2>
  %3 = load %2 : float2
  %4 = load @i : uint
  %5 = elem_ptr @entryPointParam_main.uv, %4 : ptr<output, float2>
  store %5, %3
  barrier.sync
  %6 = eq %4, uint(0) : bool
  if^9 %6 {
    %7 = elem_ptr @entryPointParam_main.uv, int(1) : ptr<output, float2>
    %8 = load %7 : float2
    %9 = swizzle.x %8 : float
    %10 = elem_ptr @entryPointParam_main.uv, int(0) : ptr<output, float2>
    %11 = load %10 : float2
    %12 = make float(1.0), %9, float(0.0), float(0.0) : float[4]
    store @entryPointParam_fold.e, %12
    store @entryPointParam_fold.middle, %11
    break^9
  } else {
    break^9
  }
  return
}
entry hull "main" main setup(gives line, domain isoline, partitioning integer, vertices 2)
"#,
    );
}

/// Direct3D runs a function of its own for the patch, and hands it the points.
#[test]
fn a_patch_has_a_function() {
    check(
        Lang::Hlsl,
        PATCH,
        r#"
struct A { uv: float2 io(UV 0 loc 0) }
struct F { e: float[2] sys(SV_TessFactor 0 perpatch), middle: float2 io(MIDDLE 0 loc 1 perpatch) }
fn main(%0/from: $A[2] patch received, %1/i: uint sys(SV_OutputControlPointID 0)) -> float2 io(UV 0 loc 0) {
  %2 = sub uint(1), %1 : uint
  %3 = elem %0, %2 : $A
  %4 = field.0 %3 : float2
  return %4
}
fn fold(%0/made: $A[2] patch made) -> $F {
  %1 = elem %0, int(1) : $A
  %2 = field.0 %1 : float2
  %3 = swizzle.x %2 : float
  %4 = make float(1.0), %3 : float[2]
  %5 = elem %0, int(0) : $A
  %6 = field.0 %5 : float2
  %7 = make %4, %6 : $F
  return %7
}
entry hull "main" main setup(gives line, domain isoline, partitioning integer, vertices 2, patch fold)
"#,
    );
}

const MESH: &str = r#"
struct V { place: float4 sys(SV_Position 0), uv: float2 io(UV 0) }
fn main(%0/v: inout ptr<local, outlet<vertices, $V[3]>> note(vertices), %1/n: inout ptr<local, outlet<indices, uint3[1]>> note(indices), %2/i: uint sys(SV_GroupIndex 0)) -> void {
  mesh_counts uint(3), uint(1)
  %3 = load %0 : outlet<vertices, $V[3]>
  %4 = outlet_ptr %3, %2 : ptr<output, $V>
  store %4, zero<$V>
  %5 = load %1 : outlet<indices, uint3[1]>
  %6 = outlet_ptr %5, uint(0) : ptr<output, uint3>
  store %6, zero<uint3>
  return
}
entry mesh "main" main threads 3 1 1 setup(gives triangle, vertices 3, primitives 1) params(0, 1, 2)
"#;

#[test]
fn a_mesh_has_arrays_of_variables() {
    check(
        Lang::Spirv,
        MESH,
        r#"
input @i: uint in input sys(SV_GroupIndex 0) entry 0
output @v.place: float4[3] in output sys(SV_Position 0) entry 0
output @v.uv: float2[3] in output io(UV 0 loc 0) entry 0
output @n: uint3[1] in output sys(primitive_indices 0) entry 0
fn main() -> void {
  %0/i = load @i : uint
  mesh_counts uint(3), uint(1)
  %1 = elem_ptr @v.place, %0 : ptr<output, float4>
  store %1, zero<float4>
  %2 = elem_ptr @v.uv, %0 : ptr<output, float2>
  store %2, zero<float2>
  %3 = elem_ptr @n, uint(0) : ptr<output, uint3>
  store %3, zero<uint3>
  return
}
entry mesh "main" main threads 3 1 1 setup(gives triangle, vertices 3, primitives 1)
"#,
    );
}

/// Metal has functions that take a whole vertex.
#[test]
fn a_mesh_takes_whole_vertices() {
    check(
        Lang::Metal,
        MESH,
        r#"
struct V { place: float4 sys(SV_Position 0), uv: float2 io(UV 0 loc 0) }
fn main(%0/i: uint sys(SV_GroupIndex 0), %1/v: outlet<vertices, $V[3]>, %2/n: outlet<indices, uint3[1]> sys(primitive_indices 0)) -> void {
  mesh_counts uint(3), uint(1)
  outlet_set %1, %0, const<$V>{zero<float4>, zero<float2>}
  outlet_set %2, uint(0), zero<uint3>
  return
}
entry mesh "main" main threads 3 1 1 setup(gives triangle, vertices 3, primitives 1)
"#,
    );
}

/// No stage gets what goes to a variable that no parameter is in, and a function that is no entry point can have one, too.
#[test]
fn a_mesh_gives_nothing_to_a_place_that_is_not_there() {
    let text = r#"
struct V { place: float4 sys(SV_Position 0), uv: float2 io(UV 0) }
fn inner(%0/i: uint) -> void {
  %1/own = var "own" : ptr<local, outlet<vertices, $V[3]>>
  %2 = load %1 : outlet<vertices, $V[3]>
  %3 = outlet_ptr %2, %0 : ptr<output, $V>
  store %3, zero<$V>
  return
}
fn main(%0/v: inout ptr<local, outlet<vertices, $V[3]>> note(vertices), %1/n: inout ptr<local, outlet<indices, uint3[1]>> note(indices), %2/i: uint sys(SV_GroupIndex 0)) -> void {
  mesh_counts uint(3), uint(1)
  %3/own = var "own" : ptr<local, outlet<vertices, $V[3]>>
  %4 = load %3 : outlet<vertices, $V[3]>
  %5 = outlet_ptr %4, %2 : ptr<output, $V>
  %6 = field_ptr.1 %5 : ptr<output, float2>
  %7 = elem_ptr %6, %2 : ptr<output, float>
  store %7, float(1)
  outlet_set %4, uint(1), zero<$V>
  call inner(%2)
  return
}
entry mesh "main" main threads 3 1 1 setup(gives triangle, vertices 3, primitives 1) params(0, 1, 2)
"#;
    check(
        Lang::Spirv,
        text,
        r#"
input @i: uint in input sys(SV_GroupIndex 0) entry 0
fn inner(%0/i: uint) -> void {
  return
}
fn main() -> void {
  %0/i = load @i : uint
  mesh_counts uint(3), uint(1)
  call inner(%0)
  return
}
entry mesh "main" main threads 3 1 1 setup(gives triangle, vertices 3, primitives 1)
"#,
    );
}

/// Then nobody can say to which of the two the vertices go.
#[test]
fn a_place_that_is_chosen_is_refused() {
    let text = r#"
struct V { place: float4 sys(SV_Position 0) }
struct F { id: uint io(ID 0) }
fn main(%0/v: inout ptr<local, outlet<vertices, $V[3]>> note(vertices), %1/n: inout ptr<local, outlet<indices, uint3[1]>> note(indices), %2/a: inout ptr<local, outlet<primitives, $F[1]>>, %3/b: inout ptr<local, outlet<primitives, $F[1]>>, %4/i: uint sys(SV_GroupIndex 0)) -> void {
  mesh_counts uint(3), uint(1)
  %5 = load %2 : outlet<primitives, $F[1]>
  %6 = load %3 : outlet<primitives, $F[1]>
  %7 = eq %4, uint(0) : bool
  %8 = select %7, %5, %6 : outlet<primitives, $F[1]>
  %9 = outlet_ptr %8, uint(0) : ptr<output, $F>
  %10 = field_ptr.0 %9 : ptr<output, uint>
  store %10, uint(1)
  return
}
entry mesh "main" main threads 1 1 1 setup(gives triangle, vertices 3, primitives 1) params(0, 1, 2, 3, 4)
"#;
    let (_, said) = legal(Lang::Spirv, text);
    assert_eq!(
        said,
        "S0001 slag does not support a stream that is chosen while the shader runs yet\n"
    );
}
