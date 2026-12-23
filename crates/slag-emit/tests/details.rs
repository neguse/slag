//! What a module test cannot show: options, warnings, and names.

mod common;

use common::accepts;
use slag_base::{Diags, Names, Sources, Text};
use slag_emit::text::{Options, emit};
use slag_ir::*;

const SOURCE: &str = "static @total: uint in private
fn f() -> void {
  %0 = system_value.SV_GroupIndex  : uint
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
    };
    let mut diags = Diags::new();
    let platform = Platform::new(lang);
    let text = emit(&m, &platform, &entries, &options, &names, &mut diags);
    text.expect("the module can be written").to_string()
}

#[test]
fn line_directives_name_the_source() {
    // Nothing is written for line 4, because the addition on it is a part of the statement on line 5.
    let line = |lang| -> Vec<String> {
        let text = print_with_lines(lang);
        accepts(lang, "lines", &SOURCE.replace("NAME", "cs"), &text).unwrap();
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
        let text = emit(
            &m,
            &platform,
            &entries,
            &Options::default(),
            &names,
            &mut diags,
        )
        .unwrap();
        assert!(text.contains(&format!(" {new}(")), "{name}:\n{text}");
        let codes: Vec<String> = diags.iter().map(|d| d.code.to_string()).collect();
        let renamed = new != name && lang != Lang::Glsl;
        assert_eq!(codes, if renamed { &["E40100"][..] } else { &[] }, "{name}");
        let source = SOURCE.replace("NAME", new);
        accepts(lang, name, &source, &text).unwrap();
    }
}
