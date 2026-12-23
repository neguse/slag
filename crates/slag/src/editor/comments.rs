//! The comments of a source that belong to a declaration, as Markdown.
//!
//! One empty line can be between them. A single line at the top of a file is about the file.

use slag_base::{List, Text};

/// The comment right before a declaration, or for something short the one behind it on its line.
///
/// `start` and `end` are the places where the declaration starts and ends.
pub(super) fn about(source: &str, start: usize, end: usize, is_short: bool) -> Text {
    let before = before(source, start);
    match before.is_empty() && is_short {
        true => behind(source, end),
        false => before,
    }
}

/// The text of a comment as Markdown, without what stands in front of its lines.
pub fn markdown(comment: &str) -> Text {
    format(comment.lines())
}

fn before(source: &str, start: usize) -> Text {
    let Some(head) = source.get(..start) else {
        return Text::new();
    };
    // What stands between the start of the line and the declaration does not matter.
    let mut rest = match head.rfind('\n') {
        Some(at) => &head[..at],
        None => return Text::new(),
    };
    if let Some((before, line)) = rest.rsplit_once('\n')
        && is_blank(line)
    {
        rest = before;
    }
    let mut lines: List<&str> = List::new();
    let mut is_top = false;
    loop {
        let (before, line) = rest.rsplit_once('\n').unwrap_or(("", rest));
        let line = line.trim_end();
        if line.trim_start().starts_with("//") {
            lines.push(line.trim_start());
            if !rest.contains('\n') {
                is_top = true;
                break;
            }
            rest = before;
            continue;
        }
        if lines.is_empty() && line.ends_with("*/") {
            let open = rest.rfind("/*").unwrap_or(rest.len());
            let is_alone = rest[..open].rsplit('\n').next().is_some_and(is_blank);
            if is_alone {
                return block(&rest[open..]);
            }
        }
        break;
    }
    if is_top && lines.len() == 1 {
        return Text::new();
    }
    let lines: List<&str> = lines.into_iter().rev().collect();
    line_comments(&lines)
}

fn is_blank(line: &str) -> bool {
    line.trim().is_empty()
}

fn behind(source: &str, end: usize) -> Text {
    let rest = source.get(end..).unwrap_or_default();
    let line = rest.lines().next().unwrap_or_default();
    let line = line.trim_start_matches([' ', '\t', ',', ';']).trim_end();
    if line.starts_with("//") {
        line_comments(&[line])
    } else if line.starts_with("/*") && line.ends_with("*/") {
        block(line)
    } else {
        Text::new()
    }
}

fn line_comments(lines: &[&str]) -> Text {
    let texts = lines.iter().map(|l| {
        let l = l.trim_start_matches('/');
        l.strip_prefix(['!', '<']).unwrap_or(l)
    });
    let texts: List<&str> = texts.collect();
    let indent = |l: &str| l.len() - l.trim_start().len();
    let first = texts.first().map_or(0, |l| indent(l));
    format(texts.iter().map(|l| &l[indent(l).min(first)..]))
}

fn block(comment: &str) -> Text {
    let text = comment.trim_start_matches('/').trim_start_matches('*');
    let text = text.trim_end().trim_end_matches('/').trim_end_matches('*');
    // Many people write a star in front of every line.
    let has_stars = text.lines().count() > 1
        && text
            .lines()
            .skip(1)
            .all(|l| is_blank(l) || l.trim_start().starts_with('*'));
    // Markdown takes text for code when it starts four blanks from the left. The first line starts behind the bracket.
    let indents = text.lines().skip(1).filter(|l| !is_blank(l));
    let indents = indents.map(|l| l.len() - l.trim_start().len());
    let indent = indents.min().filter(|&n| n > 3).unwrap_or(0);
    format(text.lines().enumerate().map(|(i, l)| match has_stars {
        true => {
            let l = l.trim_start().trim_start_matches('*');
            l.strip_prefix(' ').unwrap_or(l)
        }
        false if i == 0 => l,
        false => l.get(indent..).unwrap_or_default(),
    }))
}

