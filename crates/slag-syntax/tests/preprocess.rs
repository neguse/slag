mod common;

use common::{Session, on_a_small_stack, text};
use slag_base::{Diag, Shared, SourceId, Stop};
use slag_syntax::macros::Given;
use slag_syntax::{Context, Files, Kind, Reader, Unit, preprocess};
use std::collections::BTreeMap;

/// Files in memory. A file that is `None` is known to the test but not yet to the session.
#[derive(Default)]
struct Memory {
    files: BTreeMap<String, Option<String>>,
    names: Vec<(SourceId, String)>,
}

impl Files for Memory {
    fn include(
        &mut self,
        path: &str,
        quoted: bool,
        _from: SourceId,
        cx: &mut Context,
    ) -> Result<Option<SourceId>, Stop> {
        let path = if quoted {
            path.into()
        } else {
            format!("system/{path}")
        };
        match self.files.get(&path) {
            None => Ok(None),
            Some(None) => Err(Stop::NeedSource),
            Some(Some(s)) => {
                let id = cx.sources.add_file(&path, text(s));
                self.names.push((id, path));
                Ok(Some(id))
            }
        }
    }
    fn identity(&self, source: SourceId) -> u64 {
        let name = self.names.iter().find(|(id, _)| *id == source);
        name.map_or(0, |(_, n)| {
            1 + self.files.keys().position(|f| f == n).unwrap_or(0) as u64
        })
    }
}

struct Run {
    session: Session,
    unit: Unit,
}

fn run_with(s: &str, files: &[(&str, &str)], defines: &[(&str, &str)]) -> Run {
    let mut session = Session::new();
    let mut memory = Memory::default();
    for (name, s) in files {
        memory.files.insert(name.to_string(), Some(s.to_string()));
    }
    let file = session.sources.add_file("main.slang", text(s));
    let unit = preprocess(file, defines, &mut memory, &mut session.cx()).unwrap();
    assert_eq!(unit.tokens.as_slice().last().unwrap().kind, Kind::End);
    Run { session, unit }
}

/// The tokens of a source that has nothing wrong with it.
fn expand(s: &str) -> String {
    let r = run_with(s, &[], &[]);
    assert_eq!(r.session.problems(), "", "{s}");
    r.session.spell(&r.unit.tokens)
}

fn problems(s: &str) -> String {
    run_with(s, &[], &[]).session.problems()
}

#[test]
fn macros_are_replaced_and_read_again() {
    assert_eq!(expand("#define A B\n#define B 1+A\nA B"), "1 + A 1 + B");
    assert_eq!(
        expand("#define F(x, y) x-y\nF(1, (2, 3)) F(\n,\n)"),
        "1 - ( 2 , 3 ) -"
    );
    assert_eq!(
        expand("#define F(x) [x]\n#define G F\nG(1) G F (2)"),
        "[ 1 ] F [ 2 ]"
    );
    assert_eq!(expand("#define E\n#define F() x\nE F() F E ()"), "x F ( )");
}

#[test]
fn the_example_of_the_c_standard() {
    let s = "#define x 3\n#define f(a) f(x * (a))\n#undef x\n#define x 2\n#define g f\n#define z z[0]\n#define h g(~\n#define m(a) a(w)\n#define w 0,1\n#define t(a) a\n#define p() int\n#define q(x) x\n#define r(x,y) x ## y\n#define str(x) # x\nf(y+1) + f(f(z)) % t(t(g)(0) + t)(1);\ng(x+(3,4)-w) | h 5) & m\n(f)^m(m);\np() i[q()] = { q(1), r(2,3), r(4,), r(,5), r(,) };\nchar c[2][6] = { str(hello), str() };";
    assert_eq!(
        expand(s),
        "f ( 2 * ( y + 1 ) ) + f ( 2 * ( f ( 2 * ( z [ 0 ] ) ) ) ) % f ( 2 * ( 0 ) ) + t ( 1 ) ; \
         f ( 2 * ( 2 + ( 3 , 4 ) - 0 , 1 ) ) | f ( 2 * ( ~ 5 ) ) & f ( 2 * ( 0 , 1 ) ) ^ m ( 0 , 1 ) ; \
         int i [ ] = { 1 , 23 , 4 , 5 , } ; char c [ 2 ] [ 6 ] = { \"hello\" , \"\" } ;"
    );
}

