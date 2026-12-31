//! Positions in source text, including text that macros produce.
//!
//! Every file and every macro expansion owns a range of one 32-bit position space.
//! A position is therefore a single number, and the chain of macro calls behind it can always be recovered.

use crate::{List, Shared, Table, Text, id};
use core::fmt;
use core::ops::Deref;

/// A position in the text of a session. Zero means that there is no position.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Loc(pub u32);

impl Loc {
    pub const NONE: Loc = Loc(0);
    /// Whether nobody knows the place.
    /// What works on programs that were read from text asks with the functions in [`crate::place`] instead.
    pub fn is_unknown(self) -> bool {
        self.0 == 0
    }
    pub fn offset(self, by: usize) -> Loc {
        if self.is_unknown() {
            self
        } else {
            Loc(self.0 + by as u32)
        }
    }
}

impl fmt::Debug for Loc {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "@{}", self.0)
    }
}

/// Text from `start` up to, but not including, `end`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Span {
    pub start: Loc,
    pub end: Loc,
}

impl Span {
    pub const NONE: Span = Span {
        start: Loc::NONE,
        end: Loc::NONE,
    };
    pub fn new(start: Loc, end: Loc) -> Span {
        Span { start, end }
    }
    pub fn at(start: Loc, len: usize) -> Span {
        Span {
            start,
            end: start.offset(len),
        }
    }
    /// The same as [`Loc::is_unknown`].
    pub fn is_unknown(self) -> bool {
        self.start.is_unknown()
    }
    /// The text from the start of `self` to the end of `other`.
    pub fn to(self, other: Span) -> Span {
        match (self.is_unknown(), other.is_unknown()) {
            (true, _) => other,
            (_, true) => self,
            _ => Span::new(self.start, other.end),
        }
    }
}

impl fmt::Debug for Span {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "@{}..{}", self.start.0, self.end.0)
    }
}

id!(SourceId);

#[derive(Clone, Debug)]
pub enum SourceKind {
    File,
    /// The body of a macro, copied to the place of a call.
    Macro {
        call: Span,
        body: Loc,
    },
    /// A token that `##` or `#` made out of others.
    Made {
        call: Span,
        from: Span,
    },
}

#[derive(Clone, Debug)]
pub struct Source {
    pub kind: SourceKind,
    base: u32,
    len: u32,
    /// The path as the host gave it. Empty for macros.
    pub path: Text,
    /// The text of a file or of a made token.
    pub text: Content,
    /// The file belongs to the compiler. Notes do not quote it, because nobody can change it.
    pub is_library: bool,
    lines: List<u32>,
    marks: List<LineMark>,
}

impl Source {
    /// How many positions it has, besides the one after its last character.
    pub fn size(&self) -> u32 {
        self.len
    }
}

/// The text of a source.
///
/// The host has given the files, and the session keeps them for later requests. So they are not copied.
#[derive(Clone, Debug)]
pub enum Content {
    Own(Text),
    Shared(Shared<Text>),
}

impl Content {
    /// The bytes that this owner has to count.
    pub fn bytes(&self) -> usize {
        match self {
            Content::Own(t) => t.bytes(),
            Content::Shared(t) => t.bytes(Text::bytes),
        }
    }
}

impl Deref for Content {
    type Target = str;
    fn deref(&self) -> &str {
        match self {
            Content::Own(t) => t,
            Content::Shared(t) => t,
        }
    }
}

impl From<Text> for Content {
    fn from(t: Text) -> Content {
        Content::Own(t)
    }
}

impl From<Shared<Text>> for Content {
    fn from(t: Shared<Text>) -> Content {
        Content::Shared(t)
    }
}

/// The effect of a `#line` directive on the text after it.
#[derive(Clone, Debug)]
struct LineMark {
    offset: u32,
    line: u32,
    path: Option<Text>,
}

/// A position as a person reads it. Lines and columns start at 1, and columns count bytes.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Place {
    pub source: SourceId,
    pub offset: u32,
    pub line: u32,
    pub column: u32,
}

#[derive(Clone, Default, Debug)]
pub struct Sources {
    items: Table<SourceId, Source>,
    next: u32,
}

