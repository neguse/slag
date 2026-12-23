//! Slang source inside of Markdown.
//!
//! Only blocks of code at the top level count, those without a language and those that name `slang`.

use slag_base::Text;

/// What the lines after the current one belong to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum State {
    /// Text, a heading, or nothing yet.
    Free,
    Paragraph,
    /// Code between fences.
    Fenced {
        mark: u8,
        len: usize,
        is_slang: bool,
    },
    /// Code because of its indentation.
    Indented,
    /// An element of HTML, which ends at an empty line, or after this text.
    Html(Option<&'static str>),
}

/// The source with everything outside of the code replaced by spaces, so that every place keeps its line and column.
pub fn code_of(text: &str) -> Text {
    let mut out = Text::new();
    let mut state = State::Free;
    // The column at which the content of the outermost list item starts.
    let mut item: Option<usize> = None;
    for line in text.split_inclusive('\n') {
        let body = line.trim_end_matches(['\n', '\r']);
        let end = &line[body.len()..];
        let (indent, rest) = indentation(body);
        let mut is_code = false;
        // A fence must be closed before anything else can begin.
        if let State::Fenced {
            mark,
            len,
            is_slang,
        } = state
        {
            let closes = indent < 4
                && fence(rest).is_some_and(|(m, n, info)| m == mark && n >= len && info.is_empty());
            if closes {
                state = State::Free;
            } else {
                is_code = is_slang;
            }
        } else if rest.is_empty() {
            match state {
                State::Indented | State::Html(Some(_)) => {}
                _ => state = State::Free,
            }
        } else if let State::Html(until) = state {
            if until.is_some_and(|u| rest.contains(u)) {
                state = State::Free;
            }
        } else if item.is_some_and(|at| indent >= at) {
            // It belongs to the list, and so does any code in it.
            state = State::Free;
        } else if indent >= 4 && state != State::Paragraph {
            item = None;
            state = State::Indented;
            is_code = true;
        } else if indent < 4
            && let Some((mark, len, info)) = fence(rest)
        {
            item = None;
            state = State::Fenced {
                mark,
                len,
                is_slang: matches!(info, "" | "slang"),
            };
        } else if indent < 4
            && let Some(width) = marker(rest, state == State::Paragraph)
        {
            item = Some(indent + width);
            state = State::Free;
        } else if indent < 4 && rest.starts_with('#') {
            item = None;
            state = State::Free;
        } else if indent < 4
            && state != State::Paragraph
            && let Some(until) = html(rest)
        {
            item = None;
            state = match until {
                Some(u) if rest.contains(u) => State::Free,
                until => State::Html(until),
            };
        } else {
            // A line without a mark goes on with the paragraph of a list item, which therefore stays open.
            if state != State::Paragraph {
                item = None;
            }
            state = State::Paragraph;
        }
        if is_code {
            out.push_str(body);
        } else {
            for b in body.bytes() {
                out.push(if b == b'\t' { '\t' } else { ' ' });
            }
        }
        out.push_str(end);
    }
    out
}

/// The column of the first visible character, and the text from there on.
fn indentation(line: &str) -> (usize, &str) {
    let mut at = 0;
    for (i, c) in line.char_indices() {
        match c {
            ' ' => at += 1,
            '\t' => at += 4 - at % 4,
            _ => return (at, line[i..].trim_end()),
        }
    }
    (at, "")
}

/// The character of a fence, its length and the words after it.
fn fence(rest: &str) -> Option<(u8, usize, &str)> {
    let mark = *rest.as_bytes().first()?;
    if !matches!(mark, b'`' | b'~') {
        return None;
    }
    let len = rest.bytes().take_while(|&b| b == mark).count();
    let info = rest[len..].trim();
    (len >= 3 && !(mark == b'`' && info.contains('`'))).then_some((mark, len, info))
}

/// The width of the mark that begins a list item, with the spaces after it.
fn marker(rest: &str, in_paragraph: bool) -> Option<usize> {
    let b = rest.as_bytes();
    let digits = b.iter().take_while(|c| c.is_ascii_digit()).count();
    let len = match b.get(digits) {
        Some(b'-' | b'+' | b'*') if digits == 0 => 1,
        Some(b'.' | b')') if (1..10).contains(&digits) => digits + 1,
        _ => return None,
    };
    // A line made of such marks alone is a rule or underlines a heading.
    let is_rule = digits == 0
        && b.iter().all(|c| *c == b[0] || c.is_ascii_whitespace())
        && b.iter().filter(|c| **c == b[0]).count() >= 3;
    if is_rule {
        return None;
    }
    let after = &rest[len..];
    let (spaces, text) = indentation(after);
    if text.is_empty() {
        return (!in_paragraph).then_some(len + 1);
    }
    if spaces == 0 || in_paragraph && digits > 0 && &rest[..digits] != "1" {
        return None;
    }
    Some(len + if spaces > 4 { 1 } else { spaces })
}

/// Whether a line begins HTML, and the text that ends it when that is not an empty line.
fn html(rest: &str) -> Option<Option<&'static str>> {
    let inner = rest.strip_prefix('<')?;
    if inner.starts_with("!--") {
        return Some(Some("-->"));
    }
    if inner.starts_with('?') {
        return Some(Some("?>"));
    }
    for (tag, end) in [
        ("pre", "</pre>"),
        ("script", "</script>"),
        ("style", "</style>"),
        ("textarea", "</textarea>"),
    ] {
        if inner
            .get(..tag.len())
            .is_some_and(|t| t.eq_ignore_ascii_case(tag))
        {
            return Some(Some(end));
        }
    }
    let name = inner.strip_prefix('/').unwrap_or(inner);
    name.starts_with(|c: char| c.is_ascii_alphabetic())
        .then_some(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The lines that are kept.
    fn kept(text: &str) -> Text {
        let out = code_of(text);
        assert_eq!(out.lines().count(), text.lines().count());
        let mut all = Text::new();
        for l in out.lines().filter(|l| !l.trim().is_empty()) {
            all.push_str(l.trim());
            all.push(';');
        }
        all
    }

    #[test]
    fn blocks_for_slang_and_without_a_language_are_code() {
        let text = "# T\n\nword\n```slang\nint a\n```\n```python\nno\n```\n~~~\nint b\n~~~\n";
        assert_eq!(kept(text).as_str(), "int a;int b;");
    }

    #[test]
    fn a_fence_needs_one_of_its_own_length_to_close() {
        let text = "````\n```\nint a\n````\nno\n```slang\nint b\n";
        assert_eq!(kept(text).as_str(), "```;int a;int b;");
    }

    #[test]
    fn code_inside_of_a_list_does_not_count() {
        let text = "- item\n\n  ```slang\n  no\n  ```\n\nend\n\n    int a\n";
        assert_eq!(kept(text).as_str(), "int a;");
    }

    #[test]
    fn a_paragraph_goes_on_with_an_indented_line() {
        assert_eq!(kept("word\n    no\n\n    int a\n").as_str(), "int a;");
    }

    #[test]
    fn comments_hide_code() {
        assert_eq!(
            kept("<!--\n```\nno\n```\n-->\n```\nint a\n```\n").as_str(),
            "int a;"
        );
    }

    #[test]
    fn places_stay_where_they_are() {
        let out = code_of("ab\n```slang\nint é;\n```\n");
        assert_eq!(out.as_str(), "  \n        \nint é;\n   \n");
    }
}