#[test]
fn a_macro_inside_itself_is_left_alone_even_as_an_argument() {
    assert_eq!(
        expand("#define A(x) B(A(x))\n#define B(x) x\nA(1)"),
        "A ( 1 )"
    );
    assert_eq!(expand("#define A F(A)\n#define F(x) <x>\nA"), "< A >");
    assert_eq!(expand("#define f(x) x+f\nf(1)(2)"), "1 + f ( 2 )");
    // The argument of the macro itself is not inside of it.
    assert_eq!(
        expand("#define F(x) x\n#define G F(1)\nF(G) F(F(F)(2)) F(G G)"),
        "1 F ( 2 ) 1 1"
    );
}

#[test]
fn a_macro_is_left_alone_in_what_an_argument_inside_of_it_becomes() {
    assert_eq!(
        expand("#define F(x) <x>\n#define A F(B)\n#define B b A\nA B"),
        "< b A > b < B >"
    );
    assert_eq!(
        expand("#define F(x) x\n#define A F(B)\n#define B F(A) b\nA ; B"),
        "A b ; B b"
    );
    assert_eq!(
        expand("#define F(x) x\n#define A(x) F(x B)\n#define B b A(2)\nA(1) ; B"),
        "1 b A ( 2 ) ; b 2 B"
    );
}

#[test]
fn an_expansion_that_is_cut_off_does_not_last() {
    let expand = |s: &str| {
        let r = run_with(s, &[], &[]);
        r.session.spell(&r.unit.tokens)
    };
    // Nobody reads the condition to its end, and after that `B` is a macro as before.
    let cut = "#define A ( B\n#define B 1 1 A\n#if B\n#endif\nB";
    assert_eq!(expand(cut), "1 1 ( B");
    // Nothing follows the call of `B`, but its result is still inside of `A`.
    let open = "#define A B(A\n#define B(x) A x\nA";
    assert_eq!(expand(open), "A A");
}

#[test]
fn tokens_can_be_joined_and_turned_into_text() {
    assert_eq!(
        expand("#define J(a, b) a ## b\nJ(x, 1) J(+, =) J(, y) J(1, .5) J(a b, c d)"),
        "x1 += y 1.5 a bc d"
    );
    assert_eq!(
        expand("#define J(a) v ## a ## _ ## a\n#define X 9\nJ(X)"),
        "vX_X"
    );
    assert_eq!(
        expand("#define S(...) #__VA_ARGS__\nS(a  +b, \"q\\n\" )"),
        "\"a +b, \\\"q\\\\n\\\"\""
    );
    assert_eq!(
        expand("#define V(f, ...) f(__VA_ARGS__)\nV(g) V(g, 1, 2)"),
        "g ( ) g ( 1 , 2 )"
    );
    assert_eq!(expand("#define V(f, a...) f(a)\nV(g, 1, 2)"), "g ( 1 , 2 )");
}

#[test]
fn positions_lead_to_the_call_and_to_the_definition() {
    let s = "#define TWO(x) x + 1.0\nfloat y = TWO(a);";
    let r = run_with(s, &[], &[]);
    let find = |spelling: &str| {
        let t = r
            .unit
            .tokens
            .as_slice()
            .iter()
            .find(|t| r.session.spell(&[**t].into_iter().collect()) == spelling);
        *t.unwrap()
    };
    let sources = &r.session.sources;
    let one = find("1.0");
    assert_eq!(sources.text(sources.visible(one.span())), "TWO(a)");
    assert_eq!(sources.text(one.span()), "1.0");
    assert_eq!(sources.place(sources.spelling(one.loc)).unwrap().line, 1);
    let a = find("a");
    assert_eq!(sources.place(a.loc).unwrap().column, 15);
}

#[test]
fn line_and_file_tell_where_the_outermost_call_is() {
    assert_eq!(
        expand(
            "#define L __LINE__\n#define W(x) x L\n\nW(__LINE__) __FILE__\n#line 100 \"b.h\"\nL __FILE__\n#line default\nL __FILE__"
        ),
        "4 4 \"main.slang\" 100 \"b.h\" 8 \"main.slang\""
    );
}

