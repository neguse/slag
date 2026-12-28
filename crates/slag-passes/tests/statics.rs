//! `static` variables that hold resources.

mod common;

use common::*;
use slag_base::Diags;
use slag_ir::*;
use slag_passes::*;

/// Runs the pass with the calls that it needs, and leaves the simplest form of what the entry points do.
fn made_local(text: &str) -> String {
    let (mut m, names) = read(text);
    let mut diags = Diags::new();
    let order = calls::callees_first(&m, &names, &mut diags).unwrap();
    calls::copy_arguments(&mut m);
    let users = statics::users(&mut m, &order);
    calls::inline(
        &mut m,
        &order,
        &mut Room::unlimited(),
        &mut diags,
        |_, f| users[f],
    )
    .unwrap();
    let order = calls::callees_first(&m, &names, &mut diags).unwrap();
    statics::make_local(&mut m, &order, None);
    let m: Module<Mono> = compact::compact(&m, &order);
    let problems = verify(&m, &names);
    let text = print(&m, &names).to_string();
    assert!(problems.is_empty(), "{problems:#?}\n{text}");
    text
}

/// Functions without such variables keep their calls, and `static` data stays where it is.
#[test]
fn every_entry_point_gets_its_own_variables() {
    expect(
        &made_local(
            r#"
struct Set { map: tex<2d, float4>, all: sampler[2] }
param @map: tex<2d, float4> in handle
param @first: sampler in handle
static @set: $Set in private
static @count: uint in private
fn main() -> void {
  %0 = load @map : tex<2d, float4>
  %1 = field_ptr.0 @set : ptr<private, tex<2d, float4>>
  store %1, %0
  %2 = call sample(uint(1)) : float4
  %3 = call next() : uint
  return
}
fn other() -> void {
  %0 = field_ptr.0 @set : ptr<private, tex<2d, float4>>
  call fill(%0)
  %1 = call next() : uint
  return
}
fn fill(%0/to: ref ptr<private, tex<2d, float4>>) -> void {
  %1 = load @map : tex<2d, float4>
  store %0, %1
  return
}
fn sample(%0/i: uint) -> float4 {
  %1 = field_ptr.0 @set : ptr<private, tex<2d, float4>>
  %2 = load %1 : tex<2d, float4>
  %3 = field_ptr.1 @set : ptr<private, sampler[2]>
  %4 = elem_ptr %3, %0 : ptr<private, sampler>
  %5 = load @first : sampler
  store %4, %5
  %6 = load %4 : sampler
  %7 = tex_sample %2, %6, const<float2>{float(0.5), float(0.5)} : float4
  return %7
}
fn next() -> uint {
  %0 = load @count : uint
  %1 = add %0, uint(1) : uint
  store @count, %1
  return %1
}
entry fragment "main" main
entry fragment "other" other
"#,
        ),
        r#"
        struct Set { map: tex<2d, float4>, all: sampler[2] }
        param @map: tex<2d, float4> in handle
        param @first: sampler in handle
        static @count: uint in private
        fn next() -> uint {
          %0 = load @count : uint
          %1 = add %0, uint(1) : uint
          store @count, %1
          return %1
        }
        fn main() -> void {
          %0 = var "set" : ptr<local, $Set>
          %1 = load @map : tex<2d, float4>
          %2 = field_ptr.0 %0 : ptr<local, tex<2d, float4>>
          store %2, %1
          %3 = field_ptr.0 %0 : ptr<local, tex<2d, float4>>
          %4 = load %3 : tex<2d, float4>
          %5 = field_ptr.1 %0 : ptr<local, sampler[2]>
          %6 = elem_ptr %5, uint(1) : ptr<local, sampler>
          %7 = load @first : sampler
          store %6, %7
          %8 = load %6 : sampler
          %9 = tex_sample %4, %8, const<float2>{float(0.5), float(0.5)} : float4
          %10 = call next() : uint
          return
        }
        fn other() -> void {
          %0 = var "set" : ptr<local, $Set>
          %1/to = field_ptr.0 %0 : ptr<local, tex<2d, float4>>
          %2 = load @map : tex<2d, float4>
          store %1, %2
          %3 = call next() : uint
          return
        }
        entry fragment "main" main
        entry fragment "other" other
        "#,
    );
}