impl Sources {
    pub fn new() -> Self {
        Sources {
            items: Table::new(),
            next: 1,
        }
    }
    fn push(&mut self, kind: SourceKind, len: usize, path: Text, text: Content) -> SourceId {
        let base = self.next.max(1);
        // One position is left free after each range so that the end of one is not the start of the next.
        self.next = base.saturating_add(len as u32).saturating_add(1);
        let mut lines = List::new();
        if matches!(kind, SourceKind::File) {
            lines.push(0);
            let b = text.as_bytes();
            for (i, c) in b.iter().enumerate() {
                let end = *c == b'\n' || (*c == b'\r' && b.get(i + 1) != Some(&b'\n'));
                if end {
                    lines.push(i as u32 + 1);
                }
            }
        }
        self.items.push(Source {
            kind,
            base,
            len: len as u32,
            path,
            text,
            lines,
            is_library: false,
            marks: List::new(),
        })
    }
    pub fn add_file(&mut self, path: &str, text: impl Into<Content>) -> SourceId {
        let text = text.into();
        self.push(SourceKind::File, text.len(), Text::from(path), text)
    }
    /// Reserves positions for a part of the library of which only the tokens are kept.
    ///
    /// Each mark says which line of which file the text from an offset on comes from.
    pub fn add_part<'a>(
        &mut self,
        len: usize,
        marks: impl Iterator<Item = (u32, &'a str, u32)>,
    ) -> Loc {
        let id = self.push(SourceKind::File, len, Text::new(), Text::new().into());
        let s = &mut self.items[id];
        s.is_library = true;
        for (offset, path, line) in marks {
            let path = Some(Text::from(path));
            s.marks.push(LineMark { offset, line, path });
        }
        Loc(s.base)
    }
    pub fn add_library(&mut self, path: &str, text: Text) -> SourceId {
        let id = self.add_file(path, text);
        self.items[id].is_library = true;
        id
    }
    /// Reserves positions for the body of a macro, which is `len` bytes long at `body`.
    pub fn add_macro(&mut self, call: Span, body: Loc, len: usize) -> Loc {
        let id = self.push(
            SourceKind::Macro { call, body },
            len,
            Text::new(),
            Text::new().into(),
        );
        Loc(self.items[id].base)
    }
    pub fn add_made(&mut self, call: Span, from: Span, text: Text) -> Loc {
        let id = self.push(
            SourceKind::Made { call, from },
            text.len(),
            Text::new(),
            text.into(),
        );
        Loc(self.items[id].base)
    }
    /// Says whether the position space still has room. A request that uses it up has reached its size limit.
    pub fn is_full(&self) -> bool {
        self.next > u32::MAX / 2
    }
    pub fn get(&self, id: SourceId) -> &Source {
        &self.items[id]
    }
    pub fn ids(&self) -> impl Iterator<Item = SourceId> + use<> {
        self.items.ids()
    }
    pub fn start_of(&self, id: SourceId) -> Loc {
        Loc(self.items[id].base)
    }
    pub fn find(&self, loc: Loc) -> Option<SourceId> {
        if loc.is_unknown() {
            return None;
        }
        let i = self
            .items
            .as_slice()
            .partition_point(|s| s.base <= loc.0)
            .checked_sub(1)?;
        let s = &self.items.as_slice()[i];
        (loc.0 <= s.base + s.len).then_some(SourceId(i as u32))
    }
    /// Where the characters were written, which for macro text is inside the definition.
    pub fn spelling(&self, mut loc: Loc) -> Loc {
        while let Some(s) = self.find(loc).map(|id| &self.items[id]) {
            match s.kind {
                SourceKind::File => break,
                SourceKind::Macro { body, .. } => loc = body.offset((loc.0 - s.base) as usize),
                SourceKind::Made { from, .. } => loc = from.start,
            }
        }
        loc
    }
    /// The place in a file that a user would point at, which for macro text is the outermost call.
    pub fn visible(&self, span: Span) -> Span {
        Span::new(
            self.outermost(span.start, false),
            self.outermost(span.end, true),
        )
    }
    /// The same span when its text can be changed there, because all of it is in one file.
    ///
    /// What a macro made has no such place: its definition is also the text of its other calls, and a call is more than what came out of it.
    pub fn editable(&self, span: Span) -> Option<Span> {
        let id = self.find(span.start)?;
        let s = &self.items[id];
        let is_file = matches!(s.kind, SourceKind::File) && !s.is_library;
        (is_file && self.find(self.last(span.start, span.end)) == Some(id)).then_some(span)
    }
    /// The place where the text of a span was written, which for macro text is in the definition.
    ///
    /// A span whose ends come from different expansions grows until both are in the same text.
    pub fn written(&self, span: Span) -> Span {
        let (mut start, mut end) = (span.start, span.end);
        while let (Some(a), Some(b)) = (self.find(start), self.find(self.last(start, end))) {
            // An expansion begins after everything that it came out of, so the later one is the inner one.
            let inner = &self.items[a.max(b)];
            match inner.kind {
                SourceKind::File => break,
                SourceKind::Macro { body, .. } if a == b => {
                    let at = |l: Loc| body.offset((l.0 - inner.base) as usize);
                    return Span::new(at(start), at(end));
                }
                SourceKind::Made { from, .. } if a == b => return from,
                SourceKind::Macro { call, .. } | SourceKind::Made { call, .. } => {
                    if a >= b {
                        start = call.start;
                    }
                    if b >= a {
                        end = call.end;
                    }
                }
            }
        }
        Span::new(start, end)
    }
    /// Whether a macro makes the text at the start of a span, as `##` does, so that nobody finds it in a file.
    pub fn is_made(&self, span: Span) -> bool {
        let id = self.find(span.start);
        id.is_some_and(|id| matches!(self.items[id].kind, SourceKind::Made { .. }))
    }
    /// The last character of a span, or its place if it has none.
    ///
    /// The end can be in front of the start, when only one of them is in the text of a macro.
    fn last(&self, start: Loc, end: Loc) -> Loc {
        match start == end {
            true => start,
            false => Loc(end.0.saturating_sub(1)),
        }
    }
    fn outermost(&self, mut loc: Loc, end: bool) -> Loc {
        // The end of a span is one past its last character, which may be one past a macro's range.
        let probe = |l: Loc| if end && l.0 > 1 { Loc(l.0 - 1) } else { l };
        while let Some(s) = self.find(probe(loc)).map(|id| &self.items[id]) {
            match s.kind {
                SourceKind::File => break,
                SourceKind::Macro { call, .. } | SourceKind::Made { call, .. } => {
                    loc = if end { call.end } else { call.start }
                }
            }
        }
        loc
    }
    /// The calls that produced a position, innermost first.
    pub fn calls(&self, mut loc: Loc) -> List<Span> {
        let mut out = List::new();
        while let Some(s) = self.find(loc).map(|id| &self.items[id]) {
            match s.kind {
                SourceKind::File => break,
                SourceKind::Macro { call, .. } | SourceKind::Made { call, .. } => {
                    out.push(call);
                    loc = call.start;
                }
            }
        }
        out
    }
    pub fn place(&self, loc: Loc) -> Option<Place> {
        let source = self.find(loc)?;
        let s = &self.items[source];
        let offset = loc.0 - s.base;
        let line = s.lines.partition_point(|&l| l <= offset).max(1);
        let start = s.lines.get(line - 1).copied().unwrap_or(0);
        // The offsets in a part of the library say nothing about its lines.
        let has_columns = !(s.is_library && s.text.is_empty());
        Some(Place {
            source,
            offset,
            line: line as u32,
            column: if has_columns { offset - start + 1 } else { 1 },
        })
    }
    /// The column to show, which counts characters as upstream and most editors do. A tab is one character.
    pub fn character(&self, place: &Place) -> u32 {
        let start = place.offset + 1 - place.column;
        let text = &self.items[place.source].text;
        let before = text.get(start as usize..place.offset as usize);
        before.map_or(place.column, |t| t.chars().count() as u32 + 1)
    }
    /// The path and line to show, which `#line` may have changed.
    pub fn shown(&self, place: &Place) -> (&str, u32) {
        let s = &self.items[place.source];
        let i = s.marks.partition_point(|m| m.offset <= place.offset);
        let Some(m) = i.checked_sub(1).map(|i| &s.marks[i]) else {
            return (&s.path, place.line);
        };
        let from = s.lines.partition_point(|&l| l <= m.offset) as u32;
        let path = s.marks[..i].iter().rev().find_map(|m| m.path.as_deref());
        let line = m.line.saturating_add(place.line - from);
        (path.unwrap_or(&s.path), line)
    }
    /// Records that the line starting after `loc` is called `line`, and optionally that the file is called `path`.
    pub fn set_line(&mut self, loc: Loc, line: u32, path: Option<Text>) {
        if let Some(p) = self.place(loc) {
            let s = &mut self.items[p.source];
            // The directive names the line after it.
            let offset = s
                .lines
                .get(p.line as usize)
                .copied()
                .unwrap_or(s.text.len() as u32);
            // A file that is read twice passes the same directive twice, and the marks have to stay in order.
            let at = s.marks.partition_point(|m| m.offset < offset);
            if s.marks.get(at).is_some_and(|m| m.offset == offset) {
                s.marks.remove(at);
            }
            s.marks.insert(at, LineMark { offset, line, path });
        }
    }
    /// The text of a line, without its line break.
    pub fn line_text(&self, source: SourceId, line: u32) -> &str {
        let s = &self.items[source];
        let at = |i: usize| s.lines.get(i).map_or(s.text.len(), |&l| l as usize);
        s.text[at(line as usize - 1)..at(line as usize)].trim_end_matches(['\n', '\r'])
    }
    /// The characters of a span, or nothing when its ends are in different texts.
    pub fn text(&self, span: Span) -> &str {
        let Some(id) = self.find(span.start) else {
            return "";
        };
        let s = &self.items[id];
        let from = span.start.0 - s.base;
        // What a macro made can end in the text around it, which is in front, or in the text of a later macro.
        let Some(len) = span.end.0.checked_sub(span.start.0) else {
            return "";
        };
        if from + len > s.len {
            return "";
        }
        match s.kind {
            SourceKind::Macro { body, .. } => {
                self.text(Span::at(body.offset(from as usize), len as usize))
            }
            _ => s
                .text
                .get(from as usize..(from + len) as usize)
                .unwrap_or(""),
        }
    }
    /// The word that starts at a place, or one character.
    pub fn word_at(&self, at: Loc) -> Span {
        let is_word = |n: usize| {
            let text = self.text(Span::at(at, n));
            text.len() == n && text.ends_with(|c: char| c.is_alphanumeric() || c == '_')
        };
        let len = (1..).take_while(|&n| is_word(n)).last();
        Span::at(at, len.unwrap_or(1))
    }
    /// The first word of a span, or its first character when no word starts there. An operator that fills the span stays whole.
    pub fn first_word(&self, span: Span) -> Span {
        let text = self.text(span);
        if text.chars().all(|c| "+-*/%&|^<>=!".contains(c)) {
            return span;
        }
        let is_word = |c: char| c.is_alphanumeric() || c == '_';
        let len = match text.find(|c| !is_word(c)) {
            Some(0) => text.chars().next().map_or(0, char::len_utf8),
            Some(n) => n,
            None => return span,
        };
        Span::at(span.start, len)
    }
    /// The word or operator that starts at a place.
    pub fn token(&self, at: Loc) -> Span {
        let Some(id) = self.find(at) else {
            return Span::at(at, 1);
        };
        let rest = self.items[id].base + self.items[id].len - at.0;
        let text = self.text(Span::at(at, rest as usize));
        let is_word = |c: char| c.is_alphanumeric() || c == '_';
        let is_operator = |c: char| "+-*/%&|^<>=!".contains(c);
        let first = text.chars().next().unwrap_or(' ');
        let len = |fits: &dyn Fn(char) -> bool| text.find(|c| !fits(c)).unwrap_or(text.len());
        let len = if is_word(first) {
            len(&is_word)
        } else if is_operator(first) {
            len(&is_operator)
        } else {
            1
        };
        Span::at(at, len.max(1))
    }
    /// The first token after a span, or nothing when a comment comes first.
    pub fn token_after(&self, span: Span) -> Option<Span> {
        let id = self.find(span.end)?;
        let rest = self.items[id].base + self.items[id].len - span.end.0;
        let text = self.text(Span::at(span.end, rest as usize));
        let gap = text.len() - text.trim_start().len();
        let is_token = !text[gap..].is_empty() && !text[gap..].starts_with(['/', '\\']);
        is_token.then(|| self.token(span.end.offset(gap)))
    }
    pub fn bytes(&self) -> usize {
        let Sources { items, next: _ } = self;
        items.bytes()
            + self
                .items
                .as_slice()
                .iter()
                .map(|s| s.text.bytes() + s.lines.bytes() + s.path.bytes() + s.marks.bytes())
                .sum::<usize>()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text;

    #[test]
    fn a_text_has_both_ends_in_one_place() {
        let mut s = Sources::new();
        let f = s.add_file("a.slang", Text::from("A 6 B 2 A&B;"));
        let at = |a: usize, b: usize| Span::new(s.start_of(f).offset(a), s.start_of(f).offset(b));
        let (six, two, uses) = (at(2, 3), at(6, 7), at(8, 12));
        let call = |k: usize| Span::at(uses.start.offset(k), 1);
        let (a, b) = (call(0), call(2));
        let a = s.add_macro(a, six.start, 1);
        let b = s.add_macro(b, two.start, 1);
        let both = |x: Loc, y: Loc| Span::new(x, y.offset(1));
        assert_eq!(s.text(uses), "A&B;");
        assert_eq!(s.text(both(a, a)), "6");
        assert_eq!(s.text(both(a, b)), "");
        // The semicolon stands in the file, in front of what the macros made.
        assert_eq!(s.text(both(a, uses.start.offset(3))), "");
        assert_eq!(s.text(both(uses.start, b)), "");
        assert_eq!(s.text(s.written(both(a, b))), "A&B");
    }
    #[test]
    fn finds_lines_and_columns() {
        let mut s = Sources::new();
        let f = s.add_file("a.slang", Text::from("ab\ncd\r\nef"));
        let at = |s: &Sources, o: usize| {
            let p = s.place(s.start_of(f).offset(o)).unwrap();
            (p.line, p.column)
        };
        assert_eq!(at(&s, 0), (1, 1));
        assert_eq!(at(&s, 3), (2, 1));
        assert_eq!(at(&s, 8), (3, 2));
        assert_eq!(at(&s, 9), (3, 3));
        assert_eq!(s.line_text(f, 2), "cd");
    }

    #[test]
    fn macro_text_points_at_the_call_and_at_the_definition() {
        let mut s = Sources::new();
        let f = s.add_file("a.slang", Text::from("#define M x+y\nz = M;"));
        let start = s.start_of(f);
        let call = Span::at(start.offset(18), 1);
        let body = s.add_macro(call, start.offset(10), 3);
        let y = Span::at(body.offset(2), 1);
        assert_eq!(s.text(y), "y");
        assert_eq!(s.visible(y), call);
        assert_eq!(s.spelling(y.start), start.offset(12));
        assert_eq!(s.written(y), Span::at(start.offset(12), 1));
        assert_eq!((s.editable(y), s.editable(call)), (None, Some(call)));
        assert_eq!(s.editable(Span::new(call.start, y.end)), None);
        // From the text of the macro to what follows the call.
        let more = Span::new(y.start, start.offset(20));
        assert_eq!(s.written(more), Span::new(call.start, start.offset(20)));
    }

    #[test]
    fn line_directives_change_what_is_shown() {
        let mut s = Sources::new();
        let f = s.add_file("a.slang", Text::from("a\n#line 10 \"b.h\"\nc\nd"));
        let start = s.start_of(f);
        s.set_line(start.offset(2), 10, Some(Text::from("b.h")));
        let p = s.place(start.offset(19)).unwrap();
        assert_eq!(p.line, 4);
        assert_eq!(s.shown(&p), ("b.h", 11));
        let p = s.place(start).unwrap();
        assert_eq!(s.shown(&p), ("a.slang", 1));
    }

    #[test]
    fn a_part_without_text_has_places() {
        let mut s = Sources::new();
        let marks = [(0, "a.slang", 7), (8, "b.slang", 3)];
        let start = s.add_part(12, marks.into_iter());
        let shown = |s: &Sources, o: usize| {
            let p = s.place(start.offset(o)).unwrap();
            text!("{:?} {}", s.shown(&p), p.column)
        };
        assert_eq!(&*shown(&s, 4), "(\"a.slang\", 7) 1");
        assert_eq!(&*shown(&s, 8), "(\"b.slang\", 3) 1");
        assert_eq!(s.text(Span::at(start, 3)), "");
    }

    #[test]
    fn a_file_may_be_read_again() {
        let mut s = Sources::new();
        let f = s.add_file("a.slang", Text::from("#line 10\na\n#line 50\nb"));
        let start = s.start_of(f);
        for _ in 0..2 {
            s.set_line(start, 10, None);
            s.set_line(start.offset(11), 50, None);
        }
        let a = s.place(start.offset(9)).unwrap();
        assert_eq!(s.shown(&a), ("a.slang", 10));
        let b = s.place(start.offset(20)).unwrap();
        assert_eq!(s.shown(&b), ("a.slang", 50));
    }
}
