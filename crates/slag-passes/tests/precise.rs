//! Which arithmetic has a part in a value that the source wants exactly.

mod common;

use common::*;
use slag_base::{Diags, Names};
use slag_ir::*;
use slag_passes::*;

/// The instructions that the pass marks, in the order of the text.
fn marked(text: &str) -> Vec<String> {
    let (mut m, names) = read(text);
    let mut diags = Diags::new();
    precise::mark(&mut m, &Platform::new(Lang::Spirv), &mut diags);
    assert!(diags.is_empty());
    marks(&m, &names)
}

fn marks(m: &Module<Mono>, names: &Names) -> Vec<String> {
    let text = print(m, names).to_string();
    let lines = text.lines().filter(|l| l.contains("!1"));
    let word = |l: &str| l.split(" = ").nth(1).map(|r| r.replace("!1", ""));
    lines.filter_map(word).collect()
}

#[test]
fn values_are_followed_through_jumps_and_variables() {
    let marks = marked(
        "
fn f(%0: float, %1: float, %2: bool) -> float {
  %3 = var : ptr<local, float>
  %4 = var : ptr<local, float>
  %5 = mul %0, float(3.0) : float
  store %3, %5
  %6 = if^1 %2 : float {
    %7 = load %3 : float
    %8 = add %7, float(1.0) : float
    break^1 %8
  } else {
    break^1 %1
  }
  %9 = div %0, %1 : float
  store!2 %4, %6
  %10 = load %4 : float
  %11 = sub %9, %10 : float
  return %11
}",
    );
    assert_eq!(
        marks,
        ["mul %0, float(3.0) : float", "add %7, float(1.0) : float"]
    );
}

#[test]
fn the_rounds_of_a_loop_follow_each_other() {
    let marks = marked(
        "
fn f(%0: float, %1: int) -> void {
  %2 = var : ptr<local, float>
  %3 = add %0, float(1.0) : float
  %4 = loop^1 (%5: float = %3, %6: int = int(0)) : float {
    %7 = lt %6, %1 : bool
    if^2 %7 {
      break^2
    } else {
      break^1 %5
    }
    %8 = mul %5, %0 : float
    continue^1 %8
  } step (%9: float) {
    %10 = sub %9, float(2.0) : float
    %11 = add %6, int(1) : int
    next^1 %10, %11
  }
  store!2 %2, %4
  return
}",
    );
    assert_eq!(
        marks,
        [
            "add %0, float(1.0) : float",
            "mul %5, %0 : float",
            "sub %9, float(2.0) : float"
        ]
    );
}

#[test]
fn values_come_from_callers_and_from_what_is_called() {
    let marks = marked(
        "
static @kept: float in private
fn twice(%0: float) -> float {
  %1 = mul %0, float(2.0) : float
  return %1
}
fn give(%0: out ptr<local, float>, %1: float) -> void {
  %2 = load @kept : float
  %3 = add %1, %2 : float
  store %0, %3
  return
}
fn keep(%0: float) -> void {
  %1 = var : ptr<local, float>
  store!2 %1, %0
  return
}
fn main(%0: float) -> void {
  %7 = neg %0 : float
  store @kept, %7
  %1 = div %0, float(3.0) : float
  %2 = var : ptr<local, float>
  call give(%2, %1)
  %3 = load %2 : float
  %4 = call twice(%3) : float
  call keep(%4)
  %5 = sub %0, %3 : float
  return
}",
    );
    // Only the difference has no part in it.
    assert_eq!(
        marks,
        [
            "mul %0, float(2.0) : float",
            "add %1, %2 : float",
            "neg %0 : float",
            "div %0, float(3.0) : float"
        ]
    );
}

#[test]
fn only_what_leads_to_an_invariant_output_is_exact() {
    let source = "
struct Out { at: float4 sys(SV_Position 0 invariant), light: float io(LIGHT 0) }
fn bend(%0: float) -> float {
  %1 = mul %0, float(2.0) : float
  return %1
}
fn made(%0: float) -> $Out {
  %1 = call bend(%0) : float
  %2 = add %1, float(1.0) : float
  %3 = splat %2 : float4
  %4 = sub %0, float(1.0) : float
  %5 = make %3, %4 : $Out
  return %5
}
fn stored(%0: out ptr<local, $Out>, %1: float) -> void {
  %2 = add %1, float(3.0) : float
  %3 = field_ptr.0 %0 : ptr<local, float4>
  %4 = elem_ptr %3, int(1) : ptr<local, float>
  store %4, %2
  %5 = add %1, float(4.0) : float
  %6 = field_ptr.1 %0 : ptr<local, float>
  store %6, %5
  return
}
fn alone(%0: float) -> float4 sys(SV_Position 0 invariant) {
  %1 = add %0, float(5.0) : float
  %2 = splat %1 : float4
  return %2
}
fn given(%0: out ptr<local, float> io(LIGHT 0 invariant), %1: out ptr<local, float> io(LIGHT 1), %2: float) -> void {
  %3 = add %2, float(6.0) : float
  store %0, %3
  %4 = add %2, float(7.0) : float
  store %1, %4
  return
}";
    let marked = |lang| {
        let (mut m, names) = read(source);
        precise::mark_outputs(&mut m, lang);
        marks(&m, &names)
    };
    assert_eq!(
        marked(Lang::Hlsl),
        [
            "mul %0, float(2.0) : float",
            "add %1, float(1.0) : float",
            "add %1, float(3.0) : float",
            "add %0, float(5.0) : float",
            "add %2, float(6.0) : float"
        ]
    );
    // Metal has a word for the position.
    assert_eq!(marked(Lang::Metal), ["add %2, float(6.0) : float"]);
}
