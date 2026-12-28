//! What the checks of modules have found, for later programs and for other sessions.
//!
//! Each result stands under a digest of everything that decides it.
//! So nobody has to ask whether it is still right: for another text it is not found.

use slag_base::digest::{Digest, digest};
use slag_base::{Code, Diag, Diags, Fix, Label, List, Loc, Map, Note, Severity, Span, Text};

/// With this every file of results begins, whichever version it comes from.
const NAME: &[u8] = b"slag checks\n";

/// The version of the checker, which `build.rs` finds out. Another one can find something else in the same text.
static VERSION: &[u8; 32] = include_bytes!(concat!(env!("OUT_DIR"), "/version"));

/// How many bytes of results there are at most. Otherwise a session, or the file of a host, would grow with every change of a source.
const MOST: usize = 1 << 20;

/// What was found in a module without mistakes.
#[derive(Default)]
pub(crate) struct Checked {
    /// The warnings. Their places are those of `Front::numbering`.
    pub messages: Diags,
    /// The texts in its functions.
    pub texts: List<Text>,
}

/// A [`Checked`] in bytes.
struct Known {
    result: List<u8>,
    /// The number of the last request that it was of use for.
    used: u64,
}

impl Known {
    /// How many bytes it takes among the saved ones, with its digest and its length.
    fn size(&self) -> usize {
        32 + 5 + self.result.len()
    }
}

#[derive(Default)]
pub(crate) struct Checks {
    known: Map<Digest, Known>,
    /// How many bytes all of them take.
    size: usize,
    requests: u64,
    /// The digest of the text of each file, with the number of the change that has brought this text.
    texts: Map<Text, (u32, Digest)>,
}

impl Checks {
    pub(crate) fn bytes(&self) -> usize {
        let Checks {
            known,
            size,
            requests: _,
            texts,
        } = self;
        let paths = texts.keys().map(Text::bytes).sum::<usize>();
        known.bytes() + size + texts.bytes() + paths
    }
    pub(crate) fn is_empty(&self) -> bool {
        self.known.is_empty()
    }
    /// Begins a request in a session that may hold so many bytes.
    pub(crate) fn begin(&mut self, limit: Option<u64>) {
        self.requests += 1;
        // A request must not fail because of something that only saves time.
        let part = limit.and_then(|l| usize::try_from(l / 8).ok());
        self.make_room(part.unwrap_or(MOST).min(MOST));
    }
    /// The digest of the text of a file. It is computed once for each change.
    pub(crate) fn digest_of(&mut self, path: &str, change: u32, text: &str) -> Digest {
        if let Some((known, d)) = self.texts.get(path)
            && *known == change
        {
            return *d;
        }
        let d = digest(text.as_bytes());
        self.texts.insert(Text::from(path), (change, d));
        d
    }
    /// Forgets the files, but not what is known about texts.
    pub(crate) fn forget_files(&mut self) {
        self.texts = Map::new();
    }
    pub(crate) fn find(&mut self, basis: &Digest) -> Option<Checked> {
        let known = self.known.get_mut(basis)?;
        known.used = self.requests;
        Checked::read(&known.result)
    }
    pub(crate) fn insert(&mut self, basis: Digest, result: List<u8>) {
        let used = self.requests;
        let new = Known { result, used };
        self.size += new.size();
        let old = self.known.insert(basis, new);
        self.size -= old.map_or(0, |k| k.size());
    }
    /// Forgets the results that were of no use for the longest time, if there are more bytes than this.
    fn make_room(&mut self, most: usize) {
        if self.size <= most {
            return;
        }
        let old = core::mem::take(&mut self.known);
        let mut all: List<(&Digest, &Known)> = old.iter().collect();
        all.sort_by_key(|(_, k)| core::cmp::Reverse(k.used));
        self.size = 0;
        for (basis, k) in all {
            // With some room left, this does not come again with the next result.
            if self.size + k.size() > most / 4 * 3 {
                break;
            }
            self.size += k.size();
            let (result, used) = (k.result.clone(), k.used);
            self.known.insert(*basis, Known { result, used });
        }
    }
    /// All results in bytes. Their order does not show how the session has come to them.
    pub(crate) fn save(&mut self) -> List<u8> {
        self.make_room(MOST);
        let mut all: List<(&Digest, &Known)> = self.known.iter().collect();
        all.sort_by_key(|(basis, _)| **basis);
        let mut out = Writer(List::from(NAME));
        out.0.extend_from_slice(VERSION);
        for (basis, k) in all {
            out.0.extend_from_slice(&basis.0);
            out.bytes(&k.result);
        }
        let sum = digest(&out.0);
        out.0.extend_from_slice(&sum.0);
        out.0
    }
    /// Adds the results that [`Checks::save`] has given. `false` when these are not such bytes, or come from another version.
    pub(crate) fn add(&mut self, saved: &[u8]) -> bool {
        let Some(all) = results_in(saved) else {
            return false;
        };
        for (basis, result) in all {
            if !self.known.contains_key(&basis) {
                self.insert(basis, List::from(result));
            }
        }
        true
    }
}

