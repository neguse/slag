//! What the parser says about mistakes, and how it goes on after them.

mod common;

use common::*;
use slag_syntax::Options;

/// Checks the problems in some source. Each is a line with its number, its place, the text there and the repair.
#[track_caller]
fn check(found: (String, String), source: &str, problems: &[&str]) {
    let expected: String = problems.iter().map(|p| format!("{p}\n")).collect();
    assert_eq!(found.1, expected, "{source}");
}

#[track_caller]
fn module_problems(source: &str, problems: &[&str]) {
    check(module_as(source, SLANG), source, problems);
}

#[track_caller]
fn body_problems(source: &str, problems: &[&str]) {
    // The brace that the helper puts in front would shift the columns of the first line.
    check(body_as(&format!("\n{source}"), SLANG), source, problems);
}

#[test]
fn a_missing_semicolon_is_reported_where_it_belongs() {
    module_problems("int x = 1\nint y;", &["E20001 1:10 `` -> `;`"]);
    module_problems(
        "struct S { float4 p : SV_Position float2 uv; }",
        &["E20001 1:34 `` -> `;`"],
    );
    module_problems("import a", &["E20001 1:9 `` -> `;`"]);
    module_problems("struct S { enum E { A } }", &["E20001 1:24 `` -> `;`"]);
    body_problems("a = 1\nb = 2;", &["E20001 2:6 `` -> `;`"]);
    body_problems("return a // why\n;", &[]);
    body_problems("return a // why\n", &["E20001 2:9 `` -> `;`"]);
    body_problems("{ a }", &["E20001 2:4 `` -> `;`"]);
    body_problems("break", &["E20001 2:6 `` -> `;`"]);
    // A name on the next line is no label.
    body_problems("continue\na = 1;", &["E20001 2:9 `` -> `;`"]);
}

#[test]
fn a_missing_semicolon_after_a_macro_belongs_after_the_call() {
    module_problems(
        "#define ONE() 1\nint x = ONE()\nint y;",
        &["E20001 2:14 `` -> `;`"],
    );
}

#[test]
fn an_open_bracket_is_reported_once() {
    body_problems("a = (1 + 2;\nb = 1;", &["E20001 2:11 `` -> `)`"]);
    body_problems("f(1, g(2);", &["E20001 2:10 `` -> `)`"]);
    body_problems("a[1;", &["E20001 2:4 `` -> `]`"]);
    body_problems("if (a > b { a = 1; }", &["E20001 2:10 `` -> `)`"]);
    body_problems(
        "for (int i = 0; i < 3; i++ { a = i; }",
        &["E20001 2:27 `` -> `)`"],
    );
    module_problems("Array<int, 3 x;", &["E20009 1:13 `` -> `>`"]);
    module_problems("void f(int a { }", &["E20001 1:13 `` -> `)`"]);
    module_problems("int x = 3);", &["E20001 1:10 `)` -> ``"]);
}

#[test]
fn a_missing_comma_is_reported_where_it_belongs() {
    body_problems("f(1 2);", &["E20001 2:4 `` -> `,`"]);
    body_problems("int x[] = { 1, 2 3 };", &["E20001 2:17 `` -> `,`"]);
    module_problems("enum E { A B, C }", &["E20001 1:11 `` -> `,`"]);
    module_problems("enum E {\nA\nB }", &["E20001 2:2 `` -> `,`"]);
}

#[test]
fn an_open_brace_is_found_by_its_indentation() {
    let source = "void f()\n{\n    if (a) {\n        b;\n    c;\n}\nint x;";
    module_problems(source, &["E20001 3:12 `{`"]);
    let (tree, _) = module_as(source, SLANG);
    assert_eq!(tree, "(func f () -> void)\n(var x int)\n");

    module_problems(
        "struct S\n{\n    int a;\n\nint b() { }",
        &["E20001 2:1 `{`"],
    );
    module_problems("int x;\n}\nint y;", &["E20001 2:1 `}`"]);
}

#[test]
fn the_rest_of_the_file_is_still_read() {
    let (tree, problems) = module_as(
        "int a = ;\nfloat b;\nstruct S { int c = ; int d; }\nvoid f(int e, , int g) { }\nint h;",
        SLANG,
    );
    assert_eq!(
        problems,
        "E20002 1:9 `;`\nE20002 3:20 `;`\nE20001 4:15 `,`\n"
    );
    assert_eq!(
        tree,
        "(var a int = <error>)\n(var b float)\n(struct S {(var c int = <error>) (var d int)})\n\
         (func f ((param e int) (param <error>) (param g int)) -> void {})\n(var h int)\n"
    );
}

