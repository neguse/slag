//! Words that the language itself gives a meaning at some places.

use super::About;
use slag_base::{Text, text};
use slag_ir::System;
use slag_syntax::SPELLINGS;

/// Words that can start or continue a declaration.
pub(super) const DECLARATIONS: &[&str] = &[
    "associatedtype",
    "cbuffer",
    "class",
    "const",
    "each",
    "enum",
    "expand",
    "export",
    "extension",
    "extern",
    "func",
    "functype",
    "get",
    "groupshared",
    "import",
    "in",
    "inout",
    "interface",
    "internal",
    "let",
    "namespace",
    "out",
    "override",
    "private",
    "property",
    "public",
    "ref",
    "set",
    "static",
    "struct",
    "tbuffer",
    "This",
    "throws",
    "typealias",
    "typedef",
    "typename",
    "uniform",
    "using",
    "var",
    "where",
    "__generic",
    "__init",
    "__subscript",
];

/// Words that can stand in the body of a function.
pub(super) const STATEMENTS: &[&str] = &[
    "as",
    "break",
    "case",
    "catch",
    "const",
    "continue",
    "default",
    "defer",
    "discard",
    "do",
    "each",
    "else",
    "enum",
    "expand",
    "false",
    "for",
    "func",
    "functype",
    "if",
    "in",
    "is",
    "let",
    "no_diff",
    "none",
    "nullptr",
    "return",
    "static",
    "struct",
    "switch",
    "this",
    "This",
    "throw",
    "true",
    "try",
    "typealias",
    "typedef",
    "using",
    "var",
    "while",
    "__target_switch",
];

/// What can stand after the colon behind a parameter, a field or the parameters of a function, besides the values of the hardware.
pub(super) const SEMANTICS: &[&str] = &["packoffset", "read", "register", "write"];

/// What the language says about a word that means nothing to the checker: an attribute or a semantic. `before` is the text in front of it.
pub(super) fn about(before: &str, word: &str) -> Option<About> {
    let before = before.trim_end();
    let is_name = |c: char| c.is_alphanumeric() || c == '_';
    if before.ends_with(':') && !before.ends_with("::") {
        let system = System::from_semantic(word.trim_end_matches(|c: char| c.is_ascii_digit()))?;
        return Some(About {
            code: text!("semantic {word}"),
            library: Some(text!(":{}", system.name())),
            ..About::default()
        });
    }
    let (before, space) = match before.strip_suffix("::") {
        Some(rest) => {
            let start = rest.trim_end_matches(is_name);
            (start.trim_end(), &rest[start.len()..])
        }
        None => (before, ""),
    };
    // `a[i]` looks the same, but there the checker knows what the word means.
    let is_attribute = before.ends_with('[')
        && !before
            .trim_end_matches(['[', ' '])
            .ends_with(|c: char| is_name(c) || c == ')');
    let name = match space {
        "" => Text::from(word),
        _ => text!("{space}::{word}"),
    };
    is_attribute.then(|| about_attribute(&name)).flatten()
}

fn about_attribute(written: &str) -> Option<About> {
    let other = SPELLINGS.iter().find(|s| s.0 == written);
    let name = other.map_or(written, |s| s.1);
    let mut known = slag_sema::attributes::attributes();
    let (name, _, _, places) = known.find(|a| a.0 == name)?;
    let mut remark = Text::from("It stands at ");
    for (i, place) in places.iter().enumerate() {
        remark.push_str(if i == 0 { "" } else { ", or at " });
        remark.push_str(place);
    }
    remark.push('.');
    Some(About {
        code: text!("attribute {written}"),
        remark,
        library: Some(text!("[{name}]")),
        ..About::default()
    })
}
