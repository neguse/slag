mod common;

use common::{Session, text};
use slag_syntax::literal::{FloatProblem, character, float, int, int_suffix, string};
use slag_syntax::token::flags;
use slag_syntax::{IntSuffix, lex::lex};

fn read(s: &str) -> (String, String) {
    let mut session = Session::new();
    let file = session.sources.add_file("a.slang", text(s));
    let tokens = lex(file, &mut session.cx());
    (session.spell(&tokens), session.problems())
}

/// The tokens of a text that has nothing wrong with it.
fn tokens(s: &str) -> String {
    let (tokens, problems) = read(s);
    assert_eq!(problems, "", "{s}");
    tokens
}

fn problems(s: &str) -> String {
    read(s).1
}

#[test]
fn punctuation_takes_the_longest_token() {
    assert_eq!(
        tokens("a+++b<<=c>>=d->e=>f::g:h$$i$j...k..l.m##n#o"),
        "a ++ + b <<= c >>= d -> e => f :: g : h $$ i $ j ... k .. l . m ## n # o"
    );
}

#[test]
fn numbers_end_where_a_swizzle_starts() {
    assert_eq!(
        tokens("1.xxx 1.0.x 0.r 2.f 3.5h"),
        "1 . xxx 1.0 . x 0 . r 2.f 3.5h"
    );
    assert_eq!(
        tokens(".5 1. 1e-3 0x1.8p+2f 1.#INF"),
        ".5 1. 1e-3 0x1.8p+2f 1.#INF"
    );
    assert_eq!(tokens("0xFFu 0b101 10ull 1_000"), "0xFFu 0b101 10ull 1_000");
    assert_eq!(tokens("1+2"), "1 + 2");
}

#[test]
fn comments_and_continued_lines_count_as_nothing() {
    assert_eq!(tokens("a/* x\n */b // c\\\n d\ne"), "a b e");
    assert_eq!(
        tokens("ab\\\ncd 1\\\r\n2 +\\\n+ \"x\\\ny\""),
        "abcd 12 ++ \"xy\""
    );
    assert_eq!(tokens("/\\\n/ hidden\nx"), "x");
}

#[test]
fn names_may_contain_characters_of_any_language() {
    assert_eq!(tokens("float 高さ = é1;"), "float 高さ = é1 ;");
}

#[test]
fn flags_tell_what_stood_before_a_token() {
    let mut session = Session::new();
    let file = session
        .sources
        .add_file("a.slang", text("a b(\n/*\n*/ c\\\n d"));
    let tokens = lex(file, &mut session.cx());
    let found: Vec<_> = tokens.as_slice().iter().map(|t| t.flags).collect();
    let (line, space) = (flags::LINE_START, flags::SPACE);
    assert_eq!(found, [line | space, space, 0, line | space, space, 0]);
}

#[test]
fn raw_strings_end_only_at_their_delimiter() {
    assert_eq!(
        tokens("R\"(a\\n\"b)\" R\"x(\n)\")x\" Rx"),
        "R\"(a\\n\"b)\" R\"x(\n)\")x\" Rx"
    );
    assert_eq!(problems("R\"a\" b"), "E10010 1:4 `\"`\n");
    assert_eq!(problems("x = R\"q(a)\";"), "E10004 1:5 `R\"` -> `)q\"`\n");
}

#[test]
fn open_literals_are_reported_where_the_quote_is_missing() {
    assert_eq!(problems("f(\"abc);\nx"), "E10005 1:9 `` -> `\"`\n");
    assert_eq!(problems("'a"), "E10004 1:3 `` -> `'`\n");
    assert_eq!(problems("a; \\\n\\\n"), "E10011 1:4 `\\`\n");
    assert_eq!(problems("a; \\\n\n"), "");
    assert_eq!(problems("a /* b"), "S0101 1:3 `/*`\n");
}

#[test]
fn wrong_characters_are_reported_once_each() {
    assert_eq!(problems("a ` b"), "E10000 1:3 ```\n");
    assert_eq!(problems("a \\ b"), "E10000 1:3 `\\`\n");
    assert_eq!(problems("0b1021 08"), "E10003 1:5 `2`\nE10003 1:9 `8`\n");
    assert_eq!(problems("017"), "E10002 1:1 `017`\n");
}

#[test]
fn full_width_signs_are_read_as_what_they_were_meant_to_be() {
    let (tokens, problems) = read("int\u{3000}a；\nb");
    assert_eq!(tokens, "int a ; b");
    assert_eq!(
        problems,
        "E10000 1:4 `\u{3000}` -> ` `\nE10000 1:8 `；` -> `;`\n"
    );
}

