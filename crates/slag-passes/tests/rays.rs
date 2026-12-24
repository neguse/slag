//! What ray tracing stages exchange, in the variables or parameters that a target has for it.

mod common;

use common::*;
use slag_base::Diags;
use slag_ir::*;
use slag_passes::{calls, compact, rays};

fn staged(lang: Lang, text: &str) -> (String, String) {
    let (mut m, mut names) = read(text);
    let mut diags = Diags::new();
    let done = rays::legalize_stages(&mut m, &Platform::new(lang), &mut names, &mut diags);
    let said: String = diags
        .iter()
        .map(|d| format!("{} {}\n", d.code, d.message))
        .collect();
    assert_eq!(done.is_none(), !said.is_empty());
    let order = calls::callees_first(&m, &names, &mut diags).unwrap();
    let m: Module<Mono> = compact::compact(&m, &order);
    let problems = verify(&m, &names);
    let text = print(&m, &names).to_string();
    assert!(problems.is_empty(), "{problems:#?}\n{text}");
    (text, said)
}

/// A shader that sends a part of a struct, and a value without content.
const SENDS: &str = r#"
struct Empty { }
struct Path { color: float4, list: float[2] }
param @scene: accel in handle bind(descriptor 0 0)
fn main() -> void {
  %0/p = var "p" : ptr<local, $Path>
  %1 = field_ptr.1 %0 : ptr<local, float[2]>
  %2 = load @scene : accel
  trace_ray %2, uint(0), uint(255), uint(0), uint(1), uint(0), zero<float3>, float(0.0), zero<float3>, float(1.0), %1
  %3/e = var "e" : ptr<local, $Empty>
  call_shader uint(2), %3
  call_shader uint(3), %0
  return
}
entry raygeneration "main" main
"#;

/// Two shaders that receive values in several parameters.
const RECEIVES: &str = r#"
struct Empty { }
struct Path { color: float4, list: float[2] }
fn hit(%0/at: float2, %1/p: inout ptr<local, $Path>, %2/e: inout ptr<local, $Empty>, %3/n: out ptr<local, uint>) -> void {
  %4 = field_ptr.1 %1 : ptr<local, float[2]>
  %5 = elem_ptr %4, int(1) : ptr<local, float>
  %6 = swizzle.y %0 : float
  store %5, %6
  store %3, uint(3)
  %7 = load %2 : $Empty
  store %2, %7
  return
}
fn serve(%0/x: inout ptr<local, float>) -> void {
  store %0, float(1.0)
  return
}
entry closesthit "hit" hit
entry callable "serve" serve
"#;

const REPORTS: &str = r#"
struct Empty { }
struct Sphere { normal: float3 }
fn find() -> void {
  %0 = report_hit float(1.0), uint(0), zero<$Empty> : bool
  if^1 %0 {
    %2 = report_hit float(2.0), uint(0), zero<$Empty> : bool
    break^1
  } else {
    break^1
  }
  return
}
entry intersection "find" find
"#;

#[test]
fn vulkan_has_a_variable_for_each_type_that_a_shader_sends() {
    let (text, _) = staged(Lang::Spirv, SENDS);
    expect(
        &text,
        r#"
struct DummyCallablePayload { _slang_dummy: uint }
struct Path { color: float4, list: float[2] }
struct Empty { }
param @scene: accel in handle bind(descriptor 0 0)
static @payload: float[2] in ray_payload
static @data#2: $DummyCallablePayload in callable_data
static @data#3: $Path in callable_data
fn main() -> void {
  %0/p = var "p" : ptr<local, $Path>
  %1 = field_ptr.1 %0 : ptr<local, float[2]>
  %2 = load @scene : accel
  %3 = load %1 : float[2]
  store @payload, %3
  trace_ray %2, uint(0), uint(255), uint(0), uint(1), uint(0), zero<float3>, float(0.0), zero<float3>, float(1.0), @payload
  %4 = load @payload : float[2]
  store %1, %4
  %5/e = var "e" : ptr<local, $Empty>
  call_shader uint(2), @data#2
  %6 = load %0 : $Path
  store @data#3, %6
  call_shader uint(3), @data#3
  %7 = load @data#3 : $Path
  store %0, %7
  return
}
entry raygeneration "main" main
"#,
    );
}

