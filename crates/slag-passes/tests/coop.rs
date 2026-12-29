//! Cooperative vectors: what stays whole on a target, and what becomes an array.

mod common;

use common::*;
use slag_base::Diags;
use slag_ir::*;
use slag_passes::*;

/// The module after its types and its accesses to memory are those of the target.
fn check(lang: Lang, text: &str, expected: &str) {
    check_for(&Platform::new(lang), text, expected);
}

fn check_for(platform: &Platform, text: &str, expected: &str) {
    let (mut m, names) = read(text);
    values::legalize_types(&mut m, platform);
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

/// Long vectors came with shader model 6.9.
#[test]
fn an_old_version_of_hlsl_has_arrays_as_well() {
    let text = "
fn main(%0/x: coopvec<float, 2>) -> coopvec<float, 2> {
  %1 = add %0, %0 : coopvec<float, 2>
  return %1
}
";
    let hlsl = |minor| Platform {
        version: (6, minor),
        ..Platform::new(Lang::Hlsl)
    };
    check_for(&hlsl(9), text, text);
    check_for(
        &hlsl(8),
        text,
        r#"
        fn main(%0/x: float[2]) -> float[2] {
          %1 = elem %0, uint(0) : float
          %2 = elem %0, uint(0) : float
          %3 = add %1, %2 : float
          %4 = elem %0, uint(1) : float
          %5 = elem %0, uint(1) : float
          %6 = add %4, %5 : float
          %7 = make %3, %6 : float[2]
          return %7
        }
        "#,
    );
}

/// The module after all passes, or what they report about it.
fn legal(platform: &Platform, text: &str) -> String {
    let (mut m, mut names) = read(text);
    let mut diags = Diags::new();
    let layouts = slag_layout::assign(&mut m, platform, &names, &mut diags);
    let wishes = &Wishes::NONE;
    match legalize(
        m,
        &layouts,
        platform,
        wishes,
        &mut Room::unlimited(),
        &mut names,
        &mut diags,
    ) {
        Some(m) => print(&m, &names).to_string(),
        None => {
            let all = diags.iter().map(|d| format!("{}: {}\n", d.code, d.message));
            all.collect()
        }
    }
}

/// A buffer that takes vectors as a whole needs them as well.
#[test]
fn an_old_version_of_hlsl_moves_arrays_by_their_numbers() {
    let text = "
param @b: bytes<rw> in handle
fn main() -> void {
  %0 = load @b : bytes<rw>
  %1 = byte_load %0, uint(0) : coopvec<float, 2>
  byte_store %0, uint(16), %1
  return
}
entry compute \"main\" main threads 1 1 1
";
    let of = |minor| {
        let platform = Platform {
            version: (6, minor),
            ..Platform::new(Lang::Hlsl)
        };
        let text = legal(&platform, text);
        let loads = text.lines().filter(|l| l.contains("byte_load"));
        loads
            .map(|l| l.rsplit(" : ").next().unwrap().to_owned())
            .collect::<Vec<_>>()
    };
    assert_eq!(of(9), ["coopvec<float, 2>"]);
    assert_eq!(of(8), ["float", "float"]);
}

/// A program that moves a matrix of `scalar` from a place to a buffer.
fn moved(declared: &str, place: &str, scalar: &str, at: &str) -> String {
    let matrix = format!("coopmat<{scalar}, 4, 4, sum, subgroup>");
    format!(
        "{declared}
param @n: uint in uniform
param @b: bytes<rw> in handle
fn main() -> void {{
  %0 = load @n : uint
  {place}
  %2 = coop_mat_load %1, {at}, uint(0) : {matrix}
  %3 = load @b : bytes<rw>
  coop_mat_store %3, uint(0), uint(4), uint(0), %2
  return
}}
entry compute \"main\" main threads 4 1 1
"
    )
}

/// Everybody else counts what the array holds.
#[test]
fn direct3d_counts_the_numbers_of_a_matrix_in_a_shared_array() {
    let of = |lang, held: &str, scalar: &str, at: &str| {
        let declared = format!("shared @list: {held}[64] in shared");
        let place = format!("%1 = elem_ptr @list, uint(0) : ptr<shared, {held}>");
        let platform = Platform {
            version: if lang == Lang::Spirv { (1, 6) } else { (6, 10) },
            ..Platform::new(lang)
        };
        let text = legal(&platform, &moved(&declared, &place, scalar, at));
        let known = text.lines().find(|l| l.contains("coop_mat_load"));
        let known = known.unwrap_or_else(|| panic!("{text}"));
        let args = known.split("coop_mat_load").nth(1).unwrap();
        let args: Vec<_> = args.split(", ").skip(1).take(2).collect();
        let made = |v: &str| {
            let line = text.lines().find(|l| l.contains(&format!("{v} = ")));
            let made = line.map_or(v, |l| l.split(" = ").nth(1).unwrap());
            // The numbers of the values say nothing.
            let mut parts = made.split('%');
            let first = parts.next().unwrap().to_owned();
            parts.fold(first, |all, p| {
                all + "%" + p.trim_start_matches(char::is_numeric)
            })
        };
        args.into_iter().map(made).collect::<Vec<_>>().join(" ")
    };
    let known = "uint(4), uint(8)";
    for lang in [Lang::Hlsl, Lang::Dxil] {
        assert_eq!(of(lang, "half", "half", known), "uint(4) uint(8)");
        assert_eq!(of(lang, "uint", "half", known), "uint(8) uint(16)");
        assert_eq!(of(lang, "uint2", "half", known), "uint(16) uint(32)");
        assert_eq!(of(lang, "uint16_t", "float", known), "uint(2) uint(4)");
        let late = "%0, uint(8)";
        assert_eq!(
            of(lang, "uint", "half", late),
            "mul %, uint(2) : uint uint(16)"
        );
        assert_eq!(
            of(lang, "uint16_t", "uint", late),
            "div %, uint(2) : uint uint(4)"
        );
    }
    assert_eq!(of(Lang::Spirv, "uint", "half", known), "uint(4) uint(8)");
}

/// The core library offers most of these places only for other targets, but a host can leave out what it asks for.
#[test]
fn direct3d_has_matrices_only_in_some_places() {
    let of = |declared: &str, place: &str, scalar: &str, at: &str| {
        let platform = Platform {
            version: (6, 10),
            ..Platform::new(Lang::Dxil)
        };
        legal(&platform, &moved(declared, place, scalar, at))
    };
    let at = "uint(0), uint(4)";
    let elsewhere = "E55204: Direct3D has cooperative matrices only in byte-address buffers and in 'groupshared' arrays of numbers\n";
    let list = "%1 = load @list : structured<half, ro>";
    let found = of(
        "param @list: structured<half, ro> in handle",
        list,
        "half",
        at,
    );
    assert_eq!(found, elsewhere);
    let first = |held: &str| format!("%1 = elem_ptr @list, uint(0) : ptr<shared, {held}>");
    for (types, held) in [
        ("struct Two { a: half, b: half }\n", "$Two"),
        ("", "half3"),
        ("", "bool"),
    ] {
        let declared = format!("{types}shared @list: {held}[64] in shared");
        assert_eq!(of(&declared, &first(held), "half", at), elsewhere, "{held}");
    }
    let floats = "shared @list: float[64] in shared";
    assert_eq!(
        of(floats, &first("float"), "uint", at),
        "E55204: Direct3D cannot move a cooperative matrix of 'uint' to or from a 'groupshared' array of 'float'\n"
    );
    let halves = "shared @list: half[64] in shared";
    let place = first("half");
    assert_eq!(
        of(halves, &place, "half", "uint(1), uint(4)"),
        "E55204: a cooperative matrix cannot begin at byte 2 in Direct3D, which is no multiple of 4\n"
    );
    assert_eq!(
        of(halves, &place, "half", "uint(0), uint(5)"),
        "E55204: the lines of a cooperative matrix cannot be 10 bytes apart in Direct3D, which is no multiple of 4\n"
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
    assert_eq!(reports(&Platform::new(Lang::Metal), &text), ["E55204"]);
}
