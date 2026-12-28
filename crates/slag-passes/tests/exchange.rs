//! The variables of GLSL that the stages of ray tracing exchange, and the numbers by which a program names them.

mod common;

use common::*;
use slag_base::Diags;
use slag_ir::*;
use slag_passes::{calls, compact, exchange};

fn settled(lang: Lang, text: &str) -> (String, String) {
    let (mut m, names) = read(text);
    let mut diags = Diags::new();
    let done = exchange::settle(
        &mut m,
        &Platform::new(lang),
        None,
        &mut Room::unlimited(),
        &names,
        &mut diags,
    );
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

/// A function that gets the number of a variable. The second number is that of what the shader has received.
const NUMBERS: &str = r#"
param @scene: accel in handle bind(descriptor 0 0)
static @out: float4 in ray_payload io(_ 0 loc 1)
static @got: float in ray_payload_in io(_ 0 loc 4)
fn trace(%0/n: int) -> void {
  %1 = load @scene : accel
  %2 = exchanged.ray_payload %0 : ptr<device, void>
  trace_ray %1, uint(0), uint(255), uint(0), uint(1), uint(0), zero<float3>, float(0.0), zero<float3>, float(1.0), %2
  return
}
fn hit() -> void {
  call trace(int(1))
  %0 = add int(1), int(3) : int
  call trace(%0)
  return
}
entry closesthit "hit" hit
"#;

#[test]
fn a_number_becomes_the_variable_in_the_place_of_the_call() {
    let (text, _) = settled(Lang::Spirv, NUMBERS);
    let traces: Vec<&str> = text.lines().filter(|l| l.contains("trace_ray")).collect();
    assert_eq!(traces.len(), 2, "{text}");
    assert!(traces[0].ends_with("float(1.0), @out"), "{text}");
    assert!(traces[1].ends_with("float(1.0), @got"), "{text}");
    assert!(!text.contains("exchanged"), "{text}");
}

/// GLSL reports a hit without naming its attributes, and Direct3D takes them as an operand.
#[test]
fn a_report_gets_the_attributes_for_direct3d() {
    let shader = r#"
static @at: float2 in hit_attribute
fn found(%0/t: float) -> bool {
  %1 = report_hit %0, uint(1) : bool
  return %1
}
fn hit() -> void {
  store @at, const<float2>{float(1.0), float(2.0)}
  %0 = call found(float(0.5)) : bool
  return
}
fn miss() -> void {
  %0 = call found(float(4.0)) : bool
  return
}
entry intersection "hit" hit
entry intersection "miss" miss
"#;
    for lang in [Lang::Hlsl, Lang::Dxil] {
        let (text, _) = settled(lang, shader);
        expect(
            &text,
            r#"
            fn hit() -> void {
              %0 = var "at" : ptr<local, float2>
              store %0, const<float2>{float(1.0), float(2.0)}
              %1 = load %0 : float2
              %2 = report_hit float(0.5), uint(1), %1 : bool
              return
            }
            fn miss() -> void {
              %0 = report_hit float(4.0), uint(1), uint(0) : bool
              return
            }
            entry intersection "hit" hit
            entry intersection "miss" miss
            "#,
        );
    }
    assert!(
        settled(Lang::Spirv, shader)
            .0
            .contains("report_hit %0, uint(1) : bool")
    );
    // A shader can do without any variable that stages exchange.
    let alone = r#"
fn main() -> void {
  %0 = report_hit float(4.0), uint(1) : bool
  return
}
entry intersection "main" main
"#;
    let (text, _) = settled(Lang::Hlsl, alone);
    assert!(
        text.contains("report_hit float(4.0), uint(1), uint(0) : bool"),
        "{text}"
    );
}

#[test]
fn a_number_without_a_variable_is_reported() {
    let (_, said) = settled(Lang::Spirv, &NUMBERS.replace("loc 4", "loc 5"));
    assert_eq!(
        said,
        "E39999 no variable at location 4 holds the payload of a ray\n"
    );
}

/// An any-hit shader whose work is in another function.
const RECEIVES: &str = r#"
static @got: float2 in ray_payload_in io(_ 0 loc 0)
static @place: float2 in hit_attribute io(_ 0 loc 0)
fn add() -> void {
  %0 = elem_ptr @got, int(1) : ptr<ray_payload_in, float>
  store %0, float(2.0)
  end_hit.accept
  return
}
fn hit() -> void {
  %0 = load @place : float2
  store @got, %0
  call add()
  return
}
entry anyhit "hit" hit
"#;

#[test]
fn direct3d_gets_parameters_that_all_the_work_can_reach() {
    let (text, _) = settled(Lang::Hlsl, RECEIVES);
    expect(
        &text,
        r#"
fn hit(%0: inout ptr<local, float2>, %1: float2) -> void {
  %2 = var "place" : ptr<local, float2>
  store %2, %1
  %3 = load %2 : float2
  store %0, %3
  %4 = elem_ptr %0, int(1) : ptr<local, float>
  store %4, float(2.0)
  end_hit.accept
  return
}
entry anyhit "hit" hit
"#,
    );
}

/// Nobody can write to an empty value, so its address does not keep a function from being one of its own.
#[test]
fn direct3d_has_the_empty_variables_of_functions_in_the_entry_point() {
    const EMPTY: &str = r#"
struct Empty { }
static @held: $Empty[2] in callable_data io(_ 0)
fn take(%0/p: ref ptr<callable_data, $Empty[2]>, %1: uint) -> void noinline {
  %2 = elem_ptr %0, %1 : ptr<callable_data, $Empty>
  call one(%2)
  return
}
fn one(%0/p: ref ptr<callable_data, $Empty>) -> void noinline {
  return
}
fn start() -> void {
  call take(@held, uint(1))
  return
}
entry raygeneration "start" start
"#;
    let (text, _) = settled(Lang::Hlsl, EMPTY);
    assert!(!text.contains("callable_data"), "{text}");
    assert!(text.contains("call take("), "{text}");
    let (text, _) = settled(Lang::Spirv, EMPTY);
    assert!(text.contains("call take(@held"), "{text}");
}

#[test]
fn vulkan_keeps_the_variables() {
    let (text, _) = settled(Lang::Spirv, RECEIVES);
    assert!(
        text.contains("static @got: float2 in ray_payload_in"),
        "{text}"
    );
    assert!(text.contains("fn hit() -> void"), "{text}");
}

#[test]
fn a_stage_without_such_a_variable_is_reported() {
    let text = RECEIVES.replace("entry anyhit", "entry miss");
    let (_, said) = settled(Lang::Spirv, &text);
    assert_eq!(
        said,
        "S0507 'place' holds the attributes of a hit, which a miss shader cannot use\n"
    );
}