#[test]
fn the_rest_of_a_body_is_still_read() {
    let (tree, problems) = body_as(
        "a = * ; b = 1; if (c +) { d = 2; } else { i = ; } a;",
        SLANG,
    );
    assert_eq!(
        problems,
        "E20002 1:8 `;`\nE20002 1:24 `)`\nE20002 1:48 `;`\n"
    );
    assert_eq!(
        tree,
        "(= a (* <error>)) (= b 1) (if (+ c <error>) {(= d 2)} {(= i <error>)}) a"
    );
}

#[test]
fn something_unfinished_at_the_end_of_a_line_is_reported_there() {
    body_problems("a = b.\n}", &["E20001 2:7 ``"]);
    body_problems("a = b +\nif (c) { }", &["E20002 2:8 ``"]);
}

#[test]
fn a_modifier_can_be_unfinished_at_the_end_of_the_file() {
    module_problems("__spirv_version(", &["E20012 1:17 ``"]);
    module_problems("__target_intrinsic(hlsl, integral(", &["E20001 1:35 ``"]);
    // The first error stops the parser, and the condition would go on behind it.
    module_problems("__target_intrinsic(hlsl, \"\"(", &["E20001 1:26 `\"\"`"]);
}

#[test]
fn forms_of_other_languages_are_explained() {
    module_problems("main() { }", &["E20001 1:1 `main` -> `void `"]);
    module_problems(
        "template<typename T> T f(T x) { return x; }",
        &["E20001 1:1 `template`"],
    );
    module_problems("MACRO(1)\nint x;", &["E20001 1:1 `MACRO`"]);
    module_problems("uniform B { int x; } b;", &["E20001 1:11 `{`"]);
    module_problems(
        "float2 f(float2 a TEXCOORD0) { }",
        &["E20001 1:19 `TEXCOORD0` -> `: `"],
    );
    module_problems("void f(); { }", &["E20102 1:9 `;` -> ``"]);
    body_problems("if a { }", &["E20001 2:4 `a`"]);
    body_problems("if (int x = a) { }", &["E30444 2:5 `int x`"]);
    body_problems("a; else b;", &["E20002 2:4 `else`"]);
    body_problems("case 1: a;", &["E39999 2:1 `case`"]);
    body_problems("if (a); b;", &["E20101 2:7 `;` -> `{}`"]);
    body_problems("();", &["E20005 2:1 `()`"]);
    body_problems("unsigned int x;", &["E20001 2:1 `unsigned int` -> `uint`"]);
}

#[test]
fn declarations_in_wrong_places_are_reported() {
    module_problems("__init() { }", &["E30102 1:1 `__init`"]);
    module_problems("associatedtype T;", &["E30102 1:16 `T`"]);
    module_problems("struct S { namespace n { } }", &["E30102 1:22 `n`"]);
    module_problems("struct S { import a; }", &["E30102 1:19 `a`"]);
    module_problems("interface I { struct S { }; }", &["E30102 1:22 `S`"]);
    module_problems("void f(struct S { } s);", &["E30102 1:8 `struct`"]);
    module_problems("int operator+;", &["E20020 1:13 `+`"]);
    body_problems("void g() { }", &["E30102 2:6 `g`"]);
    body_problems("enum E { A };", &["E30102 2:6 `E`"]);
    body_problems("interface I { }", &["E31400 2:11 `I`"]);
}

#[test]
fn the_language_version_decides_what_is_an_error() {
    let source = "struct [x] S { }";
    let at = |version| module_as(source, Options { version, ..SLANG }).1;
    assert_eq!(at(2018), "");
    assert_eq!(at(2025), "E31204 1:8 `[`\n");
    assert_eq!(at(2026), "E31205 1:8 `[`\n");

    let source = "\nfor (x in a) { }";
    let at = |version| body_as(source, Options { version, ..SLANG }).1;
    assert_eq!(at(2026), "E20027 2:8 `in`\n");
    assert_eq!(at(2027), "");
}

#[test]
fn one_mistake_gives_one_message() {
    for source in [
        "struct S { int x int y; }",
        "void f(int x y) { }",
        "int x = {1, 2;",
        "enum E { A = , B }",
        "interface I { int f( }",
        "cbuffer C : register(b0 { int x; }",
        "[numthreads(1, 1, 1] void f() { }",
        "extension { }",
        "typedef int;",
        "struct S : { }",
        "void f<T(T x) { }",
        "property int x { got; }",
        "__subscript(int i) { get; }",
        "enum E { A, int f() { return 1; } int x; }",
    ] {
        let (_, problems) = module_as(source, SLANG);
        assert_eq!(problems.lines().count(), 1, "{source}\n{problems}");
    }
    for source in [
        "int x = 1 2;",
        "f(a, );;f(, a);",
        "while (a b) { }",
        "switch (a) { case 1 b; }",
        "do { } until (a);",
        "for (int i = 0, i < 3, i++) { }",
        "a ? b;",
        "a = b c;",
        "x<int y;",
        "(int a;",
        "a.;",
        "::;",
        "@;",
        "$if (a) { }",
        "__target_switch { b; }",
        "sizeof;",
    ] {
        let (_, problems) = body_as(source, SLANG);
        assert_eq!(problems.lines().count(), 1, "{source}\n{problems}");
    }
}