#[test]
fn a_directive_can_follow_a_macro_that_expands_to_nothing() {
    assert_eq!(
        expand("#define BEGIN\nBEGIN\n#define A 1\nA\nBEGIN BEGIN\n#undef A\nA"),
        "1 A"
    );
    assert_eq!(
        expand(
            "#define SKIP(x)\n#define TWICE(x) x x\nTWICE(SKIP(1))\n#ifdef NO\na\n#else\nb\n#endif\nSKIP(\n2)\n#if 1\nc\n#endif"
        ),
        "b c"
    );
    assert_eq!(
        expand("#define CALL(x) [x]\nCALL\n#define A 1\n(A)"),
        "CALL ( 1 )"
    );
}

#[test]
fn conditions_choose_one_branch() {
    let pick = |c: &str| {
        expand(&format!(
            "#define D\n#define TWO 2\n#define HAS defined(D)\n#if {c}\nyes\n#else\nno\n#endif"
        ))
    };
    for yes in [
        "1",
        "!0",
        "-1",
        "~0",
        "TWO * 3 == 6",
        "defined D && !defined(X)",
        "HAS",
        "1 + 2 * 3 == 7",
        "(1 << 4) == 0x10",
        "7 % 4 == 3",
        "2 > 1 && 1 >= 1 && 1 <= 1",
        "10 - 4 - 3 == 3",
        "__SLANG__ && __SLANG_COMPILER__ && !__HLSL__",
        "__HLSL_VERSION == 2018",
        "__has_feature(hlsl_vk_buffer_pointer)",
    ] {
        assert_eq!(pick(yes), "yes", "{yes}");
    }
    for no in ["0", "0b11", "1 | 1 ^ 1", "defined(X)", "__has_feature(x)"] {
        assert_eq!(pick(no), "no", "{no}");
    }
    assert_eq!(
        expand("#if 0\na\n#elif 1\nb\n#elif 1\nc\n#else\nd\n#endif\ne"),
        "b e"
    );
    assert_eq!(
        expand("#if 0\n#if 1\na\n#else\nb\n#endif\n#unknown\n'\n#else\nc\n#endif"),
        "c"
    );
    assert_eq!(expand("#ifdef X\na\n#endif\n#ifndef X\nb\n#endif"), "b");
}

#[test]
fn wrong_conditions_give_one_message() {
    assert_eq!(problems("#if X\n#endif"), "E15205 1:5 `X`\n");
    assert_eq!(problems("#if 1 +\n#endif"), "E15201 1:8 ``\n");
    assert_eq!(problems("#if (1 + 2\n#endif"), "E15200 1:11 ``\n");
    assert_eq!(problems("#if 1 / 0 + * 2\n#endif"), "E15202 1:7 `/`\n");
    assert_eq!(problems("#if 1 2\n#endif"), "E15103 1:7 `2`\n");
    assert_eq!(problems("#if defined(1)\n#endif"), "E15203 1:13 `1`\n");
    assert_eq!(problems("#ifdef\na\n#endif"), "E15102 1:7 ``\n");
    assert_eq!(problems("#if 1.5\n#endif"), "E15201 1:5 `1.5`\n");
}

#[test]
fn branches_have_to_belong_together() {
    assert_eq!(problems("a\n#endif\nb"), "E15001 2:2 `endif`\n");
    assert_eq!(
        problems("#if 1\n#else\n#elif 1\n#endif"),
        "E15002 3:2 `elif`\n"
    );
    assert_eq!(problems("#if 1\nx"), "E15000 1:2 `if`\n");
    assert_eq!(
        problems("#if 0\n#elif\nx\n#endif"),
        "E15204 2:2 `elif` -> `else`\n"
    );
    assert_eq!(problems("#if 1\n#endif X"), "E15103 2:8 `X` -> `// `\n");
    assert_eq!(
        problems("#if 0\n#elseif 1\n#endif\n#elseif"),
        "E15101 2:2 `elseif` -> `elif`\nE15101 4:2 `elseif` -> `elif`\n"
    );
    // These could not have been read anyway.
    let known = "#if 0\n#if 1\n#elseif 1\n#endif\n#endif\n#if 1\n#elif 1\n#elifdef A\n#endif";
    assert_eq!(problems(known), "");
}

