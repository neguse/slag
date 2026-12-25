//! Subpass inputs of Metal.

mod common;

use common::*;
use slag_base::Diags;
use slag_ir::*;
use slag_passes::*;

fn made_inputs(text: &str, lang: Lang) -> (String, String) {
    let (mut m, names) = read(text);
    let mut diags = Diags::new();
    subpass::make_inputs(&mut m, &Platform::new(lang), &names, &mut diags);
    let order = calls::callees_first(&m, &names, &mut diags).unwrap();
    let m: Module<Mono> = compact::compact(&m, &order);
    let problems = verify(&m, &names);
    let text = print(&m, &names).to_string();
    assert!(problems.is_empty(), "{problems:#?}\n{text}");
    let said = diags.iter().map(|d| format!("{} {}\n", d.code, d.message));
    (text, said.collect())
}

const READS: &str = r#"
param @color: tex<subpass, float4> in handle bind(texture 0 0) bind(attachment 0 1)
param @depth: tex<subpass, float> in handle bind(texture 0 1) bind(attachment 0 0)
fn main(%0/uv: float2) -> float4 {
  %1 = load @color : tex<subpass, float4>
  %2 = subpass_load %1 : float4
  return %2
}
fn other() -> float {
  %0 = call deep() : float
  return %0
}
fn deep() -> float {
  %0 = load @depth : tex<subpass, float>
  %1 = subpass_load %0 : float
  return %1
}
entry fragment "main" main
entry fragment "other" other
"#;

#[test]
fn each_entry_point_takes_what_it_reads() {
    let (text, said) = made_inputs(READS, Lang::Metal);
    assert_eq!(said, "");
    expect(
        &text,
        r#"
param @color#0: tex<subpass, float4> in handle bind(texture 0 0) bind(attachment 0 1)
param @depth#1: tex<subpass, float> in handle bind(texture 0 1) bind(attachment 0 0)
static @color#2: float4 in private
static @depth#3: float in private
fn main(%0/uv: float2, %1: float4 sys(SV_Target 1)) -> float4 {
  store @color#2, %1
  %2 = load @color#0 : tex<subpass, float4>
  %3 = load @color#2 : float4
  return %3
}
fn deep() -> float {
  %0 = load @depth#1 : tex<subpass, float>
  %1 = load @depth#3 : float
  return %1
}
fn other(%0: float sys(SV_Target 0)) -> float {
  store @depth#3, %0
  %1 = call deep() : float
  return %1
}
entry fragment "main" main
entry fragment "other" other
"#,
    );
}

/// Metal refuses two parameters for one attachment.
#[test]
fn an_attachment_with_two_names_is_one_parameter() {
    let (text, said) = made_inputs(
        r#"
param @one: tex<subpass, float> in handle bind(texture 0 0) bind(attachment 0 2)
param @other: tex<subpass, float> in handle bind(texture 0 1) bind(attachment 0 2)
fn main() -> float {
  %0 = load @one : tex<subpass, float>
  %1 = subpass_load %0 : float
  %2 = load @other : tex<subpass, float>
  %3 = subpass_load %2 : float
  %4 = add %1, %3 : float
  return %4
}
entry fragment "main" main
"#,
        Lang::Metal,
    );
    assert_eq!(said, "");
    expect(
        &text,
        r#"
param @one#0: tex<subpass, float> in handle bind(texture 0 0) bind(attachment 0 2)
param @other#1: tex<subpass, float> in handle bind(texture 0 1) bind(attachment 0 2)
static @one#2: float in private
static @other#3: float in private
fn main(%0: float sys(SV_Target 2)) -> float {
  store @one#2, %0
  store @other#3, %0
  %1 = load @one#0 : tex<subpass, float>
  %2 = load @one#2 : float
  %3 = load @other#1 : tex<subpass, float>
  %4 = load @other#3 : float
  %5 = add %2, %4 : float
  return %5
}
entry fragment "main" main
"#,
    );
}

/// The place in a parameter block says nothing about the attachment, and only one sample arrives.
#[test]
fn what_metal_cannot_choose_is_reported() {
    let said = made_inputs(
        r#"
param @block.color: tex<subpass, float4> in handle bind(texture 0 0)
param @many: tex<subpass, float, ms> in handle bind(texture 0 1) bind(attachment 0 0)
fn main(%0/i: int) -> float {
  %1 = load @block.color : tex<subpass, float4>
  %2 = subpass_load %1 : float4
  %3 = load @many : tex<subpass, float, ms>
  %4 = subpass_load %3, %0 : float
  return %4
}
entry fragment "main" main
"#,
        Lang::Metal,
    )
    .1;
    let codes: Vec<&str> = said.lines().map(|l| &l[..6]).collect();
    assert_eq!(codes, ["E56109", "E56107"], "{said}");
}

/// The other languages have the instruction.
#[test]
fn other_languages_keep_the_resource() {
    let (text, _) = made_inputs(READS, Lang::Hlsl);
    assert!(text.contains("subpass_load"), "{text}");
}
