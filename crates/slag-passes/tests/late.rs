//! Arrays whose length the host decides, and the places where a target has them.

mod common;

use common::*;
use slag_base::Diags;
use slag_ir::*;
use slag_passes::late;

/// What the pass reports for a module, by its number and its words.
fn said(lang: Lang, text: &str) -> String {
    let (m, names) = read(text);
    let mut diags = Diags::new();
    let done = late::check(&m, &Platform::new(lang), &names, &mut diags);
    assert_eq!(done.is_none(), diags.errors() != 0);
    diags
        .iter()
        .map(|d| format!("{} {}\n", d.code, d.message))
        .collect()
}

const COUNT: &str = "spec 1 @count: int in private = int(4)\n";
const SHARED: &str = "shared @sums: float[calc<int>{load @count}] in shared
fn main(%0/i: uint) -> float {
  %1 = elem_ptr @sums, %0 : ptr<shared, float>
  %2 = load %1 : float
  return %2
}
entry compute \"main\" main threads 1 1 1";

#[test]
fn a_groupshared_variable_can_be_such_an_array_in_wgsl() {
    let shared = format!("{COUNT}{SHARED}")
        .replace("main(%0/i: uint)", "main(%0/i: uint sys(SV_GroupIndex 0))");
    for lang in [Lang::Spirv, Lang::Glsl, Lang::Wgsl, Lang::Interp] {
        assert_eq!(said(lang, &shared), "");
    }
    for lang in [Lang::Metal, Lang::Hlsl, Lang::Dxil] {
        let said = said(lang, &shared);
        assert!(
            said.starts_with("S0506 'sums' is or has an array"),
            "{said}"
        );
    }
    let nested = shared.replace(
        "float[calc<int>{load @count}]",
        "float[calc<int>{load @count}][calc<int>{load @count}]",
    );
    let nested = nested.replace(
        "ptr<shared, float>",
        "ptr<shared, float[calc<int>{load @count}]>",
    );
    let nested = nested.replace(
        "%2 = load %1 : float",
        "%3 = elem_ptr %1, %0 : ptr<shared, float>\n  %2 = load %3 : float",
    );
    assert_eq!(said(Lang::Spirv, &nested), "");
    assert!(said(Lang::Wgsl, &nested).starts_with("S0506 'sums'"));
}

/// The distance between two elements would depend on the length, and nothing can say that.
#[test]
fn nothing_is_behind_such_an_array() {
    let buffer = |kind: &str| {
        format!(
            "struct Item {{ n: int, all: float[calc<int>{{load @count}}] }}
{COUNT}param @items: {kind} in handle"
        )
    };
    assert_eq!(said(Lang::Spirv, &buffer("cbuffer<$Item, target>")), "");
    let said = said(Lang::Spirv, &buffer("structured<$Item, ro, target>"));
    assert!(
        said.starts_with("S0001 slag does not support elements of 'items'"),
        "{said}"
    );
}
