//! Diagnostics as records.
//!
//! A diagnostic is data, not text: editors and hosts read the fields, and only the last step turns them into a page.

use crate::{List, Loc, Map, Set, Sources, Span, Text};
use core::fmt::{self, Write};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Severity {
    Note,
    Warning,
    Error,
}

impl Severity {
    pub fn as_str(self) -> &'static str {
        match self {
            Severity::Note => "note",
            Severity::Warning => "warning",
            Severity::Error => "error",
        }
    }
}

/// The number of a diagnostic.
///
/// Numbers are those of upstream, so that tools and tests can tell what went wrong without reading the wording.
/// Problems that upstream does not know get numbers of slag's own, which are shown with an `S`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Code(u32);

const OWN: u32 = 1 << 31;

impl Code {
    pub const fn upstream(n: u32) -> Code {
        Code(n)
    }
    pub const fn own(n: u32) -> Code {
        Code(n | OWN)
    }
    /// For what somebody has asked to be told. There is nothing to look up or to turn off.
    pub const NONE: Code = Code(0);
    /// A construct that slag does not handle yet. It stops the compilation instead of producing wrong output.
    pub const UNSUPPORTED: Code = Code::own(1);
    /// Two parts of slag disagree. This is never the fault of the shader.
    pub const INTERNAL: Code = Code::own(2);
    /// The search for what the types conform to was given up, because it would not end.
    pub const NO_END: Code = Code::own(211);
    /// One number for both kinds, for messages that are saved.
    pub const fn to_bits(self) -> u32 {
        self.0
    }
    pub const fn from_bits(bits: u32) -> Code {
        Code(bits)
    }
    /// Whether the message is about the text and its names, and not about what the types can do.
    fn needs_no_types(self) -> bool {
        let is_own = self.0 & OWN != 0;
        match self.0 & !OWN {
            100..200 => is_own,
            30015 => true,
            // The first digit says which part of upstream has found it, and the third one knows the types.
            n => !is_own && n / 10_000 < 3,
        }
    }
}

impl fmt::Display for Code {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if *self == Code::NONE {
            Ok(())
        } else if self.0 & OWN != 0 {
            write!(f, "S{:04}", self.0 & !OWN)
        } else {
            write!(f, "E{:05}", self.0)
        }
    }
}

impl fmt::Debug for Code {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

/// A place and what is wrong there.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Label {
    pub span: Span,
    pub text: Text,
}

/// An additional remark, usually about another place.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Note {
    pub code: Option<Code>,
    pub message: Text,
    pub span: Span,
}

/// An edit that removes the problem. Applying it must give a source that compiles.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Fix {
    pub span: Span,
    pub replacement: Text,
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Diag {
    pub code: Code,
    pub severity: Severity,
    pub message: Text,
    /// The first label is the place to change. The others show what it conflicts with.
    pub labels: List<Label>,
    /// The token that programs are led to when the first label covers more, such as the operator of an expression.
    ///
    /// Upstream names only this token, so its tests can compare the places.
    pub token: Option<Span>,
    pub notes: List<Note>,
    pub help: List<Text>,
    pub fixes: List<Fix>,
    /// Indices of the targets of the request for which the problem was found. Empty means that it concerns all of them.
    pub targets: List<u32>,
}