#[test]
fn wrong_directives_are_reported_at_the_place_to_change() {
    assert_eq!(problems("# 1"), "E15100 1:3 `1` -> `line `\n");
    assert_eq!(expand("#\na"), "a");
    assert_eq!(problems("#define"), "E15102 1:8 ``\n");
    assert_eq!(problems("#define F(a b) a"), "E15403 1:13 `b`\n");
    assert_eq!(problems("#define F(a, a) a"), "E15408 1:14 `a`\n");
    assert_eq!(problems("#define F(a..., b) a"), "E15409 1:11 `a`\n");
    assert_eq!(problems("#define F(a) #b"), "E15407 1:14 `#`\n");
    assert_eq!(problems("#define F(a) ##a"), "E15405 1:14 `##` -> ``\n");
    assert_eq!(problems("#define F(a) a##"), "E15406 1:15 `##` -> ``\n");
    assert_eq!(problems("#define A 1\n#define A 2\nA"), "E15400 2:9 `A`\n");
    assert_eq!(problems("#define __LINE__ 2"), "E15404 1:9 `__LINE__`\n");
    assert_eq!(problems("#undef A"), "E15401 1:8 `A`\n");
    assert_eq!(problems("#error don't  use \"this"), "E15900 1:2 `error`\n");
    assert_eq!(problems("#warning x"), "E15901 1:2 `warning`\n");
    assert_eq!(problems("#pragma once x"), "E15103 1:14 `x` -> ``\n");
    assert_eq!(problems("#pragma pack(1)"), "E15601 1:9 `pack`\n");
    assert_eq!(problems("#line x"), "E15104 1:7 `x`\n");
}

#[test]
fn wrong_calls_leave_one_token_that_is_known_to_be_wrong() {
    let r = run_with("#define F(a, b) a b\nx = F(1);", &[], &[]);
    assert_eq!(r.session.problems(), "E15501 2:6 `(1)`\n");
    let kinds: Vec<_> = r.unit.tokens.as_slice().iter().map(|t| t.kind).collect();
    assert_eq!(
        kinds,
        [
            Kind::Ident,
            Kind::Assign,
            Kind::Invalid,
            Kind::Semi,
            Kind::End
        ]
    );
    assert_eq!(problems("#define F(a) a\nF(1"), "E15500 2:2 `(`\n");
    assert_eq!(
        problems("#define J(a, b) a ## b\nJ(a, +)"),
        "E15503 2:1 `J(a, +)`\n"
    );
}

#[test]
fn deep_nesting_ends_with_one_message() {
    on_a_small_stack(|| {
        let n = 20_000;
        let nested = |open: &str| format!("{}1{}", open.repeat(n), ")".repeat(n));
        let calls = format!("#define F(x) x\nint a = {};", nested("F("));
        assert_eq!(problems(&calls), "S0100 2:9 `F`\n");
        let condition = format!("#if {}\n#endif", nested("("));
        assert_eq!(problems(&condition).lines().count(), 1);
        let negations = format!("#if {}1\na\n#endif", "!".repeat(n));
        assert_eq!(expand(&negations), "a");
    });
}

#[test]
fn macros_that_double_each_other_end_with_one_message() {
    let doubles: String = (0..100)
        .map(|i| format!("#define A{} A{i} + A{i}\n", i + 1))
        .collect();
    let source = format!("#define A0 1\n{doubles}int a = A100;\nint b = A3;");
    assert_eq!(problems(&source), "S0102 102:9 `A100`\n");
}

#[test]
fn one_call_of_a_macro_cannot_fill_all_memory() {
    let nested = |call: &str, depth: usize, inner: &str| {
        let (open, close) = (format!("{call}(").repeat(depth), ")".repeat(depth));
        format!("{open}{inner}{close}")
    };
    // The third call would make 700 million tokens at once.
    let many = "x ".repeat(900);
    let source = format!("#define A(x) {many}\n{}", nested("A", 3, "1"));
    assert_eq!(problems(&source), "S0102 2:1 `A`\n");
    // Each string has the one before it in it, and twice as many backslashes.
    let source = "#define S(x) #x\n#define T(x) S(x)\n".to_string();
    let source = source + &nested("T", 40, "\"a\"");
    assert_eq!(problems(&source).lines().count(), 1);
    assert!(problems(&source).starts_with("S0102 3:1 "));
    // Each name is twice as long as the one before it.
    let source = "#define P(x) x ## x\n#define Q(x) P(x)\n".to_string();
    let source = source + &nested("Q", 40, "a");
    assert_eq!(problems(&source).lines().count(), 1);
    assert!(problems(&source).starts_with("S0102 3:1 "));
}

