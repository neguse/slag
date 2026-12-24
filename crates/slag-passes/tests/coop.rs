//! Cooperative vectors: what stays whole on a target, and what becomes an array.

mod common;

use common::*;
use slag_base::Diags;
use slag_ir::*;
use slag_passes::*;

/// The module after its types and its accesses to memory are those of the target.
fn check(lang: Lang, text: &str, expected: &str) {
    let (mut m, names) = read(text);
    let platform = Platform::new(lang);
    values::legalize_types(&mut m, &platform);
    let (mut t, funcs) = split(&mut m);
    for (_, f) in funcs.iter_mut() {
        clean(&mut f.body, &mut t);
    }
    let order = calls::callees_first(&m, &names, &mut Diags::new()).unwrap();
    let m: Module<Mono> = compact::compact(&m, &order);
    let problems = verify(&m, &names);
    let text = print(&m, &names).to_string();
    assert!(problems.is_empty(), "{problems:#?}\n{text}");
    expect(&text, expected);
}

const MATH: &str = r#"
fn main(%0/x: coopvec<float, 3>, %1/y: coopvec<float, 3>, %2/i: uint) -> float {
  %3 = add %0, %1 : coopvec<float, 3>
  %4 = pow %3, %1 : coopvec<float, 3>
  %5 = elem %4, %2 : float
  return %5
}
"#;

#[test]
fn a_target_without_such_vectors_has_arrays() {
    check(
        Lang::Metal,
        MATH,
        r#"
        fn main(%0/x: float[3], %1/y: float[3], %2/i: uint) -> float {
          %3 = elem %0, uint(0) : float
          %4 = elem %1, uint(0) : float
          %5 = add %3, %4 : float
          %6 = elem %0, uint(1) : float
          %7 = elem %1, uint(1) : float
          %8 = add %6, %7 : float
          %9 = elem %0, uint(2) : float
          %10 = elem %1, uint(2) : float
          %11 = add %9, %10 : float
          %12 = elem %1, uint(0) : float
          %13 = pow %5, %12 : float
          %14 = elem %1, uint(1) : float
          %15 = pow %8, %14 : float
          %16 = elem %1, uint(2) : float
          %17 = pow %11, %16 : float
          %18 = make %13, %15, %17 : float[3]
          %19 = elem %18, %2 : float
          return %19
        }
        "#,
    );
}

#[test]
fn an_instruction_that_spirv_lacks_is_done_for_each_element() {
    check(
        Lang::Spirv,
        MATH,
        r#"
        fn main(%0/x: coopvec<float, 3>, %1/y: coopvec<float, 3>, %2/i: uint) -> float {
          %3 = add %0, %1 : coopvec<float, 3>
          %4 = elem %3, uint(0) : float
          %5 = elem %1, uint(0) : float
          %6 = pow %4, %5 : float
          %7 = elem %3, uint(1) : float
          %8 = elem %1, uint(1) : float
          %9 = pow %7, %8 : float
          %10 = elem %3, uint(2) : float
          %11 = elem %1, uint(2) : float
          %12 = pow %10, %11 : float
          %13 = make %6, %9, %12 : coopvec<float, 3>
          %14 = elem %13, %2 : float
          return %14
        }
        "#,
    );
}

/// HLSL has no instruction for the memory of a group, and no index into the vector may come from a variable.
#[test]
fn shared_memory_is_moved_by_elements() {
    let text = r#"
shared @list: half[64] in shared
fn main(%0/at: int, %1/x: coopvec<half, 2>) -> coopvec<half, 2> {
  coop_store @list, %0, %1
  %2 = coop_load @list, int(8) : coopvec<half, 2>
  return %2
}
"#;
    check(
        Lang::Hlsl,
        text,
        r#"
        shared @list: half[64] in shared
        fn main(%0/at: int, %1/x: coopvec<half, 2>) -> coopvec<half, 2> {
          %2 = cast %0 : uint
          %3 = div %2, uint(2) : uint
          %4 = elem_ptr @list, %3 : ptr<shared, half>
          %5 = elem %1, uint(0) : half
          store %4, %5
          %6 = add %3, uint(1) : uint
          %7 = elem_ptr @list, %6 : ptr<shared, half>
          %8 = elem %1, uint(1) : half
          store %7, %8
          %9 = elem_ptr @list, uint(4) : ptr<shared, half>
          %10 = load %9 : half
          %11 = elem_ptr @list, uint(5) : ptr<shared, half>
          %12 = load %11 : half
          %13 = make %10, %12 : coopvec<half, 2>
          return %13
        }
        "#,
    );
    check(Lang::Spirv, text, text);
}

#[test]
fn accesses_to_coherent_buffers_say_so() {
    let (mut m, names) = read(
        r#"
param @seen: bytes<rw> in handle bind(descriptor 0 0) coherent
fn main(%0/x: coopvec<float, 4>) -> coopvec<float, 4> {
  %1 = load @seen : bytes<rw>
  coop_store %1, int(0), %0
  %2 = coop_load %1, int(16) : coopvec<float, 4>
  return %2
}
"#,
    );
    let mut diags = Diags::new();
    coherence::mark(&mut m, &Platform::new(Lang::Spirv), &mut diags);
    let text = print(&m, &names);
    assert!(text.contains("coop_store!1 %1"), "{text}");
    assert!(text.contains("coop_load!1 %1"), "{text}");
}

/// What a language that has cooperative matrices reports about a module.
fn reports(platform: &Platform, text: &str) -> Vec<String> {
    let (m, names) = read(text);
    let mut diags = Diags::new();
    let order = calls::callees_first(&m, &names, &mut diags).unwrap();
    matrices::check(&m, &order, platform, &mut diags);
    let code = |d: &slag_base::Diag| d.code.to_string();
    diags.iter().map(code).collect()
}

#[test]
fn matrices_that_a_target_cannot_have_are_reported() {
    let module = |ty: &str, x: &str| {
        format!("fn main(%0/i: uint) -> {ty} {{\n  %1 = splat {x} : {ty}\n  return %1\n}}\n")
    };
    let metal = Platform::new(Lang::Metal);
    let of = |platform: &Platform, ty: &str, x: &str| reports(platform, &module(ty, x)).join(" ");
    let one = "float(1.0)";
    assert_eq!(of(&metal, "coopmat<float, 8, 8, sum, subgroup>", one), "");
    let refused = [
        ("coopmat<float, 8, 4, sum, subgroup>", one),
        ("coopmat<int, 8, 8, sum, subgroup>", "int(1)"),
        ("coopmat<float, 8, 8, sum, workgroup>", one),
    ];
    for (ty, x) in refused {
        assert_eq!(of(&metal, ty, x), "E99999", "{ty}");
        assert_eq!(of(&Platform::new(Lang::Spirv), ty, x), "", "{ty}");
    }
}

#[test]
fn instructions_for_whole_matrices_that_a_target_lacks_are_reported() {
    let sum = "coopmat<float, 8, 8, sum, subgroup>";
    let text = format!(
        "fn main(%0/a: {sum}, %1/c: bool) -> {sum} {{\n  %2 = add %0, %0 : {sum}\n  %3 = select %1, %0, %2 : {sum}\n  return %3\n}}\n"
    );
    assert_eq!(reports(&Platform::new(Lang::Spirv), &text), [""; 0]);
    // The choice between two becomes a branch.
    assert_eq!(reports(&Platform::new(Lang::Metal), &text), ["S0001"]);
}
