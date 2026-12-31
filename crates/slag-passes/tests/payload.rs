//! The variable that the threads of an amplification shader fill for their meshes.

use crate::common::*;
use slag_base::Diags;
use slag_ir::*;

/// The program for a target.
fn legal(lang: Lang, text: &str) -> String {
    let (m, mut names) = read(text);
    let platform = newest(lang);
    let mut diags = Diags::new();
    let made = prepared(m, &platform, &mut names, &mut diags);
    assert!(diags.is_empty(), "{:?}", diags.iter().next());
    print(&made.expect("nothing is reported").module, &names).to_string()
}

/// Each thread fills one element, and the last function starts the meshes.
const FILLED: &str = r#"
struct Work { ids: uint[8], count: uint }
shared @work: $Work in shared
fn fill(%0/i: uint) -> void {
  %1 = field_ptr.0 @work : ptr<shared, uint[8]>
  %2 = elem_ptr %1, %0 : ptr<shared, uint>
  store %2, %0
  %3 = field_ptr.1 @work : ptr<shared, uint>
  %4 = atomic.add %3, uint(1) : uint
  return
}
fn main(%0/i: uint sys(SV_GroupIndex 0)) -> void {
  call fill(%0)
  dispatch_mesh uint(1), uint(1), uint(1), @work
  return
}
entry amplification "main" main threads 8 1 1
"#;

/// A copy that a thread makes would miss what others write after it.
#[test]
fn vulkan_gives_the_variable_itself() {
    expect(
        &legal(Lang::Glsl, FILLED),
        r#"
        struct Work { ids: uint[8], count: uint }
        shared @work: $Work in payload
        input @i: uint in input sys(SV_GroupIndex 0) entry 0
        fn fill(%0/i: uint) -> void {
          %1 = field_ptr.0 @work : ptr<payload, uint[8]>
          %2 = elem_ptr %1, %0 : ptr<payload, uint>
          store %2, %0
          %3 = field_ptr.1 @work : ptr<payload, uint>
          %4 = atomic.add.device %3, uint(1) : uint
          return
        }
        fn main() -> void {
          %0/i = load @i : uint
          call fill(%0)
          dispatch_mesh uint(1), uint(1), uint(1), @work
          return
        }
        entry amplification "main" main threads 8 1 1
        "#,
    );
}

/// Metal has no atomic operations in the memory from which meshes read.
#[test]
fn metal_copies_the_variable_when_all_threads_have_arrived() {
    expect(
        &legal(Lang::Metal, FILLED),
        r#"
        struct Work { ids: uint[8], count: uint }
        shared @work: $Work in shared
        fn fill(%0/i: uint) -> void {
          %1 = field_ptr.0 @work : ptr<shared, uint[8]>
          %2 = elem_ptr %1, %0 : ptr<shared, uint>
          store %2, %0
          %3 = field_ptr.1 @work : ptr<shared, uint>
          %4 = atomic.add.device %3, uint(1) : uint
          return
        }
        fn main(%0/i: uint sys(SV_GroupIndex 0), %1/payload_out: ref ptr<payload, $Work> sys(mesh_payload 0)) -> void {
          call fill(%0)
          barrier.sync.shared
          %2 = load @work : $Work
          store %1, %2
          dispatch_mesh uint(1), uint(1), uint(1), %1
          return
        }
        entry amplification "main" main threads 8 1 1
        "#,
    );
}

/// What has no content is left out everywhere, but the instruction cannot do without an address.
#[test]
fn a_payload_without_content_becomes_a_number_that_nobody_reads() {
    let text = r#"
struct Nothing { }
struct Inside { all: $Nothing[4], none: float4[0] }
shared @inside: $Inside in shared
fn main() -> void {
  dispatch_mesh uint(1), uint(1), uint(1), @inside
  return
}
entry amplification "main" main threads 1 1 1
"#;
    expect(
        &legal(Lang::Spirv, text),
        r#"
        shared @payload: uint in payload
        fn main() -> void {
          dispatch_mesh uint(1), uint(1), uint(1), @payload
          return
        }
        entry amplification "main" main threads 1 1 1
        "#,
    );
    let (m, mut names) = read(text);
    let mut diags = Diags::new();
    let made = prepared(m, &newest(Lang::Dxil), &mut names, &mut diags);
    assert!(made.is_none());
    assert_eq!(diags.errors(), 1);
}