#[test]
fn direct3d_wants_structs_with_something_in_them() {
    let (text, _) = staged(Lang::Hlsl, SENDS);
    expect(
        &text,
        r#"
struct Path { color: float4, list: float[2] }
struct RayPayload_t { data: float[2] }
struct Empty { }
struct DummyCallablePayload { _slang_dummy: uint }
param @scene: accel in handle bind(descriptor 0 0)
fn main() -> void {
  %0/p = var "p" : ptr<local, $Path>
  %1 = field_ptr.1 %0 : ptr<local, float[2]>
  %2 = load @scene : accel
  %3 = var : ptr<local, $RayPayload_t>
  %4 = field_ptr.0 %3 : ptr<local, float[2]>
  %5 = load %1 : float[2]
  store %4, %5
  trace_ray %2, uint(0), uint(255), uint(0), uint(1), uint(0), zero<float3>, float(0.0), zero<float3>, float(1.0), %3
  %6 = load %4 : float[2]
  store %1, %6
  %7/e = var "e" : ptr<local, $Empty>
  %8 = var : ptr<local, $DummyCallablePayload>
  call_shader uint(2), %8
  call_shader uint(3), %0
  return
}
entry raygeneration "main" main
"#,
    );
}

#[test]
fn vulkan_receives_all_parameters_in_one_variable() {
    let (text, _) = staged(Lang::Spirv, RECEIVES);
    expect(
        &text,
        r#"
struct RayPayload_t { p: $Path, n: uint }
struct Path { color: float4, list: float[2] }
struct Empty { }
static @payload: $RayPayload_t in ray_payload_in io(_ 0 loc 0) entry 0
static @at: float2 in hit_attribute entry 0
static @x: float in callable_data_in entry 1
fn hit() -> void {
  %0/e = var : ptr<local, $Empty>
  %1/p = field_ptr.0 @payload : ptr<ray_payload_in, $Path>
  %2/n = field_ptr.1 @payload : ptr<ray_payload_in, uint>
  %3/at = load @at : float2
  %4 = field_ptr.1 %1 : ptr<ray_payload_in, float[2]>
  %5 = elem_ptr %4, int(1) : ptr<ray_payload_in, float>
  %6 = swizzle.y %3 : float
  store %5, %6
  store %2, uint(3)
  %7 = load %0 : $Empty
  store %0, %7
  return
}
fn serve() -> void {
  store @x, float(1.0)
  return
}
entry closesthit "hit" hit
entry callable "serve" serve
"#,
    );
}

#[test]
fn direct3d_has_the_payload_first_and_the_attributes_second() {
    let (text, _) = staged(Lang::Hlsl, RECEIVES);
    expect(
        &text,
        r#"
struct RayPayload_t { p: $Path, n: uint }
struct Path { color: float4, list: float[2] }
struct HitAttributes_t { data: float2 }
struct Empty { }
struct ForceVarIntoStructTemporarily_t { data: float }
fn hit(%0/payload: inout ptr<local, $RayPayload_t>, %1/at: $HitAttributes_t) -> void {
  %2/e = var : ptr<local, $Empty>
  %3/p = field_ptr.0 %0 : ptr<local, $Path>
  %4/n = field_ptr.1 %0 : ptr<local, uint>
  %5/at = field.0 %1 : float2
  %6 = field_ptr.1 %3 : ptr<local, float[2]>
  %7 = elem_ptr %6, int(1) : ptr<local, float>
  %8 = swizzle.y %5 : float
  store %7, %8
  store %4, uint(3)
  %9 = load %2 : $Empty
  store %2, %9
  return
}
fn serve(%0/x: inout ptr<local, $ForceVarIntoStructTemporarily_t>) -> void {
  %1/x = field_ptr.0 %0 : ptr<local, float>
  store %1, float(1.0)
  return
}
entry closesthit "hit" hit
entry callable "serve" serve
"#,
    );
}

#[test]
fn hits_without_attributes_need_no_value_in_vulkan() {
    let (text, _) = staged(Lang::Glsl, REPORTS);
    expect(
        &text,
        r#"
fn find() -> void {
  %0 = report_hit float(1.0), uint(0) : bool
  if^1 %0 {
    %1 = report_hit float(2.0), uint(0) : bool
    break^1
  } else {
    break^1
  }
  return
}
entry intersection "find" find
"#,
    );
}

/// Vulkan lets an intersection shader have only one of these variables.
#[test]
fn hits_with_two_types_of_attributes_are_refused_for_vulkan() {
    let one = REPORTS.replace(
        "float(2.0), uint(0), zero<$Empty>",
        "float(2.0), uint(0), zero<$Sphere>",
    );
    let two = one.replace("zero<$Empty>", "zero<float2>");
    for lang in [Lang::Spirv, Lang::Glsl] {
        let (_, said) = staged(lang, &two);
        assert!(said.starts_with("S0504 "), "{said}");
        assert_eq!(staged(lang, &one).1, "");
    }
    assert_eq!(staged(Lang::Hlsl, &two).1, "");
}

