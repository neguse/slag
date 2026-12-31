//! What a module test cannot show: options, warnings, and names.

use crate::common::{accepts, assert_promised, print};
use slag_base::{Diags, Names, Sources, Text};
use slag_emit::text::{Options, emit};
use slag_ir::*;

const SOURCE: &str = "static @first: uint in private = uint(3)
static @total: uint in private
fn f() -> void {
  %0 = load @first : uint
  store @total, %0
  %1 = load @total : uint
  %2 = add %1, uint(1) : uint
  store @total, %2
  return
}
entry compute \"NAME\" f threads 1 1 1
";

/// Prints a module whose every instruction comes from the line of its number.
fn print_with_lines(lang: Lang) -> String {
    let mut names = Names::new();
    let mut m: Module<Target> = parse_ok(&SOURCE.replace("NAME", "cs"), &mut names);
    let mut sources = Sources::new();
    let file = sources.add_file("a\\b.slang", Text::from("\n".repeat(8).as_str()));
    let start = sources.start_of(file);
    let f = m.funcs.ids().next().unwrap();
    let body = &mut m.funcs[f].body;
    let ids: Vec<InstId> = body.insts.ids().collect();
    for (line, i) in ids.into_iter().enumerate() {
        body.insts[i].loc = start.offset(line);
    }
    let entries: Vec<EntryId> = m.entries.ids().collect();
    let options = Options {
        lines: Some(&sources),
        ..Options::default()
    };
    let mut diags = Diags::new();
    let platform = Platform::new(lang);
    assert_promised(&m, &names, &platform);
    let text = emit(
        &m,
        &platform,
        &entries,
        &options,
        &mut Room::unlimited(),
        &names,
        &mut diags,
    );
    text.expect("the module can be written").to_string()
}

#[test]
fn line_directives_name_the_source() {
    // Nothing is written for line 4, because the addition on it is a part of the statement on line 5.
    let line = |lang| -> Vec<String> {
        let text = print_with_lines(lang);
        accepts(
            lang,
            "lines",
            &SOURCE.replace("NAME", "cs"),
            text.as_bytes(),
        )
        .unwrap();
        let lines = text.lines().filter(|l| l.starts_with("#line"));
        lines.map(String::from).collect()
    };
    let named = ["#line 2 \"a\\\\b.slang\"", "#line 5 \"a\\\\b.slang\""];
    assert_eq!(line(Lang::Metal), named);
    assert_eq!(line(Lang::Hlsl), named);
    assert_eq!(line(Lang::Glsl), ["#line 2 0", "#line 5 0"]);
    assert_eq!(line(Lang::Wgsl), [""; 0]);
}

#[test]
fn an_entry_point_with_a_reserved_name_gets_another() {
    for (lang, name, new) in [
        (Lang::Metal, "main", "main_0"),
        (Lang::Metal, "kernel", "kernel_0"),
        (Lang::Metal, "not_eq", "not_eq_0"),
        (Lang::Wgsl, "loop", "loop_0"),
        (Lang::Wgsl, "main", "main"),
        (Lang::Hlsl, "technique", "technique_0"),
        (Lang::Hlsl, "main", "main"),
        (Lang::Glsl, "anything", "main"),
    ] {
        let source = SOURCE.replace("NAME", name);
        let mut names = Names::new();
        let m: Module<Target> = parse_ok(&source, &mut names);
        let entries: Vec<EntryId> = m.entries.ids().collect();
        let mut diags = Diags::new();
        let platform = Platform::new(lang);
        assert_promised(&m, &names, &platform);
        let text = emit(
            &m,
            &platform,
            &entries,
            &Options::default(),
            &mut Room::unlimited(),
            &names,
            &mut diags,
        )
        .unwrap();
        assert!(text.contains(&format!(" {new}(")), "{name}:\n{text}");
        let codes: Vec<String> = diags.iter().map(|d| d.code.to_string()).collect();
        let renamed = new != name && lang != Lang::Glsl;
        assert_eq!(codes, if renamed { &["E40100"][..] } else { &[] }, "{name}");
        let source = SOURCE.replace("NAME", new);
        accepts(lang, name, &source, text.as_bytes()).unwrap();
    }
}

#[test]
fn logic_on_matrices_of_hlsl_uses_functions() {
    // The compilers that check the other texts do not know these functions for matrices.
    let source = "static @m: float2x3 in private
static @n: uint in private
fn f() -> void {
  %0/a = load @m : float2x3
  %1 = lt %0, zero<float2x3> : bool2x3
  %2 = gt %0, zero<float2x3> : bool2x3
  %3 = or %1, %2 : bool2x3
  %4 = any %3 : bool
  %5 = cast %4 : uint
  store @n, %5
  return
}
entry compute \"cs\" f threads 1 1 1
";
    let text = print(source, Lang::Hlsl).unwrap();
    let line = text.lines().find(|l| l.contains("n_0 = ")).unwrap();
    let zero = "(float2x3)0.0f";
    assert_eq!(
        line.trim(),
        format!("n_0 = uint(any(or(a_0 < {zero}, a_0 > {zero})));")
    );
}

#[test]
fn halves_of_hlsl_are_taken_from_words() {
    // glslang does not know these functions for one number, so the text is compared.
    let source = "static @w: uint2 in private
fn f() -> void {
  %0/a = load @w : uint2
  %1/h = bitcast %0 : half4
  %2 = bitcast %1 : uint2
  store @w, %2
  return
}
entry compute \"cs\" f threads 1 1 1
";
    let text = print(source, Lang::Hlsl).unwrap();
    let lines: Vec<_> = text
        .lines()
        .map(str::trim)
        .filter(|l| l.contains("16("))
        .collect();
    let half = |c: &str, by: &str| format!("asfloat16(uint16_t(a_0.{c}{by}))");
    let word =
        |a: &str, b: &str| format!("uint(asuint16(h_0.{a})) | (uint(asuint16(h_0.{b})) << 16U)");
    assert_eq!(
        lines,
        [
            format!(
                "half4 h_0 = half4({}, {}, {}, {});",
                half("x", ""),
                half("x", " >> 16U"),
                half("y", ""),
                half("y", " >> 16U")
            ),
            format!("w_0 = uint2({}, {});", word("x", "y"), word("z", "w")),
        ]
    );
}

#[test]
fn rows_of_one_number_are_numbers_in_hlsl() {
    // glslang cannot make such matrices, so the text is compared.
    let source = "static @thin: uint3x1 in private
static @n: uint in private
fn f() -> void {
  %0/i = load @n : uint
  %1 = elem_ptr @thin, %0 : ptr<private, uint>
  store %1, uint(5)
  %2/m = load @thin : uint3x1
  store @thin, zero<uint3x1>
  %3 = elem %2, uint(1) : uint
  store @n, %3
  return
}
entry compute \"cs\" f threads 1 1 1
";
    let text = print(source, Lang::Hlsl).unwrap();
    assert!(text.contains(" thin_0[n_0].x = 5U;"), "{text}");
    assert!(text.contains(" n_0 = m_0[1U].x;"), "{text}");
}
