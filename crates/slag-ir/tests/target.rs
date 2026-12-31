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
param @lights: structured<$Light, ro, std430> bind(descriptor 0 1)
param @maps: tex<2d, float4>[4] bind(descriptor 0 2)
param @linear: sampler bind(descriptor 0 3)
input @uv: float2 io(TEXCOORD 0 loc 0)
output @color: float4 sys(SV_Target 0 loc 0)
fn main() -> void {
  %0 = load @lights : structured<$Light, ro, std430>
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
    let vague = GOOD.replace("ro, std430>", "ro, target>");
    let found = problems(Lang::Spirv, &vague);
    assert!(found[0].contains("does not say which rules"), "{found:#?}");
    let asks = "  %90 = buf_stride %0 : uint\n  %2 = field_ptr";
    finds("a stride is not a constant", "  %2 = field_ptr", asks);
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
fn only_the_function_that_takes_a_resource_names_it() {
    let good = r#"
param @map: tex<2d, float4> in handle
fn peek(%0/map: tex<2d, float4> holds @map, %1/at: int2) -> float4 export 65535 {
  %2 = load @map : tex<2d, float4>
  %3 = tex_load %2, %1, int(0) : float4
  return %3
}
fn zero(%0/at: int2) -> float4 export 65535 {
  return zero<float4>
}
"#;
    assert_eq!(problems(Lang::Metal, good), Vec::<String>::new());
    let load = "  %2 = load @map : tex<2d, float4>\n";
    for (old, new, what) in [
        (
            "in handle",
            "in handle bind(texture 0 1)",
            ["it has no binding, or it is a parameter with one"].as_slice(),
        ),
        (
            " holds @map",
            "",
            &["it has no binding", "a resource is passed to it"],
        ),
        (
            "holds @map, %1/at: int2) -> float4 export 65535",
            "holds @map, %1/at: int2) -> float4",
            &["no entry point reaches", "a resource is passed to it"],
        ),
        (
            "%0/map: tex<2d, float4> holds",
            "%0/map: tex<3d, float4> holds",
            &["a resource is passed to it"],
        ),
        (
            "  return zero<float4>",
            &format!("{load}  return zero<float4>"),
            &["it names a resource that only another function takes"],
        ),
    ] {
        assert!(good.contains(old), "{old}");
        let found = problems(Lang::Metal, &good.replace(old, new));
        let is_known = |f: &String| what.iter().any(|w| f.contains(w));
        assert!(
            found.len() == what.len() && found.iter().all(is_known),
            "{old}: {found:#?}"
        );
    }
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
    // A loop that ends inside the step is no way out of it, but a return from there is one.
    let inner = |end: &str| {
        let body = format!("if^3 true {{ {end} }} else {{ break^3 }} break^2");
        GOOD.replace(
            "    next^0 %13",
            &format!("    loop^2 () {{ {body} }} step () {{ next^2 }}\n    next^0 %13"),
        )
    };
    let found = |end| problems(Lang::Spirv, &inner(end));
    assert_eq!(found("continue^2"), Vec::<String>::new());
    // SPIR-V has no step that can end the shader. No way leads to the other place, so its emitter can let that one lead anywhere.
    assert!(found("return")[0].contains("form of jump"));
    for lang in [Lang::Spirv, Lang::Metal] {
        let of_nothing = problems(lang, &inner("unreachable"));
        assert!(!of_nothing.iter().any(|p| p.contains("form of jump")));
    }
}

#[test]
fn large_values_are_handled_in_parts() {
    let at = "  store @color";
    let raw = |code: &str| {
        let text = GOOD.replace(at, &format!("  %90 = load @raw : bytes<rw>\n{code}{at}"));
        text.replace(
            "input @uv",
            "param @raw: bytes<rw> bind(descriptor 0 4)\ninput @uv",
        )
    };
    let found = |code| problems(Lang::Spirv, &raw(code)).join("\n");
    assert_eq!(found("  byte_store %90, uint(0), %3\n"), "");
    assert!(found("  byte_store %90, uint(0), true\n").contains("byte_store moves"));
    assert!(found("  %91 = byte_load %90, uint(0) : float2x2\n").contains("byte_load moves"));
    let sum = "  %91 = splat %90 : float2x2\n  %92 = add %91, %91 : float2x2\n";
    let sum = sum.replace("%90", "float(1.0)");
    let text = GOOD.replace(at, &format!("{sum}{at}"));
    assert_eq!(
        problems(Lang::Spirv, &text),
        ["function main: add works on the elements of a matrix"]
    );
    let text = GOOD.replace(
        at,
        &format!(
            "  %91 = make %3, %3 : float3[2]\n  %92 = select true, %91, %91 : float3[2]\n{at}"
        ),
    );
    assert_eq!(
        problems(Lang::Spirv, &text),
        ["function main: select chooses between large values"]
    );
}

#[test]
fn functions_are_reached_and_do_not_call_themselves() {
    let f = |body: &str| format!("fn f() -> void {{ {body} return }}\n");
    finds("no entry point", "fn main", &(f("") + "fn main"));
    let called = GOOD.replace("  store @color", "  call f()\n  store @color");
    let found = |body| {
        problems(
            Lang::Spirv,
            &called.replace("fn main", &(f(body) + "fn main")),
        )
    };
    assert_eq!(found(""), Vec::<String>::new());
    assert_eq!(found("call f()"), ["calls: some function calls itself"]);
    let late = called.replace("entry fragment", &(f("") + "entry fragment"));
    assert_eq!(
        problems(Lang::Spirv, &late),
        ["calls: a function comes before one that it calls"]
    );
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

#[test]
fn metal_finds_resources_by_the_way_into_their_block() {
    let good = r#"
struct Lights [metal size 208 align 16] { count: uint @0 }
param @lights: block<$Lights, metal> in handle bind(buffer 0 2)
param @lights.maps: tex<2d, float4>[2 by 8][3 by 64] in handle bind(buffer 0 2) bind(buffer 1 16)
fn main(%0/i: uint io(I 0 loc 0 flat)) -> float4 sys(SV_Target 0 loc 0) {
  %1 = elem_ptr @lights.maps, %0 : ptr<handle, tex<2d, float4>[2 by 8]>
  %2 = elem_ptr %1, uint(1) : ptr<handle, tex<2d, float4>>
  %3 = load %2 : tex<2d, float4>
  %4 = tex_load %3, zero<int2>, int(0) : float4
  return %4
}
entry fragment "main" main
"#;
    assert_eq!(problems(Lang::Metal, good), Vec::<String>::new());
    for (old, new, what) in [
        ("bind(buffer 1 16)", "bind(buffer 2 16)", "has a gap"),
        ("[2 by 8]", "[2]", "has no stride"),
        (
            "bind(buffer 0 2) bind(buffer 1 16)",
            "bind(buffer 0 2)",
            "neither a resource nor an array of resources",
        ),
    ] {
        let found = problems(Lang::Metal, &good.replace(old, new));
        assert!(found.iter().any(|f| f.contains(what)), "{found:?}");
    }
}

/// Every other target divides a group in one way for all of its versions, and an emitter would drop the word without a sound.
#[test]
fn only_direct3d_leaves_the_fours_to_the_shader_model() {
    let of = |stage: &str| {
        format!("fn main() -> void {{ return }}\nentry {stage} setup(fours by_model)")
    };
    let compute = of("compute \"main\" main threads 4 4 1");
    for lang in Lang::ALL {
        let is_wrong = !problems(lang, &compute).is_empty();
        assert_eq!(is_wrong, !lang.is_d3d(), "{lang:?}");
    }
    assert_eq!(
        problems(Lang::Dxil, &of("fragment \"main\" main")),
        ["entry point main: no shader model decides which threads form a quad"]
    );
}