impl Diag {
    /// The same message for a session in which everything is at another place.
    pub fn moved(&self, mut to: impl FnMut(Span) -> Span) -> Diag {
        let mut d = self.clone();
        let labels = d.labels.iter_mut().map(|l| &mut l.span);
        let notes = d.notes.iter_mut().map(|n| &mut n.span);
        let fixes = d.fixes.iter_mut().map(|f| &mut f.span);
        for span in labels.chain(&mut d.token).chain(notes).chain(fixes) {
            *span = to(*span);
        }
        d
    }
    pub fn bytes(&self) -> usize {
        let Diag {
            code: _,
            severity: _,
            message,
            labels,
            token: _,
            notes,
            help,
            fixes,
            targets,
        } = self;
        let lists = [
            message.bytes(),
            labels.bytes(),
            notes.bytes(),
            help.bytes(),
            fixes.bytes(),
            targets.bytes(),
        ];
        let labels = labels.iter().map(|l| l.text.bytes());
        let notes = notes.iter().map(|n| n.message.bytes());
        let help = help.iter().map(Text::bytes);
        let fixes = fixes.iter().map(|f| f.replacement.bytes());
        let texts = labels.chain(notes).chain(help).chain(fixes);
        lists.into_iter().chain(texts).sum()
    }
    pub fn new(severity: Severity, code: Code, span: Span, message: impl Into<Text>) -> Diag {
        Diag {
            code,
            severity,
            message: message.into(),
            labels: List::from([Label {
                span,
                text: Text::new(),
            }]),
            token: None,
            notes: List::new(),
            help: List::new(),
            fixes: List::new(),
            targets: List::new(),
        }
    }
    pub fn error(code: u32, span: Span, message: impl Into<Text>) -> Diag {
        Diag::new(Severity::Error, Code::upstream(code), span, message)
    }
    pub fn warning(code: u32, span: Span, message: impl Into<Text>) -> Diag {
        Diag::new(Severity::Warning, Code::upstream(code), span, message)
    }
    /// Reports a construct that slag does not handle yet.
    pub fn unsupported(span: Span, what: impl fmt::Display, help: impl Into<Text>) -> Diag {
        let mut message = Text::new();
        let _ = write!(message, "slag does not support {what} yet");
        Diag::new(Severity::Error, Code::UNSUPPORTED, span, message).help(help)
    }
    /// Reports something that a target does not have at all.
    ///
    /// Calling it unsupported would let people wait for a version of slag that cannot come.
    pub fn absent(span: Span, target: &str, what: impl fmt::Display) -> Diag {
        let mut message = Text::new();
        let _ = write!(message, "{target} has no {what}");
        Diag::error(55204, span, message)
    }
    pub fn token(mut self, span: Span) -> Diag {
        self.token = Some(span);
        self
    }
    /// Describes what is wrong at the primary place.
    pub fn here(mut self, text: impl Into<Text>) -> Diag {
        self.labels[0].text = text.into();
        self
    }
    pub fn label(mut self, span: Span, text: impl Into<Text>) -> Diag {
        self.labels.push(Label {
            span,
            text: text.into(),
        });
        self
    }
    pub fn note(mut self, span: Span, message: impl Into<Text>) -> Diag {
        self.notes.push(Note {
            code: None,
            message: message.into(),
            span,
        });
        self
    }
    pub fn note_code(mut self, code: u32, span: Span, message: impl Into<Text>) -> Diag {
        self.notes.push(Note {
            code: Some(Code::upstream(code)),
            message: message.into(),
            span,
        });
        self
    }
    pub fn help(mut self, text: impl Into<Text>) -> Diag {
        self.help.push(text.into());
        self
    }
    pub fn fix(mut self, span: Span, replacement: impl Into<Text>) -> Diag {
        self.fixes.push(Fix {
            span,
            replacement: replacement.into(),
        });
        self
    }
    /// Says that the place is read again because its file is included more than once, so that what it declares is there twice.
    pub fn read_again(self, sources: &Sources) -> Diag {
        let Some(file) = sources.find(self.span().start) else {
            return self;
        };
        self.here("this is read again, because the file is included more than once")
            .help("begin the file with '#pragma once', so that it is only read once")
            .fix(Span::at(sources.start_of(file), 0), "#pragma once\n")
    }
    pub fn span(&self) -> Span {
        self.labels[0].span
    }
}

/// The diagnostics of one computation.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Diags {
    items: List<Diag>,
    errors: usize,
}