fn results_in(saved: &[u8]) -> Option<List<(Digest, &[u8])>> {
    let (all, sum) = saved.split_last_chunk::<32>()?;
    let results = all.strip_prefix(NAME)?.strip_prefix(VERSION)?;
    if digest(all).0 != *sum {
        return None;
    }
    let mut from = Reader(results);
    let mut out = List::new();
    while let Some((basis, rest)) = from.0.split_first_chunk::<32>() {
        from.0 = rest;
        out.push((Digest(*basis), from.bytes()?));
    }
    from.0.is_empty().then_some(out)
}

impl Checked {
    pub(crate) fn write(&self) -> List<u8> {
        let mut out = Writer(List::new());
        out.all(&self.texts, |out, t| out.text(t));
        out.number(self.messages.len() as u32);
        self.messages.iter().for_each(|d| out.message(d));
        out.0
    }
    /// `None` for bytes that [`Checked::write`] never gives. Whoever has made the sum over them can have made them, too.
    fn read(result: &[u8]) -> Option<Checked> {
        let mut from = Reader(result);
        let texts = from.all(Reader::text)?;
        let mut messages = Diags::new();
        from.all(Reader::message)?
            .into_iter()
            .for_each(|d| messages.push(d));
        from.0.is_empty().then_some(Checked { messages, texts })
    }
}

/// Every number takes as few bytes as it needs, so these bytes are the same on every machine.
struct Writer(List<u8>);

impl Writer {
    fn number(&mut self, mut n: u32) {
        while n >= 0x80 {
            self.0.push(n as u8 | 0x80);
            n >>= 7;
        }
        self.0.push(n as u8);
    }
    fn bytes(&mut self, bytes: &[u8]) {
        self.number(bytes.len() as u32);
        self.0.extend_from_slice(bytes);
    }
    fn text(&mut self, t: &str) {
        self.bytes(t.as_bytes());
    }
    fn span(&mut self, s: Span) {
        self.number(s.start.0);
        self.number(s.end.0);
    }
    fn all<T>(&mut self, items: &[T], one: impl Fn(&mut Writer, &T)) {
        self.number(items.len() as u32);
        items.iter().for_each(|i| one(self, i));
    }
    fn message(&mut self, d: &Diag) {
        let Diag {
            code,
            severity,
            message,
            labels,
            token,
            notes,
            help,
            fixes,
            // A module is checked before there is any target.
            targets: _,
        } = d;
        self.number(code.to_bits());
        self.number((*severity == Severity::Warning) as u32);
        self.text(message);
        self.all(labels, |out, l| {
            out.span(l.span);
            out.text(&l.text);
        });
        self.all(token.as_slice(), |out, s| out.span(*s));
        self.all(notes, |out, n| {
            out.all(n.code.as_slice(), |out, c| out.number(c.to_bits()));
            out.text(&n.message);
            out.span(n.span);
        });
        self.all(help, |out, t| out.text(t));
        self.all(fixes, |out, f| {
            out.span(f.span);
            out.text(&f.replacement);
        });
    }
}

/// Reads what a [`Writer`] has written. `None` for everything else.
struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn number(&mut self) -> Option<u32> {
        let mut n = 0;
        for shift in (0..32).step_by(7) {
            let (&b, rest) = self.0.split_first()?;
            self.0 = rest;
            n |= u32::from(b & 0x7f) << shift;
            if b < 0x80 {
                return Some(n);
            }
        }
        None
    }
    fn bytes(&mut self) -> Option<&'a [u8]> {
        let n = self.number()?;
        let (bytes, rest) = self.0.split_at_checked(n as usize)?;
        self.0 = rest;
        Some(bytes)
    }
    fn text(&mut self) -> Option<Text> {
        core::str::from_utf8(self.bytes()?).ok().map(Text::from)
    }
    fn span(&mut self) -> Option<Span> {
        Some(Span::new(Loc(self.number()?), Loc(self.number()?)))
    }
    fn code(&mut self) -> Option<Code> {
        self.number().map(Code::from_bits)
    }
    fn all<T>(&mut self, mut one: impl FnMut(&mut Self) -> Option<T>) -> Option<List<T>> {
        (0..self.number()?).map(|_| one(self)).collect()
    }
    fn message(&mut self) -> Option<Diag> {
        let code = self.code()?;
        let severity = match self.number()? {
            0 => Severity::Note,
            1 => Severity::Warning,
            _ => return None,
        };
        let message = self.text()?;
        let labels = self.all(|from| {
            let (span, text) = (from.span()?, from.text()?);
            Some(Label { span, text })
        })?;
        // The first one says where the message is.
        labels.first()?;
        Some(Diag {
            code,
            severity,
            message,
            labels,
            token: self.all(Reader::span)?.pop(),
            notes: self.all(|from| {
                Some(Note {
                    code: from.all(Reader::code)?.pop(),
                    message: from.text()?,
                    span: from.span()?,
                })
            })?,
            help: self.all(Reader::text)?,
            fixes: self.all(|from| {
                let (span, replacement) = (from.span()?, from.text()?);
                Some(Fix { span, replacement })
            })?,
            targets: List::new(),
        })
    }
}
