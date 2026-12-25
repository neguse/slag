//! Messages about the sources, as records for editors and as text for people.

use crate::Target;
use slag_base::{Diag, Diags, List, Severity, Sources, Span, Text, text};

/// A part of a file. Lines and columns start at 1, and columns count bytes. The end is the place after the last character.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Place {
    /// Empty when the message has nothing to do with a file.
    pub path: Text,
    pub line: u32,
    pub column: u32,
    pub end_line: u32,
    pub end_column: u32,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Label {
    pub place: Place,
    /// Empty when the message itself says it.
    pub text: Text,
}

/// An edit that removes the problem.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Fix {
    pub place: Place,
    pub replacement: Text,
}

/// One message about the sources.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Message {
    pub severity: Severity,
    /// The number, such as `E30019`.
    pub code: Text,
    pub text: Text,
    /// The numbers of the targets for which it holds. Empty when it holds for all, or has nothing to do with targets.
    pub targets: List<u32>,
    /// Where an editor goes: one word or sign.
    pub place: Place,
    /// First what has to change, then what it conflicts with.
    pub labels: List<Label>,
    /// Remarks, often about other places.
    pub notes: List<Label>,
    /// How to solve the problem.
    pub help: List<Text>,
    pub fixes: List<Fix>,
    /// For people: the lines of the source with marks. Its columns count characters, as those of an editor do.
    pub page: Text,
    /// For programs: a line for each place, with fields that tabs separate. Its columns count characters, too.
    pub rows: Text,
}

pub(crate) fn place(sources: &Sources, span: Span) -> Place {
    // Whoever reads the message can change the call of a macro, and not what came out of it.
    let span = sources.visible(span);
    let (Some(a), Some(b)) = (sources.place(span.start), sources.place(span.end)) else {
        return Place::default();
    };
    let (path, line) = sources.shown(&a);
    Place {
        path: Text::from(path),
        line,
        column: a.column,
        end_line: sources.shown(&b).1,
        end_column: b.column,
    }
}

/// The edits that a message offers, with the paths and lines of the files themselves: whoever makes them does not know what `#line` calls a line.
///
/// Half of the edits would be worse than none.
fn fixes(d: &Diag, sources: &Sources) -> List<Fix> {
    let fix = |f: &slag_base::diag::Fix| {
        let span = sources.editable(f.span)?;
        let (a, b) = (sources.place(span.start)?, sources.place(span.end)?);
        Some(Fix {
            place: Place {
                path: sources.get(a.source).path.clone(),
                line: a.line,
                column: a.column,
                end_line: b.line,
                end_column: b.column,
            },
            replacement: f.replacement.clone(),
        })
    };
    let all = d.fixes.iter().map(fix);
    all.collect::<Option<List<_>>>().unwrap_or_default()
}

fn message(d: &Diag, sources: &Sources, targets: &[Target]) -> Message {
    let (mut rows, mut page) = (Text::new(), Text::new());
    slag_base::diag::render_rows(d, sources, &mut rows);
    slag_base::diag::render_page(d, sources, &mut page);
    for (i, t) in d.targets.iter().enumerate() {
        let before = if i == 0 { "note: only for " } else { ", " };
        page.push_str(before);
        page.push_str(targets.get(*t as usize).map_or("", Target::name));
    }
    if !d.targets.is_empty() {
        page.push('\n');
    }
    Message {
        severity: d.severity,
        code: text!("{}", d.code),
        text: d.message.clone(),
        targets: d.targets.clone(),
        place: place(sources, d.token.unwrap_or(d.span())),
        labels: d
            .labels
            .iter()
            .map(|l| Label {
                place: place(sources, l.span),
                text: l.text.clone(),
            })
            .collect(),
        notes: d
            .notes
            .iter()
            .map(|n| Label {
                place: place(sources, n.span),
                text: n.message.clone(),
            })
            .collect(),
        help: d.help.clone(),
        fixes: fixes(d, sources),
        page,
        rows,
    }
}

pub(crate) fn messages(diags: &Diags, sources: &Sources, targets: &[Target]) -> List<Message> {
    let all = diags.iter().map(|d| message(d, sources, targets));
    all.collect()
}
