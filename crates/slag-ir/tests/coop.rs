//! Cooperative vectors and matrices, and tensors, in the text form and in the verifiers.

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

const MATRICES: &str = r#"
param @bytes: bytes<rw> in handle bind(descriptor 0 0)
shared @shared: float[64] in shared
fn larger(%0/x: float, %1/y: float) -> float {
  %2 = max %0, %1 : float
  return %2
}
fn scaled(%0/row: uint, %1/column: uint, %2/x: float, %3/y: float, %4/by: float) -> float {
  %5 = mul %3, %4 : float
  %6 = add %2, %5 : float
  return %6
}
fn decoded(%0/block: ptr<device, uint>, %1/at: uint[2], %2/inside: uint[2]) -> float {
  %3 = load %0 : uint
  %4 = cast %3 : float
  return %4
}
fn main(%0/i: uint) -> float {
  %1 = load @bytes : bytes<rw>
  %2 = coop_mat_load %1, uint(0), uint(16), int(0) : coopmat<float, 4, 6, left, subgroup>
  %3 = coop_mat_load.align16.device @shared, uint(0), uint(8), int(1) : coopmat<half, 6, 4, right, subgroup>
  %4 = splat float(1.0) : coopmat<float, 4, 4, sum, subgroup>
  %5 = coop_mat_mul_add %2, %3, %4 : coopmat<float, 4, 4, sum, subgroup>
  %6 = coop_mat_mul_add.saturating %2, %3, %5 : coopmat<int, 4, 4, sum, subgroup>
  %7 = cast %6 : coopmat<float, 4, 4, sum, subgroup>
  %8 = coop_mat_transpose %7 : coopmat<float, 4, 4, right, subgroup>
  %9 = coop_mat_length %8 : uint
  %10 = coop_mat_reduce larger(%5, uint(1)) : coopmat<float, 4, 1, sum, subgroup>
  %11 = coop_mat_map scaled(%5, %7, float(2.0)) : coopmat<float, 4, 4, sum, subgroup>
  %12 = tensor_new : tensor_layout<2, repeat>
  %13 = tensor_set.dimension %12, uint(8), uint(8) : tensor_layout<2, repeat>
  %14 = tensor_new : tensor_view<2, 1, 0, sized>
  %15 = tensor_set.clip %14, uint(0), uint(2), uint(0), uint(2) : tensor_view<2, 1, 0, sized>
  %16 = tensor_load %1, uint(0), %11, %13 : coopmat<float, 4, 4, sum, subgroup>
  %17 = tensor_decode decoded(%1, uint(0), %16, %13, %15) : coopmat<float, 4, 4, sum, subgroup>
  tensor_store %1, uint(0), %17, %13, %15
  coop_mat_store.align16 %1, uint(64), uint(16), int(0), %17
  %18 = elem %17, %0 : float
  return %18
}
"#;

fn read<P: Expanded>(text: &str) -> (Module<P>, Names) {
    let mut names = Names::new();
    (parse(text, &mut names).unwrap(), names)
}

#[test]
fn printing_and_reading_agree() {
    for program in [PROGRAM, MATRICES] {
        let (m, names) = read::<Mono>(program);
        assert_eq!(print(&m, &names).trim(), program.trim());
        let problems = verify(&m, &names);
        assert!(problems.is_empty(), "{problems:#?}");
    }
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

#[test]
fn the_verifier_finds_wrong_matrices() {
    for (old, new, what) in [
        (
            "%8 = coop_mat_transpose %7",
            "%8 = coop_mat_transpose %2",
            "coop_mat_transpose",
        ),
        // The columns of the first factor are the rows of the second one, and all belong to the same threads.
        (
            "4, 6, left, subgroup",
            "4, 5, left, subgroup",
            "coop_mat_mul_add",
        ),
        (
            "4, 6, left, subgroup",
            "4, 6, left, workgroup",
            "coop_mat_mul_add",
        ),
        ("reduce larger", "reduce scaled", "coop_mat_reduce"),
        ("map scaled", "map larger", "coop_mat_map"),
        (
            "map scaled(%5, %7, float(2.0)",
            "map scaled(%5, %7, int(2)",
            "coop_mat_map",
        ),
        (
            "coop_mat_store.align16 %1",
            "coop_mat_store.align16 %0",
            "coop_mat_store",
        ),
        (
            "clip %14, uint(0), uint(2),",
            "clip %14, uint(0),",
            "tensor_set",
        ),
        (
            "dimension %12, uint(8)",
            "dimension %12, float(8)",
            "tensor_set",
        ),
        (
            "tensor_load %1, uint(0), %11, %13",
            "tensor_load %1, uint(0), %11, %15",
            "tensor_load",
        ),
        ("decode decoded", "decode larger", "tensor_decode"),
        (
            "tensor_store %1, uint(0), %17, %13, %15",
            "tensor_store %1, uint(0), %17",
            "tensor_store",
        ),
    ] {
        assert!(MATRICES.contains(old), "{old}");
        let (m, names) = read::<Mono>(&MATRICES.replace(old, new));
        let found = verify(&m, &names);
        let is_about = |p: &slag_base::Text| p.contains(&format!("wrong operands: {what} "));
        assert!(found.iter().any(is_about), "{new}: {found:#?}");
    }
    for order in ["2, 1, 1", "2, 0, 2"] {
        let text = MATRICES.replace("tensor_view<2, 1, 0", &format!("tensor_view<{order}"));
        let (m, names) = read::<Mono>(&text);
        assert!(!verify(&m, &names).is_empty(), "{order}");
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
    let ty = "coopmat<float, 8, 8, sum, subgroup>";
    assert_eq!(problems(Lang::Spirv, "mul", ty), none);
    assert!(!problems(Lang::Metal, "add", ty).is_empty());
    assert!(!problems(Lang::Spirv, "pow", ty).is_empty());
    assert!(!problems(Lang::Metal, "div", ty).is_empty());
    assert!(!problems(Lang::Hlsl, "add", ty).is_empty());
    assert!(!problems(Lang::Glsl, "add", ty).is_empty());
}
