//! What an emitter does with a module that breaks a promise of `slag_ir::target`.
//!
//! No pass gives it one, so a mistake in the compiler has to stop here, and must not become a wrong shader.

use crate::common::{LANGS, refusal};

/// The form that never arrives, the languages whose emitters stop at it by name, and the globals and the body of a compute shader with it.
const FORMS: &[(&str, &str, &str, &str)] = &[
    (
        "a system value that is no varying",
        "metal wgsl hlsl glsl spirv dxil",
        "",
        "%0 = system_value.SV_GroupIndex  : uint
         store @sink, %0",
    ),
    (
        "the size of the elements of a buffer",
        "metal wgsl hlsl glsl spirv dxil",
        "param @b: structured<float, rw, std430> in handle bind(descriptor 0 0) bind(u 0 0) bind(buffer 0 0)",
        "%0 = load @b : structured<float, rw, std430>
         %1 = buf_stride %0 : uint
         store @sink, %1",
    ),
    (
        "going on into the next region of a switch",
        "metal wgsl hlsl glsl spirv dxil",
        "",
        "%0 = load @sink : uint
         switch^1 %0 {
           case uint(1) { fallthrough }
           case default { break^1 }
         }",
    ),
    (
        "a description of a variable",
        "metal wgsl hlsl glsl",
        "",
        "%0 = shown \"x\" : uint
         tell %0, uint(1)",
    ),
    (
        "a function that calls itself",
        "metal wgsl hlsl glsl",
        "fn g() -> void {\ncall g()\nreturn\n}",
        "call g()",
    ),
    (
        "work on the elements of a matrix",
        "metal wgsl glsl spirv",
        "static @m: float2x3 in private",
        "%0 = load @m : float2x3
         %1 = add %0, %0 : float2x3
         store @m, %1",
    ),
    (
        "two results for each element of a matrix",
        "spirv",
        "static @m: float2x3 in private",
        "%0 = load @m : float2x3
         %1, %2 = modf %0 : float2x3, float2x3
         store @m, %1",
    ),
    (
        "a choice between large values",
        "metal wgsl hlsl glsl spirv",
        "static @a: uint[2] in private",
        "%0 = load @sink : uint
         %1 = lt %0, uint(1) : bool
         %2 = load @a : uint[2]
         %3 = select %1, %2, zero<uint[2]> : uint[2]
         store @a, %3",
    ),
    (
        "an element of a value that a variable chooses",
        "spirv",
        "static @a: uint[2] in private",
        "%0 = load @sink : uint
         %1 = load @a : uint[2]
         %2 = elem %1, %0 : uint
         store @sink, %2",
    ),
    (
        "another element of a value that a variable chooses",
        "spirv",
        "static @a: uint[2] in private",
        "%0 = load @sink : uint
         %1 = load @a : uint[2]
         %2 = with_elem %1, %0, %0 : uint[2]
         store @a, %2",
    ),
    (
        "a struct out of a raw buffer",
        "metal wgsl hlsl glsl spirv",
        "struct S { a: uint, b: float }
         static @s: $S in private
         param @b: bytes<ro> in handle bind(descriptor 0 0) bind(t 0 0) bind(buffer 0 0)",
        "%0 = load @b : bytes<ro>
         %1 = byte_load %0, uint(0) : $S
         store @s, %1",
    ),
    (
        "a struct for a raw buffer",
        "metal wgsl hlsl glsl spirv",
        "struct S { a: uint, b: float }
         static @s: $S in private
         param @b: bytes<rw> in handle bind(descriptor 0 0) bind(u 0 0) bind(buffer 0 0)",
        "%0 = load @b : bytes<rw>
         %1 = load @s : $S
         byte_store %0, uint(0), %1",
    ),
    (
        "a cooperative matrix that is turned",
        "metal",
        "static @t: coopmat<float, 8, 8, left, subgroup> in private",
        "%0 = load @t : coopmat<float, 8, 8, left, subgroup>
         %1 = coop_mat_transpose %0 : coopmat<float, 8, 8, left, subgroup>
         store @t, %1",
    ),
];

/// Entry points whose parameters or results have a form that never arrives.
const ENTRIES: &[(&str, &str, &str)] = &[
    (
        "a parameter where varyings are globals",
        "glsl",
        "fn f(%0/i: uint sys(SV_GroupIndex 0)) -> void {
           return
         }
         entry compute \"main_cs\" f threads 1 1 1",
    ),
    (
        "a result where varyings are globals",
        "glsl",
        "fn f() -> float4 sys(SV_Target 0) {
           return zero<float4>
         }
         entry fragment \"main_fs\" f",
    ),
    (
        "a field without a semantic",
        "metal wgsl",
        "struct In { a: float4 }
         fn f(%0/i: $In) -> float4 sys(SV_Target 0) {
           %1 = field.0 %0 : float4
           return %1
         }
         entry fragment \"main_fs\" f",
    ),
];

#[test]
fn a_form_that_never_arrives_stops_the_emitter() {
    let mut wrong = String::new();
    let mut check = |what: &str, langs: &str, source: &str| {
        for lang in LANGS {
            if !langs.split(' ').any(|l| l == lang.name()) {
                continue;
            }
            let said = refusal(source, lang);
            let is_told = said
                .as_ref()
                .is_err_and(|e| !e.is_empty() && e.lines().all(|l| l.starts_with("S0002")));
            if !is_told {
                wrong += &format!("{what} in {}: {said:?}\n", lang.name());
            }
        }
    };
    for (what, langs, globals, body) in FORMS {
        let source = format!(
            "static @sink: uint in private\n{globals}\nfn f() -> void {{\n{body}\nreturn\n}}\nentry compute \"main_cs\" f threads 1 1 1\n"
        );
        check(what, langs, &source);
    }
    for (what, langs, source) in ENTRIES {
        check(what, langs, source);
    }
    assert!(wrong.is_empty(), "{wrong}");
}
