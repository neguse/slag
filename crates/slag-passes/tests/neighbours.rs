//! What entry points ask for because their threads look at each other.

use crate::common::*;
use slag_base::Diags;
use slag_ir::*;
use slag_passes::*;

/// The lines about the entry points, or the codes of the diagnostics.
fn asked(entries: &str, lang: Lang) -> String {
    let text = format!(
        r#"
spec 3 @eight: uint = uint(8)
spec 4 @three: uint = uint(3)
spec 5 @twice: uint = calc<uint>{{mul calc<uint>{{load @three}}, uint(2)}}
fn slope(%0: float) -> float {{
  %1 = ddx %0 : float
  return %1
}}
fn vote(%0: bool) -> bool {{
  %1 = wave.quad_any %0 : bool
  return %1
}}
fn slopes() -> void {{
  %0 = call slope(float(1.0)) : float
  return
}}
fn votes() -> void {{
  %0 = call vote(true) : bool
  return
}}
fn reads() -> void {{
  %0 = wave.quad_read_y float(1.0) : float
  return
}}
fn nothing() -> void {{
  return
}}
{entries}
"#
    );
    let (mut m, names) = read(&text);
    let mut diags = Diags::new();
    let order = calls::callees_first(&m, &names, &mut diags).unwrap();
    neighbours::ask(&mut m, &order, &Platform::new(lang), &mut diags);
    let codes: Vec<String> = diags.iter().map(|d| d.code.to_string()).collect();
    if !codes.is_empty() {
        return codes.join(" ");
    }
    let text = print(&m, &names).to_string();
    let lines = text.lines().filter(|l| l.starts_with("entry "));
    lines.collect::<Vec<_>>().join("\n")
}

#[test]
fn a_group_is_divided_when_its_threads_are_compared() {
    let lines = |entries: [(&str, &str); 4]| {
        entries
            .map(|(line, end)| format!("entry compute \"x\" {line}{end}"))
            .join("\n")
    };
    let entries = [
        ("slopes threads 8 8 1", " setup(fours quads)"),
        ("slopes threads 8 1 1", " setup(fours rows)"),
        ("nothing threads 8 8 1", ""),
        ("votes threads 8 8 1", ""),
    ];
    let given = lines(entries.map(|(line, _)| (line, "")));
    assert_eq!(asked(&given, Lang::Dxil), lines(entries));
    // HLSL has no word for it.
    assert_eq!(asked(&given, Lang::Hlsl), given);
}

/// The order does not wait for the host, and the default value has to fit it.
#[test]
fn a_group_whose_size_the_host_sets_has_quads() {
    let given = "entry compute \"x\" slopes threads 8 @eight 1";
    let wanted = format!("{given} setup(fours quads)");
    assert_eq!(asked(given, Lang::Spirv), wanted);
    let odd = "entry compute \"x\" slopes threads @three 8 1";
    assert_eq!(asked(odd, Lang::Spirv), "E31210");
    let open = "entry compute \"x\" nothing threads @twice 8 1 setup(fours quads)";
    assert_eq!(asked(open, Lang::Spirv), open);
}

#[test]
fn a_condition_of_a_quad_asks_for_defined_derivatives() {
    let given = "entry fragment \"x\" votes\nentry fragment \"y\" slopes";
    let wanted =
        "entry fragment \"x\" votes setup(quad_slopes, reconverges)\nentry fragment \"y\" slopes";
    assert_eq!(asked(given, Lang::Spirv), wanted);
    assert_eq!(asked(given, Lang::Glsl), wanted);
    assert_eq!(asked(given, Lang::Metal), given);
}

#[test]
fn groups_that_cannot_be_divided_are_mistakes() {
    let of = |rest: &str, lang| asked(&format!("entry compute \"x\" {rest}"), lang);
    for lang in [Lang::Spirv, Lang::Glsl] {
        assert_eq!(of("slopes threads 3 2 1", lang), "E31210");
        assert_eq!(of("slopes threads 6 1 1", lang), "E31211");
        assert_eq!(
            of("nothing threads 1 3 1 setup(fours rows)", lang),
            "E31211"
        );
    }
    assert_eq!(
        of("slopes threads 3 1 1", Lang::Metal),
        "entry compute \"x\" slopes threads 3 1 1"
    );
}

/// Direct3D would read from other threads than the program says.
#[test]
fn direct3d_divides_a_group_by_its_shape() {
    for lang in [Lang::Hlsl, Lang::Dxil] {
        let of = |rest: &str| asked(&format!("entry compute \"x\" {rest}"), lang);
        for main in ["slopes", "votes", "reads"] {
            let rows = format!("{main} threads 8 8 1 setup(fours rows)");
            assert_eq!(of(&rows), "E55204", "{main}");
            for fits in ["8 8 1 setup(fours quads)", "8 1 1 setup(fours rows)"] {
                let given = format!("{main} threads {fits}");
                assert_eq!(of(&given), format!("entry compute \"x\" {given}"));
            }
        }
        // Nobody would notice.
        let rows = "nothing threads 8 8 1 setup(fours rows)";
        assert_eq!(of(rows), format!("entry compute \"x\" {rows}"));
    }
}

#[test]
fn metal_divides_a_group_into_rows() {
    let of = |rest: &str| asked(&format!("entry compute \"x\" {rest}"), Lang::Metal);
    assert_eq!(of("reads threads 8 8 1 setup(fours quads)"), "E55204");
    for fits in [
        "reads threads 8 8 1 setup(fours rows)",
        "nothing threads 8 8 1 setup(fours quads)",
    ] {
        assert_eq!(of(fits), format!("entry compute \"x\" {fits}"));
    }
}

#[test]
fn wgsl_promises_no_division() {
    let of = |rest: &str| asked(&format!("entry compute \"x\" {rest}"), Lang::Wgsl);
    for fours in ["rows", "quads"] {
        let named = format!("threads 8 8 1 setup(fours {fours})");
        assert_eq!(of(&format!("reads {named}")), "E55204");
        let unused = format!("nothing {named}");
        assert_eq!(of(&unused), format!("entry compute \"x\" {unused}"));
    }
    let any = "reads threads 8 8 1";
    assert_eq!(of(any), format!("entry compute \"x\" {any}"));
}