impl Diags {
    pub fn new() -> Self {
        Diags::default()
    }
    pub fn bytes(&self) -> usize {
        let Diags { items, errors: _ } = self;
        items.bytes() + items.iter().map(Diag::bytes).sum::<usize>()
    }
    pub fn push(&mut self, d: Diag) {
        self.errors += (d.severity == Severity::Error) as usize;
        self.items.push(d);
    }
    /// Adds a way out to a message, because what follows its place has made one clear.
    ///
    /// `i` says how many messages there were before it. A trial that failed may have taken it out again.
    pub fn help_at(&mut self, i: usize, span: Span, text: Text) {
        if let Some(d) = self.items.get_mut(i).filter(|d| d.span() == span) {
            d.help.push(text);
        }
    }
    /// Changes each diagnostic, also how severe it is.
    pub fn change(&mut self, mut f: impl FnMut(&mut Diag)) {
        self.items.iter_mut().for_each(&mut f);
        self.truncate(self.items.len());
    }
    /// Gives places of a single character the whole word or operator that starts there.
    ///
    /// The stages after checking know for each instruction where the source asks for it, but not how long that is.
    pub fn widen(&mut self, sources: &Sources) {
        for d in self.items.iter_mut() {
            let labels = d.labels.iter_mut().map(|l| &mut l.span);
            let notes = d.notes.iter_mut().map(|n| &mut n.span);
            for span in labels.chain(notes).filter(|s| s.end.0 == s.start.0 + 1) {
                *span = sources.token(span.start);
            }
        }
    }
    /// Takes out the warnings with a number.
    pub fn remove(&mut self, warning: u32) {
        self.items
            .retain(|d| d.code != Code(warning) || d.severity != Severity::Warning);
    }
    pub fn append(&mut self, other: &mut Diags) {
        self.errors += other.errors;
        self.items.append(&mut other.items);
        other.errors = 0;
    }
    /// Adds what was found for one target of a request with `count` of them.
    ///
    /// What several targets have in common is kept once with all their numbers, and what all have in common without any.
    pub fn add_for_target(&mut self, found: Diags, target: u32, count: usize) {
        for mut d in found.items {
            let old = self.items.iter().position(|o| {
                d.targets.clone_from(&o.targets);
                *o == d
            });
            let Some(old) = old else {
                d.targets = match count {
                    0 | 1 => List::new(),
                    _ => List::from([target]),
                };
                self.push(d);
                continue;
            };
            let targets = &mut self.items[old].targets;
            if !targets.is_empty() && !targets.contains(&target) {
                targets.push(target);
                if targets.len() == count {
                    targets.clear();
                }
            }
        }
    }
    /// Forgets everything after the first `len` diagnostics.
    pub fn truncate(&mut self, len: usize) {
        self.items.truncate(len);
        let errors = |d: &&Diag| d.severity == Severity::Error;
        self.errors = self.items.iter().filter(errors).count();
    }
    /// Takes out everything after the first `len` diagnostics.
    pub fn split_off(&mut self, len: usize) -> Diags {
        let mut out = Diags::new();
        for d in &self.items[len..] {
            out.push(d.clone());
        }
        self.truncate(len);
        out
    }
    pub fn has_errors(&self) -> bool {
        self.errors > 0
    }
    pub fn errors(&self) -> usize {
        self.errors
    }
    pub fn len(&self) -> usize {
        self.items.len()
    }
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
    pub fn iter(&self) -> impl Iterator<Item = &Diag> {
        self.items.iter()
    }
    /// Orders by place and removes what a reader could not tell apart.
    ///
    /// The order in which questions were asked depends on what the session already knew, so it must not be visible.
    /// `file_rank` gives the position of a source in the order of inclusion.
    pub fn sorted(
        mut self,
        sources: &Sources,
        file_rank: impl Fn(crate::SourceId) -> u32,
    ) -> Diags {
        if self.items.iter().any(|d| d.code == Code::NO_END) {
            // Everything that this search did not find looks as if it were missing.
            self.items
                .retain(|d| d.code == Code::NO_END || d.code.needs_no_types());
        }
        // A macro can use another one many times, and a mistake in that one is a mistake in each of them.
        // The page shows none of these ways, but only the call in the file and the text with the mistake.
        let look = |d: &Diag| {
            let span = d.token.unwrap_or(d.span());
            let call = sources.visible(span);
            let place = (call != span).then(|| (call, sources.written(span)));
            place.map(|p| (d.code, d.message.clone(), d.targets.clone(), p))
        };
        let mut first: Map<_, Loc> = Map::new();
        for d in &self.items {
            if let Some(look) = look(d) {
                let start = d.span().start;
                let start = first.get(&look).map_or(start, |&s| s.min(start));
                first.insert(look, start);
            }
        }
        let is_first = |d: &Diag| look(d).is_none_or(|l| first.get(&l) == Some(&d.span().start));
        let mut seen = Set::new();
        let mut keyed: List<_> = self
            .items
            .into_iter()
            .filter(|d| is_first(d) && seen.insert(d.clone()))
            .map(|d| {
                let place = sources.place(sources.visible(d.span()).start);
                let key = place.map_or((0, 0), |p| (file_rank(p.source) + 1, p.offset));
                (key, d)
            })
            .collect();
        keyed.sort_by_key(|(key, _)| *key);
        // What the same edit solves is one mistake, and the first of the worst messages about it is enough.
        let mut worst: Map<_, Severity> = Map::new();
        let solution = |d: &Diag| (d.fixes.clone(), d.targets.clone());
        for (_, d) in keyed.iter().filter(|(_, d)| !d.fixes.is_empty()) {
            let severity = worst
                .get(&solution(d))
                .map_or(d.severity, |&s| s.max(d.severity));
            worst.insert(solution(d), severity);
        }
        // An error with the number and the place of a warning says what the warning leaves open.
        // That is so for every target when the warning names none.
        let what = |d: &Diag, targets: &List<u32>| (d.code, d.span(), targets.clone());
        let mut errors = Set::new();
        for (_, d) in keyed.iter().filter(|(_, d)| d.severity == Severity::Error) {
            errors.insert(what(d, &d.targets));
            errors.insert(what(d, &List::new()));
        }
        let mut told = Set::new();
        let mut out = Diags::new();
        for (_, d) in keyed {
            if d.severity == Severity::Warning && errors.contains(&what(&d, &d.targets)) {
                continue;
            }
            let is_worst = worst.get(&solution(&d)).is_none_or(|&s| s == d.severity);
            if d.fixes.is_empty() || is_worst && told.insert(solution(&d)) {
                out.push(d);
            }
        }
        out
    }
    pub fn clear(&mut self) {
        self.items.clear();
        self.errors = 0;
    }
}

