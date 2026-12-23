//! What the verifier says about modules for emitters.

use slag_base::Names;
use slag_ir::*;

fn problems(lang: Lang, text: &str) -> Vec<String> {
    let mut names = Names::new();
    let m: Module<Target> = parse(text, &mut names).unwrap();
    let found = verify_target(&m, &Platform::new(lang), &names);
    found.iter().map(|t| t.to_string()).collect()
}

/// Checks that a change of the correct module gives problems, and that they are about this.
fn finds(what: &str, old: &str, new: &str) {
    assert!(GOOD.contains(old));
    let found = problems(Lang::Spirv, &GOOD.replace(old, new));
    assert!(
        !found.is_empty() && found.iter().all(|f| f.contains(what)),
        "{found:#?} instead of {what}"
    );
}

const GOOD: &str = r#"
struct Light [std430 size 16 align 16] { color: float3 @0, on: uint @12 }
param @lights: structured<$Light, ro> bind(descriptor 0 1)
param @maps: tex<2d, float4>[4] bind(descriptor 0 2)
param @linear: sampler bind(descriptor 0 3)
input @uv: float2 io(TEXCOORD 0 loc 0)
output @color: float4 sys(SV_Target 0 loc 0)
fn main() -> void {
  %0 = load @lights : structured<$Light, ro>
  %1 = buf_ptr %0, uint(0) : ptr<storage, $Light>
  %2 = field_ptr.0 %1 : ptr<storage, float3>
  %3 = load %2 : float3
  %4 = elem_ptr @maps, uint(2) : ptr<handle, tex<2d, float4>>
  %5 = load %4 : tex<2d, float4>
  %6 = load @linear : sampler
  %7 = load @uv : float2
  %8 = tex_sample %5, %6, %7 : float4
  %9 = make %3, float(1.0) : float4
  %10 = mul %8, %9 : float4
  loop^0 (%11: int = int(0)) {
    %12 = lt %11, int(4) : bool
    if^1 %12 { break^1 } else { break^0 }
    continue^0
  } step () {
    %13 = add %11, int(1) : int
    next^0 %13
  }
  store @color, %10
  return
}
entry fragment "main" main
"#;

#[test]
fn a_module_that_keeps_the_contract_has_no_problems() {
    assert_eq!(problems(Lang::Spirv, GOOD), Vec::<String>::new());
}

#[test]
fn memory_has_offsets_and_no_bool() {
    finds("contains a bool", "on: uint", "on: bool");
    finds("has no offsets", "color: float3 @0", "color: float3");
    finds("contains a matrix", "on: uint", "on: float2x2");
    finds("no stride", "on: uint", "on: uint[4]");
}

#[test]
fn resources_are_bound_and_used_in_place() {
    finds("no binding", "sampler bind(descriptor 0 3)", "sampler");
    finds(
        "is a resource in a wrong place",
        "  %8 = tex_sample %5,",
        "  %90 = select true, %5, %5 : tex<2d, float4>\n  %8 = tex_sample %90,",
    );
    finds(
        "is a resource in a wrong place",
        "  store @color",
        "  %90 = var : ptr<local, sampler>\n  store @color",
    );
}

#[test]
fn memory_is_read_in_small_parts() {
    finds(
        "more than one scalar or vector",
        "  %2 = field_ptr",
        "  %90 = load %1 : $Light\n  %2 = field_ptr",
    );
}

#[test]
fn jumps_have_the_form_of_structured_languages() {
    let at = "    continue^0\n";
    let deep =
        "    if^2 %12 { if^3 %12 { break^2 } else { break^3 } unreachable } else { break^2 }\n";
    finds("form of jump", at, &format!("{deep}{at}"));
    let outer = "    loop^2 () { break^0 } step () { next^2 }\n";
    finds("form of jump", at, outer);
    finds("form of jump", "    next^0 %13", "    return");
}

#[test]
fn functions_are_reached_and_do_not_call_themselves() {
    let f = |body: &str| format!("fn f() -> void {{ {body} return }}\nentry fragment");
    finds("no entry point", "entry fragment", &f(""));
    let called = GOOD.replace("  store @color", "  call f()\n  store @color");
    let found = |body| problems(Lang::Spirv, &called.replace("entry fragment", &f(body)));
    assert_eq!(found(""), Vec::<String>::new());
    assert_eq!(found("call f()"), ["calls: some function calls itself"]);
}

#[test]
fn varyings_are_globals_or_parameters() {
    let found = problems(Lang::Metal, GOOD);
    assert_eq!(found.len(), 2, "{found:#?}");
    let text = r#"
struct Out { color: float4 sys(SV_Target 0), depth: float }
fn main(%0/uv: float2 io(TEXCOORD 0 loc 0)) -> $Out {
  %1 = make %0, float(0.0), float(1.0) : float4
  %2 = make %1, float(0.5) : $Out
  return %2
}
entry fragment "main" main
"#;
    let found = problems(Lang::Metal, text);
    assert!(
        found.len() == 1 && found[0].contains("struct of varyings"),
        "{found:#?}"
    );
    let good = text.replace("depth: float", "depth: float sys(SV_Depth 0)");
    assert_eq!(problems(Lang::Metal, &good), Vec::<String>::new());
}
