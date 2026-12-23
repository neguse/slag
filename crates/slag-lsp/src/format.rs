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
    let mut args = vec![format!("--assume-filename={path}.cs")];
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
    let new = host.run(program, &args, folder_of(path), &document.text)?;
    let edits = compare(&document.text, &new)?;
    Some(
        edits
            .into_iter()
            .filter_map(|e| limit(e, document, task))
            .collect(),
    )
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

/// The gaps between words that differ. `None` when the words themselves do, because the program has then not understood the source.
fn compare(old: &str, new: &str) -> Option<Vec<Edit>> {
    let mut out = Vec::new();
    let (mut a, mut b) = (0, 0);
    loop {
        let gap = |text: &str, at: usize| {
            let rest = text[at..].trim_start_matches([' ', '\t', '\r', '\n']);
            text.len() - rest.len()
        };
        let (a_end, b_end) = (gap(old, a), gap(new, b));
        if old[a..a_end] != new[b..b_end] {
            out.push((a, a_end, new[b..b_end].to_string()));
        }
        (a, b) = (a_end, b_end);
        match (old[a..].chars().next(), new[b..].chars().next()) {
            (None, None) => return Some(out),
            (Some(x), Some(y)) if x == y => {
                a += x.len_utf8();
                b += y.len_utf8();
            }
            _ => return None,
        }
    }
}

/// An edit as far as the task allows it.
fn limit((start, end, mut new): Edit, document: &Document, task: Task) -> Option<Edit> {
    if end > task.end {
        return None;
    }
    let old = &document.text[start..end];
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
    fn only_gaps_between_words_change() {
        let edits = compare("int  a=1;\n\n}", "int a = 1;\n}").unwrap();
        let wanted = [(3, 5, " "), (6, 6, " "), (7, 7, " "), (9, 11, "\n")];
        assert_eq!(edits, wanted.map(|(a, b, t)| (a, b, t.to_string())));
        assert_eq!(compare("a b", "a c"), None);
        assert_eq!(compare("a", "a b"), None);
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