/// The memory from which meshes read exists in no other stage.
#[test]
fn a_variable_that_another_stage_uses_is_copied_in_vulkan() {
    let text = format!(
        r#"{FILLED}
fn sum(%0/i: uint sys(SV_GroupIndex 0)) -> void {{
  call fill(%0)
  return
}}
entry compute "sum" sum threads 8 1 1
"#
    );
    expect(
        &legal(Lang::Spirv, &text),
        r#"
        struct Work { ids: uint[8], count: uint }
        shared @work#0: $Work in shared
        input @i#1: uint in input sys(SV_GroupIndex 0) entry 0
        shared @work#2: $Work in payload
        input @i#3: uint in input sys(SV_GroupIndex 0) entry 1
        fn fill(%0/i: uint) -> void {
          %1 = field_ptr.0 @work#0 : ptr<shared, uint[8]>
          %2 = elem_ptr %1, %0 : ptr<shared, uint>
          store %2, %0
          %3 = field_ptr.1 @work#0 : ptr<shared, uint>
          %4 = atomic.add.device %3, uint(1) : uint
          return
        }
        fn main() -> void {
          %0/i = load @i#1 : uint
          call fill(%0)
          barrier.sync.shared
          %1 = load @work#0 : $Work
          store @work#2, %1
          dispatch_mesh uint(1), uint(1), uint(1), @work#2
          return
        }
        fn sum() -> void {
          %0/i = load @i#3 : uint
          call fill(%0)
          return
        }
        entry amplification "main" main threads 8 1 1
        entry compute "sum" sum threads 8 1 1
        "#,
    );
}

/// Nobody writes to the variable of a single thread while it copies it.
#[test]
fn a_single_thread_does_not_wait() {
    let text = FILLED.replace("threads 8 1 1", "threads 1 1 1");
    let made = legal(Lang::Metal, &text);
    assert!(!made.contains("barrier"), "{made}");
}

/// The compiler for HLSL and the validator take nothing but a struct.
#[test]
fn direct3d_gives_a_struct() {
    let text = r#"
shared @count: uint in shared
fn main(%0/i: uint sys(SV_GroupIndex 0)) -> void {
  %1 = atomic.add @count, uint(1) : uint
  dispatch_mesh uint(1), uint(1), uint(1), @count
  return
}
fn mesh(%0/count: uint sys(mesh_payload 0), %1/v: outlet<vertices, float4[1]> sys(SV_Position 0), %2/i: outlet<indices, uint[1]>) -> void {
  mesh_counts uint(1), uint(1)
  %3 = cast %0 : float
  %4 = splat %3 : float4
  outlet_set %1, uint(0), %4
  outlet_set %2, uint(0), uint(0)
  return
}
entry amplification "main" main threads 8 1 1
entry mesh "mesh" mesh threads 1 1 1 setup(gives point, vertices 1, primitives 1)
"#;
    expect(
        &legal(Lang::Hlsl, text),
        r#"
        struct MeshPayload { data: uint }
        struct mesh_Result { v: float4 sys(SV_Position 0) }
        shared @count: $MeshPayload in shared
        fn main(%0/i: uint sys(SV_GroupIndex 0)) -> void {
          %1 = field_ptr.0 @count : ptr<shared, uint>
          %2 = atomic.add.device %1, uint(1) : uint
          dispatch_mesh uint(1), uint(1), uint(1), @count
          return
        }
        fn mesh(%0/v: outlet<vertices, $mesh_Result[1]>, %1/i: outlet<indices, uint[1]> sys(primitive_indices 0), %2/count: $MeshPayload sys(mesh_payload 0)) -> void {
          %3/count = field.0 %2 : uint
          mesh_counts uint(1), uint(1)
          %4 = cast %3 : float
          %5 = splat %4 : float4
          %6 = make %5 : $mesh_Result
          %7 = outlet_ptr %0, uint(0) : ptr<output, $mesh_Result>
          store %7, %6
          %8 = outlet_ptr %1, uint(0) : ptr<output, uint>
          store %8, uint(0)
          return
        }
        entry amplification "main" main threads 8 1 1
        entry mesh "mesh" mesh threads 1 1 1 setup(gives point, vertices 1, primitives 1)
        "#,
    );
}

/// A shader has one variable from which its meshes read, and it can call each of these functions.
#[test]
fn exported_functions_share_the_variable_in_glsl() {
    let text = r#"
struct Work { count: uint }
shared @work: $Work in shared
fn starts(%0/n: uint) -> void export 8192 {
  %1 = field_ptr.0 @work : ptr<shared, uint>
  store %1, %0
  dispatch_mesh %0, uint(1), uint(1), @work
  return
}
fn starts_own(%0/n: uint) -> void export 8192 {
  %1/own = var : ptr<local, $Work>
  %2 = field_ptr.0 %1 : ptr<local, uint>
  store %2, %0
  dispatch_mesh %0, uint(1), uint(1), %1
  return
}
"#;
    expect(
        &legal(Lang::Glsl, text),
        r#"
        struct Work { count: uint }
        shared @work#0: $Work in shared
        shared @work#1: $Work in payload
        fn starts(%0/n: uint) -> void export 8192 {
          %1 = field_ptr.0 @work#0 : ptr<shared, uint>
          store %1, %0
          barrier.sync.shared
          %2 = load @work#0 : $Work
          store @work#1, %2
          dispatch_mesh %0, uint(1), uint(1), @work#1
          return
        }
        fn starts_own(%0/n: uint) -> void export 8192 {
          %1 = make %0 : $Work
          store @work#1, %1
          dispatch_mesh %0, uint(1), uint(1), @work#1
          return
        }
        "#,
    );
}