/// One line per place, with tab-separated fields: number, kind, path, start line and column, end line and column, text.
///
/// This is the form that upstream prints for `-enable-machine-readable-diagnostics`.
/// Like there, a place in the text of a macro is one in its definition, while the page for people starts at the call.
pub fn render_rows(d: &Diag, sources: &Sources, out: &mut Text) {
    let mut row = |code: Option<Code>, kind: &str, span: Span, text: &str| {
        match code {
            Some(c) => _ = write!(out, "{c}"),
            None => out.push('E'),
        }
        let _ = write!(out, "\t{kind}\t");
        match (sources.place(span.start), sources.place(span.end)) {
            (Some(a), Some(b)) => {
                let (path, line) = sources.shown(&a);
                let end = sources.shown(&b).1;
                let _ = write!(
                    out,
                    "{path}\t{line}\t{}\t{end}\t{}\t",
                    sources.character(&a),
                    sources.character(&b).max(sources.character(&a))
                );
            }
            _ => out.push_str("\t0\t0\t0\t0\t"),
        }
        for c in text.chars() {
            out.push(if matches!(c, '\n' | '\t') { ' ' } else { c });
        }
        out.push('\n');
    };
    let place = d.token.unwrap_or(d.span());
    let first = sources.written(place);
    let code = (d.code != Code::NONE).then_some(d.code);
    row(code, d.severity.as_str(), first, &d.message);
    for (i, l) in d.labels.iter().enumerate() {
        let text = if l.text.is_empty() {
            &d.message
        } else {
            &l.text
        };
        let span = if i == 0 {
            first
        } else {
            sources.written(l.span)
        };
        row(code, "span", span, text);
    }
    // The first place is in the definition of the macro, which does not say which of its calls is wrong.
    let call = sources.visible(place);
    if call != first {
        row(code, "span", call, "in this macro call");
    }
    for n in &d.notes {
        row(n.code, "note", sources.written(n.span), &n.message);
    }
    // Upstream has no kind for advice and prints it as a note at the place of the message.
    // Without the place a program that reads the rows could not tell which message the advice belongs to.
    for h in &d.help {
        row(code, "note", first, h);
    }
}

