//! The file with the cases.

use slag::base::digest::{Digest, digest};
use std::collections::HashMap;

const START: &[u8] = b"slag cases 1\n";

/// What came out of a command line.
#[derive(Clone, PartialEq, Debug)]
pub struct Digests {
    pub exit: u8,
    pub out: Digest,
    pub error: Digest,
    /// The files that were written, in this order.
    pub files: Vec<(String, Digest)>,
}

/// A file that was asked for.
#[derive(Clone, PartialEq, Debug)]
pub struct Read {
    pub path: String,
    /// Paths with the same number lead to the same file.
    pub identity: usize,
    /// The position among the contents of the bundle. `None` if there was no such file.
    pub content: Option<usize>,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Case {
    pub args: Vec<String>,
    pub reads: Vec<Read>,
    pub wanted: Digests,
}

/// Cases with the files that they need. Many cases read the same files, so each content is kept once.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Bundle {
    pub contents: Vec<Vec<u8>>,
    pub cases: Vec<Case>,
}

fn put(out: &mut Vec<u8>, n: usize) {
    out.extend((n as u32).to_le_bytes());
}

fn put_bytes(out: &mut Vec<u8>, bytes: &[u8]) {
    put(out, bytes.len());
    out.extend(bytes);
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (a, b) = self.0.split_at_checked(n)?;
        self.0 = b;
        Some(a)
    }
    fn number(&mut self) -> Option<usize> {
        let bytes = self.take(4)?.try_into().ok()?;
        Some(u32::from_le_bytes(bytes) as usize)
    }
    fn bytes(&mut self) -> Option<&'a [u8]> {
        let n = self.number()?;
        self.take(n)
    }
    fn text(&mut self) -> Option<String> {
        String::from_utf8(self.bytes()?.to_vec()).ok()
    }
    fn digest(&mut self) -> Option<Digest> {
        Some(Digest(self.take(32)?.try_into().ok()?))
    }
    fn list<T>(&mut self, mut one: impl FnMut(&mut Self) -> Option<T>) -> Option<Vec<T>> {
        (0..self.number()?).map(|_| one(self)).collect()
    }
}

impl Bundle {
    /// Adds a case. `reads` has the paths with their contents and what tells the files apart.
    pub fn add(
        &mut self,
        args: Vec<String>,
        reads: Vec<(String, Option<Vec<u8>>, String)>,
        wanted: Digests,
    ) {
        let mut known: Vec<String> = Vec::new();
        let mut kept = Vec::new();
        for (path, content, identity) in reads {
            // The real path says where the desktop had the file, which nobody needs to know.
            let at = known.iter().position(|k| *k == identity);
            let identity = at.unwrap_or_else(|| {
                known.push(identity);
                known.len() - 1
            });
            let content = content.map(|c| {
                self.contents.push(c);
                self.contents.len() - 1
            });
            kept.push(Read {
                path,
                identity,
                content,
            });
        }
        self.cases.push(Case {
            args,
            reads: kept,
            wanted,
        });
    }
    /// Takes over the cases of another bundle.
    pub fn append(&mut self, other: Bundle) {
        let start = self.contents.len();
        self.contents.extend(other.contents);
        for mut c in other.cases {
            for r in &mut c.reads {
                r.content = r.content.map(|i| i + start);
            }
            self.cases.push(c);
        }
    }
    /// Keeps each content and each case once.
    pub fn tidy(&mut self) {
        let mut known = HashMap::new();
        let mut contents = Vec::new();
        let mut moved = Vec::new();
        for c in std::mem::take(&mut self.contents) {
            moved.push(*known.entry(digest(&c)).or_insert_with(|| {
                contents.push(c);
                contents.len() - 1
            }));
        }
        self.contents = contents;
        for r in self.cases.iter_mut().flat_map(|c| &mut c.reads) {
            r.content = r.content.map(|i| moved[i]);
        }
        let key = |c: &Case| (c.args.clone(), format!("{:?}", c.reads));
        self.cases.sort_by_cached_key(key);
        self.cases.dedup_by_key(|c| key(c));
    }

    pub fn write(&self) -> Vec<u8> {
        let mut out = START.to_vec();
        put(&mut out, self.contents.len());
        for c in &self.contents {
            put_bytes(&mut out, c);
        }
        put(&mut out, self.cases.len());
        for c in &self.cases {
            put(&mut out, c.args.len());
            for a in &c.args {
                put_bytes(&mut out, a.as_bytes());
            }
            put(&mut out, c.reads.len());
            for r in &c.reads {
                put_bytes(&mut out, r.path.as_bytes());
                put(&mut out, r.identity);
                put(&mut out, r.content.map_or(0, |i| i + 1));
            }
            put(&mut out, c.wanted.exit as usize);
            out.extend(c.wanted.out.0);
            out.extend(c.wanted.error.0);
            put(&mut out, c.wanted.files.len());
            for (path, d) in &c.wanted.files {
                put_bytes(&mut out, path.as_bytes());
                out.extend(d.0);
            }
        }
        out
    }
    /// `None` when these bytes are not a bundle.
    pub fn read(bytes: &[u8]) -> Option<Bundle> {
        let mut r = Reader(bytes);
        if r.take(START.len())? != START {
            return None;
        }
        let contents = r.list(|r| Some(r.bytes()?.to_vec()))?;
        let cases = r.list(|r| {
            Some(Case {
                args: r.list(Reader::text)?,
                reads: r.list(|r| {
                    Some(Read {
                        path: r.text()?,
                        identity: r.number()?,
                        content: r.number()?.checked_sub(1),
                    })
                })?,
                wanted: Digests {
                    exit: r.number()? as u8,
                    out: r.digest()?,
                    error: r.digest()?,
                    files: r.list(|r| Some((r.text()?, r.digest()?)))?,
                },
            })
        })?;
        let known = |r: &Read| r.content.is_none_or(|i| i < contents.len());
        let is_whole = cases.iter().flat_map(|c| &c.reads).all(known);
        (is_whole && r.0.is_empty()).then_some(Bundle { contents, cases })
    }
}