#[test]
fn problems_in_text_that_is_left_out_are_not_reported() {
    assert_eq!(problems("#if 0\ndon't ` \n#endif\na `"), "E10000 4:3 ```\n");
}

#[test]
fn files_are_included_once_if_they_ask_for_it() {
    let files = [
        ("a.h", "#pragma once\n#include <b.h>\nint a;"),
        ("system/b.h", "int b; __FILE__"),
        ("self.h", "#include \"self.h\"\n"),
    ];
    let r = run_with(
        "#include \"a.h\"\n#include \"a.h\"\n#include <b.h>\n#define H \"a.h\"\n#include H\nx",
        &files,
        &[],
    );
    assert_eq!(r.session.problems(), "");
    assert_eq!(
        r.session.spell(&r.unit.tokens),
        "int b ; \"system/b.h\" int a ; int b ; \"system/b.h\" x"
    );
    let r = run_with("#include \"self.h\"", &files, &[]);
    assert_eq!(r.session.problems(), "E15302 1:10 `\"self.h\"`\n");
    assert_eq!(
        problems("#include \"none.h\"\nx"),
        "E15300 1:10 `\"none.h\"`\n"
    );
    assert_eq!(problems("#include none.h"), "E15102 1:10 `none`\n");
    assert_eq!(problems("#include <a.h"), "E15102 1:14 ``\n");
}

#[test]
fn a_missing_file_stops_and_a_second_try_finds_it() {
    let mut session = Session::new();
    let mut memory = Memory::default();
    memory.files.insert("a.h".into(), None);
    let file = session
        .sources
        .add_file("main.slang", text("#include \"a.h\"\nb"));
    let stop = preprocess(file, &[], &mut memory, &mut session.cx()).unwrap_err();
    assert_eq!(stop, Stop::NeedSource);
    memory.files.insert("a.h".into(), Some("a".into()));
    let unit = preprocess(file, &[], &mut memory, &mut session.cx()).unwrap();
    assert_eq!(session.spell(&unit.tokens), "a b");
}

#[test]
fn a_reader_goes_on_from_the_place_where_a_file_was_missing() {
    let s = "\u{1}\n#pragma warning(push)\n#define A 1\n#include \"a.h\"\n#if A\n#include \"b.h\" 'and\n#else\nno\n#endif\n#pragma warning(pop)\nA B";
    let files = [
        ("a.h", "#pragma once\na\n"),
        ("b.h", "#include \"c.h\"\n#include \"a.h\"\n#define B 2\n"),
        ("c.h", "c"),
    ];
    let whole = run_with(s, &files, &[]);
    assert_eq!(whole.session.spell(&whole.unit.tokens), "a c 1 2");

    let mut session = Session::new();
    let mut memory = Memory::default();
    for (name, _) in files {
        memory.files.insert(name.to_string(), None);
    }
    let file = session.sources.add_file("main.slang", text(s));
    let given = Shared::new(Given::new(&[], &mut session.cx()));
    let mut reader = Reader::new(file, given, None);
    for (name, content) in files {
        let stop = reader.read(&mut memory, &mut session.cx()).unwrap_err();
        assert_eq!(stop, Stop::NeedSource);
        assert_eq!(session.problems(), "", "nothing is said before the end");
        memory
            .files
            .insert(name.to_string(), Some(content.to_string()));
    }
    reader.read(&mut memory, &mut session.cx()).unwrap();
    let unit = reader.finish(&mut session.cx());
    assert_eq!(session.spell(&unit.tokens), "a c 1 2");
    assert_eq!(session.problems(), whole.session.problems());
    // Everything has been read as often as it is included.
    let mut names: Vec<&str> = memory.names.iter().map(|(_, n)| n.as_str()).collect();
    names.sort();
    assert_eq!(names, ["a.h", "a.h", "b.h", "c.h"]);
}

#[test]
fn a_limit_of_work_ends_an_expansion_that_never_ends() {
    let mut s = String::from("#define A0 x\n");
    for i in 0..60 {
        s += &format!("#define A{} A{i} A{i}\n", i + 1);
    }
    s += "A60";
    let mut session = Session::new();
    session.meter.begin_request(Some(100_000));
    let file = session.sources.add_file("main.slang", text(&s));
    let stop = preprocess(file, &[], &mut Memory::default(), &mut session.cx()).unwrap_err();
    assert_eq!(stop, Stop::Limit);
}