/// Puts the texts about parameters and results behind the others.
fn format<'a>(lines: impl Iterator<Item = &'a str>) -> Text {
    #[derive(Clone, Copy, PartialEq)]
    enum At {
        Text,
        Param,
        Result,
        Hidden,
    }
    let (mut text, mut params, mut result) = (Text::new(), Text::new(), Text::new());
    let mut at = At::Text;
    for line in lines {
        let line = line.trim_end();
        let command = line.trim_start();
        let command = command.strip_prefix(['@', '\\']).unwrap_or_default();
        let (word, rest) = command
            .split_once(|c: char| c.is_whitespace())
            .unwrap_or((command, ""));
        let rest = rest.trim_start();
        // The direction, as in `@param[out] x`.
        let word = word.split('[').next().unwrap_or(word);
        let mut line = line;
        match word {
            "param" | "tparam" => {
                at = At::Param;
                let (name, about) = rest
                    .split_once(|c: char| c.is_whitespace())
                    .unwrap_or((rest, ""));
                params.push_str("- `");
                params.push_str(name);
                params.push_str("`: ");
                line = about.trim_start();
            }
            "return" | "returns" | "result" => {
                at = At::Result;
                line = rest;
            }
            "brief" | "details" | "remarks" | "remark" | "note" => {
                at = At::Text;
                line = rest;
            }
            "see" | "sa" => {
                at = At::Text;
                text.push_str("\nSee ");
                line = rest;
            }
            "example" => {
                at = At::Text;
                text.push_str("\n**Example**\n\n");
                line = rest;
            }
            // They sort the pages of a manual.
            "category" | "internal" | "experimental" | "ingroup" | "deprecated" => at = At::Hidden,
            _ if is_blank(line) && at != At::Text => {
                at = At::Text;
                continue;
            }
            _ => {}
        }
        let out = match at {
            At::Text => &mut text,
            At::Param => &mut params,
            At::Result => &mut result,
            At::Hidden => continue,
        };
        if is_blank(line) && (out.is_empty() || out.ends_with("\n\n")) {
            continue;
        }
        out.push_str(line);
        // Two spaces at the end of a line keep Markdown from joining it with the next one.
        out.push_str(if is_blank(line) { "\n" } else { "  \n" });
    }
    text.truncate(text.trim_end_matches('\n').len());
    if !text.is_empty() {
        text.push('\n');
    }
    for (title, part) in [("Parameters", params), ("Returns", result)] {
        if !part.is_empty() {
            text.push_str("\n**");
            text.push_str(title);
            text.push_str("**\n\n");
            text.push_str(&part);
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(source: &str) -> Text {
        let at = source.find("int").unwrap_or(0);
        let end = source.find(';').unwrap_or(source.len());
        about(source, at, end, true)
    }

    #[test]
    fn lines_right_before_a_declaration_belong_to_it() {
        assert_eq!(&*of("// far\n\n// near\n//\nint x;"), "near  \n");
        assert_eq!(&*of("/// a\n///  b\nint x; // c"), "a  \n b  \n");
        assert_eq!(&*of("// only"), "");
        assert_eq!(&*of("/// one\n\nint x;"), "", "a line about the file");
        assert_eq!(&*of("\n// first\n\nint x;"), "first  \n");
        assert_eq!(&*of("// far\n\n\nint x;"), "");
    }

    #[test]
    fn a_comment_on_the_same_line_belongs_to_something_short() {
        assert_eq!(&*of("int x; // c"), "c  \n");
        assert_eq!(&*of("int x; /* c */ int y;"), "");
    }

    #[test]
    fn stars_in_front_of_lines_are_no_text() {
        assert_eq!(&*of("/** a\n * b\n */\nint x;"), "a  \nb  \n");
        assert_eq!(&*of("/* a\n   b\n*/\nint x;"), " a  \n   b  \n");
        assert_eq!(&*of("/**\n    a\n      b\n*/\nint x;"), "a  \n  b  \n");
    }

    #[test]
    fn parameters_and_results_get_their_own_parts() {
        let text = of("/// Adds.\n/// @param[in] a One.\n/// @return The sum.\nint x;");
        let wanted = "Adds.  \n\n**Parameters**\n\n- `a`: One.  \n\n**Returns**\n\nThe sum.  \n";
        assert_eq!(&*text, wanted);
    }
}