/// The attributes of a hit object have a variable of their own for each type. Without content there is nothing to ask for.
#[test]
fn vulkan_has_variables_for_the_attributes_of_hit_objects() {
    let text = r#"
struct Path { color: float4 }
struct Ball { normal: float3 }
struct Empty { }
param @scene: accel in handle
static @seen: float in private
fn main() -> void {
  %0/path = var "path" : ptr<local, $Path>
  %1/hit = var "hit" : ptr<local, hitobject>
  %2 = load @scene : accel
  hit_object.trace %1, %2, uint(0), uint(255), uint(0), uint(1), uint(0), zero<float3>, float(0.0), zero<float3>, float(1.0), %0
  reorder_thread %1, uint(3), uint(2)
  hit_object.invoke %1, %0
  %3/ball = var "ball" : ptr<local, $Ball>
  hit_object.attributes %1, %3
  %4/none = var "none" : ptr<local, $Empty>
  hit_object.attributes %1, %4
  %5 = field_ptr.0 %3 : ptr<local, float3>
  %6 = load %5 : float3
  %7 = swizzle.x %6 : float
  hit_object.make_at %1, %2, uint(1), uint(2), uint(3), uint(4), uint(5), zero<float3>, float(0.0), zero<float3>, float(1.0), zero<float2>
  store @seen, %7
  return
}
entry raygeneration "main" main
"#;
    let (text, said) = staged(Lang::Spirv, text);
    assert_eq!(said, "");
    expect(
        &text,
        r#"
struct Path { color: float4 }
struct Ball { normal: float3 }
struct Empty { }
param @scene: accel in handle
static @seen: float in private
static @payload: $Path in ray_payload
static @attributes#3: $Ball in hit_object_attribute
static @attributes#4: float2 in hit_object_attribute
fn main() -> void {
  %0/path = var "path" : ptr<local, $Path>
  %1/hit = var "hit" : ptr<local, hitobject>
  %2 = load @scene : accel
  %3 = load %0 : $Path
  store @payload, %3
  hit_object.trace %1, %2, uint(0), uint(255), uint(0), uint(1), uint(0), zero<float3>, float(0.0), zero<float3>, float(1.0), @payload
  %4 = load @payload : $Path
  store %0, %4
  reorder_thread %1, uint(3), uint(2)
  %5 = load %0 : $Path
  store @payload, %5
  hit_object.invoke %1, @payload
  %6 = load @payload : $Path
  store %0, %6
  %7/ball = var "ball" : ptr<local, $Ball>
  hit_object.attributes %1, @attributes#3
  %8 = load @attributes#3 : $Ball
  store %7, %8
  %9/none = var "none" : ptr<local, $Empty>
  %10 = field_ptr.0 %7 : ptr<local, float3>
  %11 = load %10 : float3
  %12 = swizzle.x %11 : float
  store @attributes#4, zero<float2>
  hit_object.make_at %1, %2, uint(1), uint(2), uint(3), uint(4), uint(5), zero<float3>, float(0.0), zero<float3>, float(1.0), @attributes#4
  store @seen, %12
  return
}
entry raygeneration "main" main
"#,
    );
}

/// DXC wants a struct as the payload, and as the attributes of a hit that a program has found in a box.
#[test]
fn direct3d_wants_structs_for_hit_objects_too() {
    let text = r#"
static @seen: float2 in private
fn main() -> void {
  %0/x = var "x" : ptr<local, float>
  %1/hit = var "hit" : ptr<local, hitobject>
  %2/q = var "q" : ptr<local, rayquery<0>>
  hit_object.from_query %1, %2, uint(3), zero<float2>
  hit_object.invoke %1, %0
  %3/at = var "at" : ptr<local, float2>
  hit_object.attributes %1, %3
  %4 = load %3 : float2
  store @seen, %4
  return
}
entry raygeneration "main" main
"#;
    let (text, said) = staged(Lang::Hlsl, text);
    assert_eq!(said, "");
    expect(
        &text,
        r#"
struct HitAttributes_t { data: float2 }
struct RayPayload_t { data: float }
static @seen: float2 in private
fn main() -> void {
  %0/x = var "x" : ptr<local, float>
  %1/hit = var "hit" : ptr<local, hitobject>
  %2/q = var "q" : ptr<local, rayquery<0>>
  %3 = make zero<float2> : $HitAttributes_t
  hit_object.from_query %1, %2, uint(3), %3
  %4 = var : ptr<local, $RayPayload_t>
  %5 = field_ptr.0 %4 : ptr<local, float>
  %6 = load %0 : float
  store %5, %6
  hit_object.invoke %1, %4
  %7 = load %5 : float
  store %0, %7
  %8/at = var "at" : ptr<local, float2>
  %9 = var : ptr<local, $HitAttributes_t>
  %10 = field_ptr.0 %9 : ptr<local, float2>
  hit_object.attributes %1, %9
  %11 = load %10 : float2
  store %8, %11
  %12 = load %8 : float2
  store @seen, %12
  return
}
entry raygeneration "main" main
"#,
    );
}