#[test]
fn a_repair_makes_the_source_correct() {
    for source in [
        "int x = 1\nint y;",
        "struct S { float4 p : SV_Position float2 uv; }",
        "void f(int a { }",
        "int x = 3);",
        "Array<int, 3 x;",
        "enum E { A B }",
        "main() { }",
        "float2 f(float2 a TEXCOORD0) { }",
        "void f(); { }",
        "void f<T>() where optional __hasDiffTypeInfo(T);",
        "unsigned int x;",
        "int x = a[1;",
        "struct S { struct R { } int x; }",
    ] {
        let mut s = Session::new();
        let tokens = s.tokens(source);
        s.module(&tokens, SLANG);
        let mut fixed = source.to_string();
        let mut edits = Vec::new();
        for f in s.diags.iter().flat_map(|d| d.fixes.iter()) {
            let place = s.sources.place(f.span.start).expect("a fix has a place");
            let length = (f.span.end.0 - f.span.start.0) as usize;
            edits.push((place.offset as usize, length, f.replacement.to_string()));
        }
        assert!(!edits.is_empty(), "{source}");
        edits.sort();
        for (at, length, text) in edits.into_iter().rev() {
            fixed.replace_range(at..at + length, &text);
        }
        let (_, problems) = module_as(&fixed, SLANG);
        assert_eq!(problems, "", "{source}\n{fixed}");
    }
}

#[test]
fn deep_nesting_is_an_error_and_no_crash() {
    on_a_small_stack(deep_nesting);
}

fn deep_nesting() {
    let deep = |open: &str, close: &str| {
        let n = 100_000;
        format!("{}a{};", open.repeat(n), close.repeat(n))
    };
    for source in [
        deep("(", ")"),
        deep("-", ""),
        deep("f(", ")"),
        deep("a = ", ""),
        deep("{", "}"),
        deep("a ? ", " : b"),
        deep("Array<", ">"),
        deep("if (a) ", ""),
        deep("() => ", ""),
        deep("(int)", ""),
        deep("int[", "]"),
        deep("x<(", ")>()"),
        // The parser needs no more of its stack for these, but everyone who walks over the tree does.
        deep("", ".b"),
        deep("", ".b()"),
        deep("", "[0]"),
        deep("", "++"),
        deep("if (a) b; else ", ""),
        format!("int a{};", "[1]".repeat(100_000)),
        format!("int {}a;", "*".repeat(100_000)),
    ] {
        let (_, problems) = body_as(&source, SLANG);
        assert!(problems.contains("S0100"), "{}", &source[..20]);
        assert!(problems.lines().count() < 3, "{}", &source[..20]);
    }
    for source in [
        deep("struct S { ", "}"),
        deep("namespace n { ", "}"),
        deep("functype (", ") -> int"),
        deep("f<", ">"),
        format!("int {}", deep("(", ")")),
    ] {
        let (_, problems) = module_as(&source, SLANG);
        assert!(problems.contains("S0100"), "{}", &source[..20]);
        assert!(problems.lines().count() < 3, "{}", &source[..20]);
    }
}

#[test]
fn long_chains_are_no_nesting() {
    let n = 100_000;
    for source in [
        format!("a{};", " + a".repeat(n)),
        format!("a{};", " && a".repeat(n)),
        format!("a{};", ", a.b".repeat(n)),
        "a;".repeat(n),
    ] {
        let (tree, problems) = body_as(&source, SLANG);
        assert_eq!(problems, "");
        assert!(tree.len() > n);
    }
}

#[test]
fn every_instruction_of_a_block_of_spirv_starts_afresh() {
    body_problems(
        "spirv_asm {\n%a =;\n%a :;\n%a : b;\nOpX %b\n%c = OpY;\n%a : b =;\nOpZ -1;\nOpX a |; };\na = (1;",
        &[
            "E20003 3:5 `;`",
            "E20003 4:5 `;`",
            "E20001 5:7 `;`",
            "E20003 7:4 `=`",
            "E20003 8:9 `;`",
            "E20003 9:5 `-`",
            "E20003 10:8 `;`",
            "E20001 11:7 `` -> `)`",
        ],
    );
}
