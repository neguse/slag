//! Moves the text of a source with `clang-format`, which knows the style of the project.

use crate::Host;
use crate::document::Document;
use crate::files::folder_of;
use crate::settings::Settings;

/// Which part of a file moves, and how far.
#[derive(Clone, Copy)]
pub struct Task {
    /// The first and the last line, counted from 0. Without them it is the whole file.
    pub lines: Option<(usize, usize)>,
    /// Nothing behind this byte moves.
    pub end: usize,
    /// Text can go to another line.
    pub moves_lines: bool,
}

/// A piece of text that takes the place of another one, in bytes.
pub type Edit = (usize, usize, String);

/// The edits for a file. `None` when the machine has no program for it, or when the program fails.
pub fn edits(
    path: &str,
    document: &Document,
    task: Task,
    settings: &Settings,
    host: &mut dyn Host,
) -> Option<Vec<Edit>> {
    let program = match settings.format_program.as_str() {
        "" => "clang-format",
        program => program,
    };
    // It reads the brackets of an attribute best as C#.
    let mut args = vec![
        "--output-replacements-xml".to_string(),
        format!("--assume-filename={path}.cs"),
    ];
    if let Some((first, last)) = task.lines {
        args.push(format!("--lines={}:{}", first + 1, last + 1));
    }
    let style = match has_style(path, settings, host) {
        true => &settings.format_style,
        false => &settings.format_fallback,
    };
    if !style.is_empty() {
        args.push(format!("--style={style}"));
    }
    let said = host.run(program, &args, folder_of(path), &document.text)?;
    let edits = replacements(&said, document)?;
    let edits = edits.into_iter().filter_map(|e| limit(e, document, task));
    Some(edits.collect())
}

/// Whether the style that the user wants says something about this file.
fn has_style(path: &str, settings: &Settings, host: &mut dyn Host) -> bool {
    if settings.format_style != "file" {
        return true;
    }
    let mut folder = folder_of(path);
    while !folder.is_empty() {
        for name in [".clang-format", "_clang-format"] {
            if host.read(&format!("{folder}/{name}")).is_some() {
                return true;
            }
        }
        folder = folder_of(folder);
    }
    false
}

/// Reads `<replacement offset='3' length='1'>&#10;</replacement>`. `None` for anything that does not fit the text.
fn replacements(said: &str, document: &Document) -> Option<Vec<Edit>> {
    let mut out = Vec::new();
    for piece in said.split("<replacement ").skip(1) {
        let (head, rest) = piece.split_once('>')?;
        let (new, _) = rest.split_once("</replacement>")?;
        let number = |name: &str| {
            let (_, value) = head.split_once(name)?;
            value.split('\'').nth(1)?.parse::<usize>().ok()
        };
        let start = number("offset=")?;
        let end = start.checked_add(number("length=")?)?;
        document.text.get(start..end)?;
        out.push((start, end, unescaped(new)?));
    }
    Some(out)
}

fn unescaped(text: &str) -> Option<String> {
    let mut parts = text.split('&');
    let mut out = parts.next()?.to_string();
    for part in parts {
        let (name, rest) = part.split_once(';')?;
        out.push(match name {
            "lt" => '<',
            "gt" => '>',
            "amp" => '&',
            "quot" => '"',
            "apos" => '\'',
            _ => char::from_u32(name.strip_prefix('#')?.parse().ok()?)?,
        });
        out.push_str(rest);
    }
    Some(out)
}

/// An edit as far as the task allows it.
fn limit((start, end, mut new): Edit, document: &Document, task: Task) -> Option<Edit> {
    if end > task.end {
        return None;
    }
    let old = &document.text[start..end];
    // A comment with new line breaks needs all of its edits.
    let is_whole = task.moves_lines && task.end >= document.text.len();
    if !is_whole && !(old.trim().is_empty() && new.trim().is_empty()) {
        return None;
    }
    let before = document.text[..start].chars().next_back();
    let after = document.text[end..].chars().next();
    // Some styles put the end of a struct on a line of its own.
    if old.is_empty() && before == Some('}') && after == Some(';') {
        return None;
    }
    if !task.moves_lines && old.contains('\n') != new.contains('\n') {
        if old.contains('\n') || after == Some('}') || old == " " {
            return None;
        }
        new = " ".into();
    }
    Some((start, end, new))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_answer_of_the_program_is_read() {
        let d = Document::new("int  a;ä".into());
        let said = "<replacements xml:space='preserve'>\n<replacement offset='3' length='2'>&#10;// &lt;a&gt; &amp;</replacement>\n<replacement offset='7' length='0'></replacement>\n</replacements>";
        let wanted = vec![(3, 5, "\n// <a> &".to_string()), (7, 7, String::new())];
        assert_eq!(replacements(said, &d), Some(wanted));
        let outside = "<replacement offset='8' length='1'></replacement>";
        assert_eq!(
            replacements(outside, &d),
            None,
            "in the middle of a character"
        );
        assert_eq!(replacements("error: no style", &d), Some(vec![]));
    }

    #[test]
    fn lines_stay_where_they_are_unless_they_may_move() {
        let d = Document::new("a{b;}\n  c;".into());
        let keep = Task {
            lines: None,
            end: 99,
            moves_lines: false,
        };
        let at = |a, b, t: &str| limit((a, b, t.to_string()), &d, keep);
        assert_eq!(at(2, 2, "\n    "), Some((2, 2, " ".into())));
        assert_eq!(at(4, 4, "\n"), None, "in front of a bracket");
        assert_eq!(at(5, 8, " "), None);
        assert_eq!(at(5, 8, "\n"), Some((5, 8, "\n".into())));
        let until = Task { end: 5, ..keep };
        assert_eq!(limit((5, 8, "\n".into()), &d, until), None);
    }
}
