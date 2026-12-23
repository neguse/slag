//! Cooperative vectors in the text form and in the verifiers.

use slag_base::Names;
use slag_ir::*;

const PROGRAM: &str = r#"
param @bytes: bytes<rw> in handle bind(descriptor 0 0)
param @list: structured<float, rw, std430> in handle bind(descriptor 0 1)
shared @shared: float[64] in shared
static @table: coopvec<int, 3> in private = const<coopvec<int, 3>>{int(1), int(2), int(3)}
fn main(%0/x: coopvec<float, 8>, %1/i: uint, %2/p: ptr<device, half>) -> float {
  %3 = load @bytes : bytes<rw>
  %4 = load @list : structured<float, rw, std430>
  %5 = coop_load %3, int(16) : coopvec<float, 8>
  %6 = coop_load.align32.device %2, int(0) : coopvec<half, 8>
  %7 = coop_mul %5, int(3), %3, int(0), int(2), uint(8), int(0), false, uint(32) : coopvec<float, 4>
  %8 = coop_mul %5, int(3), %3, int(0), int(2), uint(8), int(0), false, uint(32), %3, int(128), int(2) : coopvec<float, 4>
  %9 = add %7, %8 : coopvec<float, 4>
  %10 = cast %6 : coopvec<float, 8>
  %11 = add %10, %0 : coopvec<float, 8>
  coop_store @shared, int(32), %11
  coop_store %4, int(0), %9
  coop_outer_product %3, int(0), %9, %5, int(3), int(3), uint(0)
  coop_reduce_sum %3, int(64), %9
  %12 = elem %11, %1 : float
  return %12
}
"#;

fn read<P: Expanded>(text: &str) -> (Module<P>, Names) {
    let mut names = Names::new();
    (parse(text, &mut names).unwrap(), names)
}

#[test]
fn printing_and_reading_agree() {
    let (m, names) = read::<Mono>(PROGRAM);
    assert_eq!(print(&m, &names).trim(), PROGRAM.trim());
    let problems = verify(&m, &names);
    assert!(problems.is_empty(), "{problems:#?}");
}

#[test]
fn the_verifier_finds_wrong_operands() {
    for (old, new, what) in [
        (
            "coop_load %3, int(16)",
            "coop_load %1, int(16)",
            "coop_load",
        ),
        ("coop_store %4", "coop_store @bytes", "coop_store"),
        (
            "coop_mul %5, int(3), %3",
            "coop_mul %1, int(3), %3",
            "coop_mul",
        ),
        (", %3, int(128), int(2) :", ", %3, int(128) :", "coop_mul"),
        (
            "coop_outer_product %3, int(0), %9",
            "coop_outer_product %3, int(0), %1",
            "coop_outer_product",
        ),
        (
            "coop_reduce_sum %3",
            "coop_reduce_sum %1",
            "coop_reduce_sum",
        ),
        ("add %7, %8", "add %7, %5", "add"),
        (
            "cast %6 : coopvec<float, 8>",
            "cast %6 : coopvec<float, 7>",
            "cast",
        ),
    ] {
        assert!(PROGRAM.contains(old), "{old}");
        let (m, names) = read::<Mono>(&PROGRAM.replace(old, new));
        let found = verify(&m, &names);
        let is_about = |p: &slag_base::Text| p.contains(&format!("wrong operands: {what} "));
        assert!(found.iter().any(is_about), "{new}: {found:#?}");
    }
}

/// Emitters have no words for the other instructions on such a vector as a whole.
#[test]
fn a_target_computes_with_whole_vectors_only_what_it_can() {
    let problems = |lang, op: &str, ty: &str| {
        let text = format!(
            "fn main() -> void {{\n %0 = splat float(1.0) : {ty}\n %1 = {op} %0, %0 : {ty}\n return\n}}\nentry compute \"main\" main threads 1 1 1\n"
        );
        let (m, names) = read::<Target>(&text);
        let found = verify_target(&m, &Platform::new(lang), &names);
        found.iter().map(|t| t.to_string()).collect::<Vec<_>>()
    };
    let none: [&str; 0] = [];
    let ty = "coopvec<float, 6>";
    assert_eq!(problems(Lang::Spirv, "add", ty), none);
    assert_eq!(problems(Lang::Hlsl, "pow", ty), none);
    assert!(!problems(Lang::Spirv, "pow", ty).is_empty());
    assert!(!problems(Lang::Metal, "add", ty).is_empty());
}