#[test]
fn text_that_is_no_shader_gives_a_limited_number_of_messages() {
    assert_eq!(problems(&"`".repeat(5000)).lines().count(), 100);
}

#[test]
fn integers_have_a_base_and_a_suffix() {
    let value = |s| {
        let i = int(s);
        (i.value, i.base, int_suffix(i.suffix), i.overflow)
    };
    assert_eq!(value("0xffUL"), (255, 16, Some(IntSuffix::UL), false));
    assert_eq!(value("017"), (15, 8, Some(IntSuffix::None), false));
    assert_eq!(value("0b11u"), (3, 2, Some(IntSuffix::U), false));
    assert_eq!(value("1_000llu"), (1000, 10, Some(IntSuffix::ULL), false));
    assert_eq!(value("0zu"), (0, 10, Some(IntSuffix::UZ), false));
    assert_eq!(value("18446744073709551615").0, u64::MAX);
    assert!(value("18446744073709551616").3);
    for wrong in ["lL", "uu", "lz", "x", "f"] {
        assert_eq!(int_suffix(wrong), None);
    }
}

#[test]
fn floats_are_rounded_once_to_their_own_type() {
    assert_eq!(float("0.1").value, 0.1f32 as f64);
    assert_eq!(float("0.1l").value, 0.1);
    assert_eq!(float("0.1h").value, 0.0999755859375);
    assert_eq!(float("1.#INF").value, f64::INFINITY);
    assert_eq!(float("0x1.8p1").value, 3.0);
    assert_eq!(float("0x1p-149").value, f32::from_bits(1) as f64);
    assert_eq!(float("0x1p-1074lf").value, f64::from_bits(1));
    let problem = |s| float(s).problem;
    assert_eq!(problem("1e39"), FloatProblem::TooLarge);
    assert_eq!(problem("1e39l"), FloatProblem::None);
    assert_eq!(problem("70000.0h"), FloatProblem::TooLarge);
    assert_eq!(problem("1e-60"), FloatProblem::TooSmall);
    assert_eq!(problem("0.0e-60"), FloatProblem::None);
    assert_eq!(problem("1e"), FloatProblem::Malformed);
    assert_eq!(problem("0x1.0000001p0"), FloatProblem::Inexact);
    assert_eq!(float("1.0q").suffix, None);
}

fn decode(s: &str) -> (String, String) {
    let mut session = Session::new();
    let file = session.sources.add_file("a.slang", text(s));
    let span = slag_base::Span::at(session.sources.start_of(file), s.len());
    let value = if s.starts_with('\'') {
        character(s, span, &mut session.diags).to_string()
    } else {
        string(s, span, &mut session.diags).to_string()
    };
    (value, session.problems())
}

#[test]
fn escapes_give_characters_and_bytes() {
    let ok = |s: &str| {
        let (value, problems) = decode(s);
        assert_eq!(problems, "", "{s}");
        value
    };
    assert_eq!(
        ok(r#""a\n\t\\\"\x41\101\u{3042}\u0042\U0001F600""#),
        "a\n\t\\\"AAあB😀"
    );
    assert_eq!(ok(r#"R"x(a\n)x""#), "a\\n");
    assert_eq!(ok(r#""\xe3\x81\x82""#), "あ");
    assert_eq!(ok("'a'"), "97");
    assert_eq!(ok(r"'\''"), "39");
    assert_eq!(ok("'あ'"), "12354");
    // Only a string has to be UTF-8.
    assert_eq!(ok(r"'\xFEDC1234'"), "4275835444");
    assert_eq!(ok(r"'\u{d800}'"), "55296");
}

#[test]
fn wrong_escapes_point_at_the_escape() {
    assert_eq!(decode(r#""a\qb""#).1, "E10007 1:3 `\\q`\n");
    assert_eq!(decode(r#""\u12g""#).1, "E10008 1:2 `\\u12`\n");
    assert_eq!(decode(r#""\x100""#).1, "E10009 1:2 `\\x100`\n");
    assert_eq!(decode(r#""\u{d800}""#).1, "E10013 1:2 `\\u{d800}`\n");
    assert_eq!(decode("'ab'").1, "E10001 1:1 `'ab'`\n");
    assert_eq!(decode("''").1, "E10001 1:1 `''`\n");
}
