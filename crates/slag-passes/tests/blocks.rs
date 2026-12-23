//! Blocks of GLSL that a shader changes, for targets that have only lists of elements.

mod common;

use common::*;
use slag_base::Diags;
use slag_ir::*;

fn replaced(lang: Lang, text: &str) -> Result<String, String> {
    let (mut m, names) = read(text);
    let mut diags = Diags::new();
    slag_passes::blocks::replace(&mut m, lang, &mut diags);
    match diags.iter().next() {
        Some(d) => Err(format!("{}: {}", d.code, d.message)),
        None => Ok(print(&m, &names).as_str().into()),
    }
}

#[test]
fn the_content_is_the_first_element() {
    let source = r#"
struct Totals { sum: float4, counts: int[4] }
param @totals: storage<$Totals, rw> in handle
fn main(%0/i: uint sys(SV_GroupIndex 0)) -> void {
  %1 = load @totals : storage<$Totals, rw>
  %2 = const_ptr %1 : ptr<storage, $Totals>
  %3 = field_ptr.1 %2 : ptr<storage, int[4]>
  %4 = elem_ptr %3, %0 : ptr<storage, int>
  %5 = load %4 : int
  return
}
entry compute "main" main threads 1 1 1
"#;
    let text = replaced(Lang::Wgsl, source).unwrap();
    for part in [
        "param @totals: structured<$Totals, rw, target> in handle",
        "%1 = load @totals : structured<$Totals, rw, target>",
        "%2 = buf_ptr %1, uint(0) : ptr<storage, $Totals>",
        "%3 = field_ptr.1 %2",
    ] {
        assert!(text.contains(part), "{part} is not in\n{text}");
    }
    assert!(
        replaced(Lang::Glsl, source)
            .unwrap()
            .contains("storage<$Totals")
    );
    // Only WGSL has a kind of buffer for what a shader reads that the host binds at the same place.
    let source = source.replace(", rw>", ">");
    let param = |lang: Lang| {
        let text = replaced(lang, &source).unwrap();
        let line = text.lines().find(|l| l.starts_with("param")).unwrap();
        String::from(line)
    };
    assert_eq!(
        param(Lang::Wgsl),
        "param @totals: structured<$Totals, ro, target> in handle"
    );
    assert_eq!(
        param(Lang::Metal),
        "param @totals: structured<$Totals, rw, target> in handle"
    );
}

#[test]
fn an_only_member_without_a_length_gives_the_elements() {
    let source = r#"
struct Numbers { list: float[] }
param @numbers: storage<$Numbers> in handle
fn main(%0/i: uint sys(SV_GroupIndex 0)) -> void {
  %1 = load @numbers : storage<$Numbers>
  %2 = const_ptr %1 : ptr<storage, $Numbers>
  %3 = field_ptr.0 %2 : ptr<storage, float[]>
  %4 = elem_ptr %3, %0 : ptr<storage, float>
  store %4, float(1.0)
  %5 = buf_len %1 : uint
  return
}
entry compute "main" main threads 1 1 1
"#;
    let text = replaced(Lang::Metal, source).unwrap();
    for part in [
        "param @numbers: structured<float, rw, target> in handle",
        "%2 = buf_ptr %1, %0 : ptr<storage, float>",
        "store %2, float(1.0)",
        "buf_len %1 : uint",
    ] {
        assert!(text.contains(part), "{part} is not in\n{text}");
    }
}

#[test]
fn members_before_such_an_array_have_no_place() {
    let source = r#"
struct Mixed { count: int, list: float[] }
param @mixed: storage<$Mixed> in handle
fn main() -> void {
  %1 = load @mixed : storage<$Mixed>
  %2 = const_ptr %1 : ptr<storage, $Mixed>
  %3 = field_ptr.0 %2 : ptr<storage, int>
  %4 = load %3 : int
  return
}
entry compute "main" main threads 1 1 1
"#;
    let mistake = replaced(Lang::Hlsl, source).unwrap_err();
    assert!(mistake.starts_with("E58002: "), "{mistake}");
}

/// Types that come after the blocks in the table must stay what they are.
#[test]
fn blocks_may_become_the_same_list() {
    let source = r#"
struct A { list: float[] }
struct B { list: float[] }
param @a: storage<$A> in handle
param @b: storage<$B>[2] in handle
param @c: structured<float, rw, target> in handle
fn main(%0/i: uint3 sys(SV_DispatchThreadID 0)) -> void {
  %1 = load @a : storage<$A>
  %2 = const_ptr %1 : ptr<storage, $A>
  %3 = field_ptr.0 %2 : ptr<storage, float[]>
  %4 = elem_ptr %3, uint(1) : ptr<storage, float>
  %5 = elem_ptr @b, uint(1) : ptr<handle, storage<$B>>
  %6 = load %5 : storage<$B>
  %7 = const_ptr %6 : ptr<storage, $B>
  %8 = field_ptr.0 %7 : ptr<storage, float[]>
  %9 = elem_ptr %8, uint(2) : ptr<storage, float>
  %10 = load %9 : float
  store %4, %10
  %11 = load @c : structured<float, rw, target>
  %12 = buf_ptr %11, uint(3) : ptr<storage, float>
  store %12, %10
  return
}
entry compute "main" main threads 1 1 1
"#;
    let text = replaced(Lang::Hlsl, source).unwrap();
    for part in [
        "param @a: structured<float, rw, target> in handle",
        "param @b: structured<float, rw, target>[2] in handle",
        "fn main(%0/i: uint3 sys(SV_DispatchThreadID 0))",
        "= buf_ptr %1, uint(1) : ptr<storage, float>",
        ": ptr<handle, structured<float, rw, target>>",
    ] {
        assert!(text.contains(part), "{part} is not in\n{text}");
    }
    assert!(!text.contains("storage<$"), "{text}");
}