#[test]
fn the_host_defines_macros() {
    let r = run_with(
        "A B __HLSL__ __SLANG__",
        &[],
        &[("A", "1 + 2"), ("B", ""), ("__HLSL__", "1")],
    );
    assert_eq!(r.session.spell(&r.unit.tokens), "1 + 2 1 1");
}

#[test]
fn a_source_names_its_language() {
    let language = |s: &str| {
        run_with(s, &[], &[])
            .unit
            .language
            .map(|l| (l.glsl, l.version))
    };
    assert_eq!(language("#version 450 core\n"), Some((true, 450)));
    assert_eq!(language("#lang slang 2026\n"), Some((false, 2026)));
    assert_eq!(language("#language latest\n"), Some((false, 2026)));
    assert_eq!(language("a"), None);
    assert_eq!(problems("#version 7"), "E15207 1:10 `7`\n");
    assert_eq!(problems("#lang rust"), "E15208 1:7 `rust`\n");
    assert_eq!(problems("#lang slang x"), "E15207 1:13 `x`\n");
    assert_eq!(problems("#lang"), "E15206 1:6 ``\n");
    assert_eq!(
        problems("#lang 2025\n#version 450"),
        "E00121 2:2 `version`\n"
    );
    assert_eq!(problems("#lang 2025\n#lang 2026"), "E00126 2:2 `lang`\n");
}

/// Puts a warning on every `w` in the sources and shows the lines of those that are left.
fn filtered(s: &str, files: &[(&str, &str)], code: u32) -> String {
    let mut r = run_with(s, files, &[]);
    for t in r.unit.tokens.as_slice() {
        if t.kind == Kind::Ident && r.session.names.get(t.text) == "w" {
            r.session.diags.push(Diag::warning(code, t.span(), "w"));
        }
    }
    let left = r.unit.warnings.filter(r.session.diags, &r.session.sources);
    let mut out = String::new();
    for d in left.iter() {
        let place = r.session.sources.place(d.span().start).unwrap();
        out += &format!("{}{} ", &d.severity.as_str()[..1], place.line);
    }
    out
}

#[test]
fn pragma_warning_changes_what_is_shown() {
    let show = |s: &str| filtered(s, &[], 7);
    assert_eq!(
        show("w\n#pragma warning(disable: 6 7)\nw\n#pragma warning(default: 7)\nw"),
        "w1 w5 "
    );
    assert_eq!(
        show(
            "#pragma warning(push)\n#pragma warning(error: 7; disable: 8)\nw\n#pragma warning(pop)\nw"
        ),
        "e3 w5 "
    );
    assert_eq!(show("#pragma warning(once: 7)\nw\nw\nw"), "w2 ");
    assert_eq!(show("#pragma warning(suppress: 7)\nw w\nw"), "w3 ");
    assert_eq!(show("#pragma warning(disable: 8)\nw"), "w2 ");
}

#[test]
fn pragma_warning_follows_the_order_of_inclusion() {
    let files = [("a.h", "w\n#pragma warning(disable: 7)\nw")];
    assert_eq!(filtered("w\n#include \"a.h\"\nw", &files, 7), "w1 w1 ");
    let files = [(
        "a.h",
        "w\n#pragma warning(push)\n#pragma warning(disable: 7)\nw\n#pragma warning(pop)",
    )];
    assert_eq!(filtered("w\n#include \"a.h\"\nw", &files, 7), "w1 w1 w3 ");
}

#[test]
fn wrong_pragma_warnings_are_reported() {
    assert_eq!(problems("#pragma warning(pop)"), "E15611 1:17 `pop`\n");
    assert_eq!(problems("#pragma warning(push)"), "E15612 1:17 `push`\n");
    assert_eq!(problems("#pragma warning(hide: 1)"), "E15613 1:17 `hide`\n");
    assert_eq!(
        problems("#pragma warning(suppress: 1)"),
        "E15614 1:17 `suppress`\n"
    );
    assert_eq!(problems("#pragma warning(disable 1)"), "E20002 1:25 `1`\n");
    assert_eq!(
        problems("#pragma warning disable: 1"),
        "E20002 1:17 `disable`\n"
    );
    assert_eq!(problems("#pragma warning(disable: x)"), "E20002 1:26 `x`\n");
}