/// The page a person reads.
pub fn render_page(d: &Diag, sources: &Sources, out: &mut Text) {
    let _ = match d.code {
        Code::NONE => writeln!(out, "{}: {}", d.severity.as_str(), d.message),
        code => writeln!(out, "{}[{code}]: {}", d.severity.as_str(), d.message),
    };
    let mut blocks: List<Block> = List::new();
    for (i, l) in d.labels.iter().enumerate() {
        add_mark(&mut blocks, sources, l.span, &l.text, i == 0);
        // For a place inside a macro, where the text was written in the definition.
        let written = sources.written(l.span);
        if i == 0 && written.start != sources.visible(l.span).start {
            let text = match sources.is_made(l.span) {
                true => "the macro makes it here",
                false => "in the macro defined here",
            };
            add_mark(&mut blocks, sources, written, text, false);
        }
    }
    for b in &blocks {
        draw(b, sources, out);
    }
    let mut before = None;
    for n in &d.notes {
        let _ = writeln!(out, "note: {}", n.message);
        // Two notes on one place, such as a candidate and what is wrong with it, need its line only once.
        if before.replace(n.span) == Some(n.span) {
            continue;
        }
        let mut blocks = List::new();
        // The lines of the primary place are above already.
        let shown = d.span();
        if n.span.start < shown.start || n.span.end > shown.end {
            add_mark(&mut blocks, sources, n.span, "", false);
        }
        for b in blocks.iter().filter(|b| !sources.get(b.source).is_library) {
            draw(b, sources, out);
        }
    }
    for h in &d.help {
        let _ = writeln!(out, "help: {h}");
    }
}

/// Marks that are shown together because they are in the same file.
struct Block<'a> {
    source: crate::SourceId,
    /// The name to show, which `#line` may have changed.
    path: &'a str,
    marks: List<Mark<'a>>,
}

struct Mark<'a> {
    line: u32,
    /// The numbers to show for the line and the column.
    shown: (u32, u32),
    column: u32,
    end: Option<u32>,
    text: &'a str,
    primary: bool,
}

fn add_mark<'a>(
    blocks: &mut List<Block<'a>>,
    sources: &'a Sources,
    span: Span,
    text: &'a str,
    primary: bool,
) {
    let span = if primary {
        sources.visible(span)
    } else {
        sources.written(span)
    };
    let Some(a) = sources.place(span.start) else {
        return;
    };
    let end = sources
        .place(span.end)
        .filter(|b| b.source == a.source && b.line == a.line)
        .map(|b| b.column);
    let (path, shown) = sources.shown(&a);
    let mark = Mark {
        line: a.line,
        shown: (shown, sources.character(&a)),
        column: a.column,
        end,
        text,
        primary,
    };
    match blocks.iter_mut().find(|b| b.source == a.source) {
        Some(b) => b.marks.push(mark),
        None => blocks.push(Block {
            source: a.source,
            path,
            marks: List::from([mark]),
        }),
    }
}

fn draw(block: &Block, sources: &Sources, out: &mut Text) {
    let width = block.marks.iter().map(|m| digits(m.shown.0)).max();
    let width = width.unwrap_or(1);
    let (path, (line, column)) = (block.path, block.marks[0].shown);
    let _ = writeln!(out, "{:width$}--> {path}:{line}:{column}", "");
    if sources.get(block.source).text.is_empty() {
        // There is nothing to quote from the library, of which only the tokens are kept.
        return;
    }
    let _ = writeln!(out, "{:width$} |", "");
    let mut lines: List<(u32, u32)> = block.marks.iter().map(|m| (m.line, m.shown.0)).collect();
    lines.sort_unstable();
    lines.dedup();
    let mut last = 0;
    for &(line, shown) in &lines {
        if last != 0 && line > last + 1 {
            let _ = writeln!(out, "{:width$} ...", "");
        }
        last = line;
        let text = sources.line_text(block.source, line);
        let mut cut: Option<(usize, usize)> = None;
        for m in block.marks.iter().filter(|m| m.line == line) {
            let at = (m.column as usize - 1).min(text.len());
            let end = m.end.map_or(text.len(), |e| e as usize - 1);
            let (from, to) = match cut {
                Some((from, to)) if from <= at && at < to.max(from + 1) => (from, to),
                _ => {
                    let (from, to) = part_around(text, at, end);
                    let [before, behind] = [from > 0, to < text.len()].map(dots);
                    let part = &text[from..to];
                    let _ = writeln!(out, "{shown:>width$} | {before}{part}{behind}");
                    (from, to)
                }
            };
            cut = Some((from, to));
            let _ = write!(out, "{:width$} | {:2$}", "", "", dots(from > 0).len());
            let mut under = 0;
            for (i, c) in text[from..to].char_indices() {
                if from + i < at {
                    // A tab has to stay a tab, or the marks do not line up with the text above.
                    let _ = match c {
                        '\t' => out.write_char('\t'),
                        c => write!(out, "{:1$}", "", width_of(c)),
                    };
                } else if from + i < end {
                    under += width_of(c);
                }
            }
            let c = if m.primary { '^' } else { '-' };
            for _ in 0..under.max(1) {
                out.push(c);
            }
            if !m.text.is_empty() {
                let _ = write!(out, " {}", m.text);
            }
            out.push('\n');
        }
    }
    let _ = writeln!(out, "{:width$} |", "");
}