/// An exported function is called again, and then it finds what it has left in the variable.
#[test]
fn entry_points_without_calls_need_no_variables_of_the_program() {
    let (mut m, names) = read(
        r#"
static @count: uint in private = uint(3)
shared @sum: uint in shared
const @table: uint[2] in private = const<uint[2]>{uint(1), uint(2)}
fn main() -> void {
  %0 = load @count : uint
  %1 = elem_ptr @table, %0 : ptr<private, uint>
  %2 = load %1 : uint
  store @count, %2
  store @sum, %2
  return
}
fn next() -> uint export 65535 {
  %0 = load @count : uint
  %1 = add %0, uint(1) : uint
  store @count, %1
  return %1
}
entry compute "main" main threads 1 1 1
"#,
    );
    statics::make_all_local(&mut m, None);
    expect(
        &print(&m, &names),
        r#"
        static @count: uint in private = uint(3)
        shared @sum: uint in shared
        const @table: uint[2] in private = const<uint[2]>{uint(1), uint(2)}
        fn main() -> void {
          %0 = var "count" : ptr<local, uint>
          store %0, uint(3)
          %1 = load %0 : uint
          %2 = elem_ptr @table, %1 : ptr<private, uint>
          %3 = load %2 : uint
          store %0, %3
          store @sum, %3
          return
        }
        fn next() -> uint export 65535 {
          %0 = load @count : uint
          %1 = add %0, uint(1) : uint
          store @count, %1
          return %1
        }
        entry compute "main" main threads 1 1 1
        "#,
    );
}

/// A value between stages that GLSL has in a variable is only copied when a function that is called uses it.
#[test]
fn values_between_stages_stay_in_variables_only_for_other_functions() {
    let text = made_local(
        r#"
static @seen: float in private io(_ 0) exchanged in
static @shown: float in private io(_ 0) exchanged in
static @own: float in private
fn helper() -> float noinline {
  %0 = load @shown : float
  return %0
}
fn main(%0: float of @seen, %1: float of @shown) -> float {
  store @seen, %0
  store @shown, %1
  store @own, %0
  %2 = load @seen : float
  %3 = call helper() : float
  %4 = add %2, %3 : float
  return %4
}
entry fragment "main" main
"#,
    );
    assert!(text.contains("static @shown: float in private"), "{text}");
    assert!(text.contains("static @own: float in private"), "{text}");
    assert!(!text.contains("@seen"), "{text}");
}

/// SPIR-V has no constants with an address, so every entry point that reaches such a variable or constant stores the value first.
#[test]
fn addresses_are_stored_before_anything_else() {
    let (mut m, names) = read(
        r#"
static @last: ptr<device, int> in private = zero<ptr<device, int>>
static @count: int in private = int(3)
const @table: ptr<device, int>[2] in private = zero<ptr<device, int>[2]>
fn main(%0/i: uint) -> void {
  %1 = call read(%0) : ptr<device, int>
  store @last, %1
  return
}
fn other(%0/i: uint) -> void {
  %1 = load @count : int
  store @count, %1
  return
}
fn read(%0/i: uint) -> ptr<device, int> {
  %1 = elem_ptr @table, %0 : ptr<private, ptr<device, int>>
  %2 = load %1 : ptr<device, int>
  return %2
}
entry fragment "main" main
entry fragment "other" other
"#,
    );
    let mut diags = Diags::new();
    let order = calls::callees_first(&m, &names, &mut diags).unwrap();
    statics::store_addresses(&mut m, &order, &Platform::new(Lang::Spirv));
    expect(
        &print(&m, &names),
        r#"
        static @last: ptr<device, int> in private
        static @count: int in private = int(3)
        static @table: ptr<device, int>[2] in private
        fn main(%0/i: uint) -> void {
          store @table, zero<ptr<device, int>[2]>
          store @last, zero<ptr<device, int>>
          %1 = call read(%0) : ptr<device, int>
          store @last, %1
          return
        }
        fn other(%0/i: uint) -> void {
          %1 = load @count : int
          store @count, %1
          return
        }
        fn read(%0/i: uint) -> ptr<device, int> {
          %1 = elem_ptr @table, %0 : ptr<private, ptr<device, int>>
          %2 = load %1 : ptr<device, int>
          return %2
        }
        entry fragment "main" main
        entry fragment "other" other
        "#,
    );
}