/// What stands for a part of a line that is left out.
fn dots(is_cut: bool) -> &'static str {
    if is_cut { "..." } else { "" }
}

/// The part of a line to show for a mark on these bytes.
///
/// A program that a tool has written can be one line of a megabyte, which would push the message out of sight.
fn part_around(text: &str, at: usize, end: usize) -> (usize, usize) {
    const WIDEST: usize = 200;
    const AROUND: usize = 60;
    if text.chars().nth(WIDEST).is_none() {
        return (0, text.len());
    }
    let first = text[..at].char_indices().rev().take(AROUND).last();
    let end = end.clamp(at, text.len());
    let marked = text[at..end].chars().take(WIDEST - 2 * AROUND);
    let end = at + marked.map(char::len_utf8).sum::<usize>();
    let behind = text[end..].chars().take(AROUND);
    let to = end + behind.map(char::len_utf8).sum::<usize>();
    (first.map_or(at, |f| f.0), to)
}

fn digits(mut n: u32) -> usize {
    let mut d = 1;
    while n >= 10 {
        n /= 10;
        d += 1;
    }
    d
}

/// The columns of a terminal that the character takes.
///
/// Marks that belong to the character before them take none.
fn width_of(c: char) -> usize {
    match c as u32 {
        0x300..=0x36f | 0x3099 | 0x309a | 0x1ab0..=0x1aff | 0x1dc0..=0x1dff => 0,
        0x200b..=0x200f | 0x20d0..=0x20ff | 0xfe00..=0xfe0f | 0xfe20..=0xfe2f | 0xfeff => 0,
        0x1100..=0x115f | 0x2e80..=0xa4cf | 0xac00..=0xd7a3 | 0xf900..=0xfaff => 2,
        0xfe30..=0xfe6f | 0xff00..=0xff60 | 0xffe0..=0xffe6 => 2,
        0x1f300..=0x1faff | 0x20000..=0x3fffd => 2,
        _ => 1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Loc;

    fn sources() -> (Sources, Loc) {
        let mut s = Sources::new();
        let f = s.add_file("main.slang", Text::from("a\n\tb = 漢字 + cc;\n"));
        let start = s.start_of(f);
        (s, start)
    }

    #[test]
    fn rows_have_the_upstream_fields() {
        let (s, start) = sources();
        let d = Diag::error(30015, Span::at(start.offset(7), 6), "undefined identifier")
            .here("no 漢字")
            .note(Span::at(start, 1), "see\nthis")
            .help("declare it");
        let mut out = Text::new();
        render_rows(&d, &s, &mut out);
        assert_eq!(
            &*out,
            "E30015\terror\tmain.slang\t2\t6\t2\t8\tundefined identifier\n\
             E30015\tspan\tmain.slang\t2\t6\t2\t8\tno 漢字\n\
             E\tnote\tmain.slang\t1\t1\t1\t2\tsee this\n\
             E30015\tnote\tmain.slang\t2\t6\t2\t8\tdeclare it\n"
        );
    }

    #[test]
    fn rows_name_the_definition_of_a_macro_and_the_call() {
        let mut s = Sources::new();
        let f = s.add_file("main.slang", Text::from("#define M x+y\nz = M;"));
        let start = s.start_of(f);
        let call = Span::at(start.offset(18), 1);
        let body = s.add_macro(call, start.offset(10), 3);
        let d = Diag::error(30015, Span::at(body.offset(2), 1), "no y");
        let mut out = Text::new();
        render_rows(&d, &s, &mut out);
        assert_eq!(
            &*out,
            "E30015\terror\tmain.slang\t1\t13\t1\t14\tno y\n\
             E30015\tspan\tmain.slang\t1\t13\t1\t14\tno y\n\
             E30015\tspan\tmain.slang\t2\t5\t2\t6\tin this macro call\n"
        );
    }

    #[test]
    fn page_marks_line_up_under_wide_characters() {
        let (s, start) = sources();
        let d = Diag::error(
            30015,
            Span::at(start.offset(16), 2),
            "undefined identifier 'cc'",
        )
        .label(Span::at(start.offset(7), 6), "first operand")
        .help("declare it");
        let mut out = Text::new();
        render_page(&d, &s, &mut out);
        assert_eq!(
            &*out,
            "error[E30015]: undefined identifier 'cc'\n\
             \x20--> main.slang:2:11\n\
             \x20 |\n\
             2 | \tb = 漢字 + cc;\n\
             \x20 | \t           ^^\n\
             \x20 | \t    ---- first operand\n\
             \x20 |\n\
             help: declare it\n"
        );
    }

    #[test]
    fn a_long_line_is_cut_around_the_marks() {
        let mut s = Sources::new();
        let filler = "漢a ".repeat(100);
        let text = [&filler, "b = cc + d;", &filler, "e = f;", &filler].concat();
        let f = s.add_file("main.slang", Text::from(&*text));
        let at = |word: &str| {
            let k = text.find(word).unwrap();
            Span::at(s.start_of(f).offset(k), word.len())
        };
        let d = Diag::error(30015, at("cc"), "no 'cc'")
            .label(at("d;"), "near")
            .label(at("e = f"), "far");
        let mut page = Text::new();
        render_page(&d, &s, &mut page);
        let lines: List<&str> = page.lines().collect();
        assert!(lines.iter().all(|l| l.chars().count() < 200), "{page}");
        // A mark that is too far away gets a part of its own.
        let width = |t: &str| t.chars().map(width_of).sum::<usize>();
        for (part, mark, word, end) in [
            (3, 4, "cc", "^^"),
            (3, 5, "d;", "-- near"),
            (6, 7, "e = f", "----- far"),
        ] {
            assert_eq!(lines[part].matches("...").count(), 2, "{page}");
            let before = lines[part].split(word).next().unwrap();
            let blank = lines[mark].strip_suffix(end).unwrap();
            assert_eq!(width(before), width(blank), "{page}");
        }
    }

    #[test]
    fn marks_of_letters_take_no_room() {
        let mut s = Sources::new();
        let f = s.add_file("main.slang", Text::from("/* e\u{301} */ bb;"));
        let d = Diag::error(30015, Span::at(s.start_of(f).offset(10), 2), "no 'bb'");
        let (mut page, mut rows) = (Text::new(), Text::new());
        render_page(&d, &s, &mut page);
        render_rows(&d, &s, &mut rows);
        assert_eq!(
            &*page,
            "error[E30015]: no 'bb'\n\
             \x20--> main.slang:1:10\n\
             \x20 |\n\
             1 | /* e\u{301} */ bb;\n\
             \x20 |         ^^\n\
             \x20 |\n"
        );
        assert!(rows.starts_with("E30015\terror\tmain.slang\t1\t10\t1\t12\t"));
    }

    #[test]
    fn sorting_hides_the_order_of_discovery() {
        let (s, start) = sources();
        let a = Diag::error(1, Span::at(start, 1), "a");
        let b = Diag::error(2, Span::at(start.offset(3), 1), "b");
        let mut one = Diags::new();
        one.push(b.clone());
        one.push(a.clone());
        one.push(b.clone());
        let mut two = Diags::new();
        two.push(a);
        two.push(b);
        assert_eq!(one.sorted(&s, |_| 0), two.sorted(&s, |_| 0));
    }

    #[test]
    fn what_one_edit_solves_is_one_mistake() {
        let (s, start) = sources();
        let at = |n: usize| Span::at(start.offset(n), 1);
        let edit = |d: Diag| d.fix(at(0), "x");
        let mut all = Diags::new();
        for d in [
            edit(Diag::warning(1, at(0), "the same as 2")),
            edit(Diag::error(2, at(1), "stays")),
            edit(Diag::error(3, at(2), "the same as 2")),
            Diag::error(4, at(3), "has no edit"),
            Diag::error(5, at(4), "has another edit").fix(at(0), "y"),
        ] {
            all.push(d);
        }
        // What is wrong for another target only has to be said for that one, too.
        let mut other = Diags::new();
        other.push(edit(Diag::error(6, at(5), "for one target")));
        all.add_for_target(other, 1, 2);
        let codes = all.sorted(&s, |_| 0);
        let codes: List<_> = codes.iter().map(|d| d.code.0).collect();
        assert_eq!(&codes[..], [2, 4, 5, 6]);
    }
}
