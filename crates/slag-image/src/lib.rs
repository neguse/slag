//! Modules that have been read, as bytes.
//!
//! An image holds the tokens of modules after preprocessing, cut into parts, and an index of what each part declares.
//! A session takes a part out of it when somebody asks for a name or for the extensions of a type.
//! So starting a session costs the same for a library of any size, and a program only pays for what it uses.
//!
//! Tokens are kept instead of text because they need no macros and no search for names: the names have their numbers already.
//! Nothing that a check finds out is kept, so an image never says anything that depends on who asks.
//!
//! The bytes hold no pointers and are the same for every machine.
//! All numbers are little-endian, and reading damaged bytes gives nonsense but no panic.
#![no_std]
#![forbid(unsafe_code)]
#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

mod numbering;
mod write;

pub use numbering::Numbering;
pub use write::{File, Module, write};

use slag_base::names::FixedNames;
use slag_base::{Loc, Name};
use slag_syntax::{Dialect, Kind, NameClass, Options, Token, Tokens};

/// The start of every image. Another version of slag may number tokens differently, so the version is a part of it.
const MAGIC: &[u8; 8] = b"slag\0\0\0\x01";

/// The positions that a token takes. The longest punctuation has three characters, and one position stays free.
const WIDTH: u32 = 4;

/// What the sections hold, in their order.
#[derive(Clone, Copy)]
enum Section {
    Names,
    /// For each token of a part its position in `Tokens`, in as few bytes as the number needs.
    Stream,
    /// Different tokens: kind, flags and length in one word, then the name.
    Tokens,
    /// For each part the start in `Stream`, the number of tokens, the first mark and the number of marks.
    Parts,
    /// The token at which a declaration starts, the name of its file, and its line.
    Marks,
    /// For each module its name, the language version, the options, and a start and a number for each [`Table`].
    Modules,
    /// Sorted by name: the name, what it is with the number of parts, and a part or a position in `Lists`.
    Index,
    Lists,
}

const SECTIONS: usize = 8;

/// What the index of a module is about.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Table {
    /// The names that a module declares. What nobody can ask for by name, such as `import`, has the empty name.
    Declared,
    /// The names of the types that it extends. The empty name is for extensions of anything.
    Extended,
    /// The names in `[__magic("...")]` and those of semantics.
    Magic,
}

const TABLES: usize = 3;
const MODULE: usize = 3 + 2 * TABLES;

type Words = &'static [[u8; 4]];

/// Bytes that came from [`write`].
///
/// Names in it are numbers that only mean something in sessions whose names start with [`Image::names`].
#[derive(Clone, Copy, Debug)]
pub struct Image {
    names: FixedNames,
    stream: &'static [u8],
    tokens: Words,
    parts: Words,
    marks: Words,
    modules: Words,
    index: Words,
    lists: Words,
}

/// What the index says about a name.
#[derive(Clone, Copy, Debug)]
pub struct Entry {
    pub name: Name,
    pub class: NameClass,
    lists: Words,
    count: u32,
    at: u32,
}

impl Entry {
    /// The parts that make the declarations, in the order of the source.
    pub fn parts(&self) -> impl Iterator<Item = u32> + use<> {
        let (lists, at, one) = (self.lists, self.at, self.count == 1);
        // The number may be nonsense, so the end of the list ends it too.
        (0..self.count).map_while(move |i| match one {
            true => Some(at),
            false => word(lists, at.checked_add(i)? as usize),
        })
    }
}

fn word(words: Words, at: usize) -> Option<u32> {
    words.get(at).map(|w| u32::from_le_bytes(*w))
}

fn row<const N: usize>(words: Words, at: usize) -> Option<[u32; N]> {
    let row = words.get(at..at.checked_add(N)?)?;
    let mut out = [0; N];
    for (o, w) in out.iter_mut().zip(row) {
        *o = u32::from_le_bytes(*w);
    }
    Some(out)
}

impl Image {
    /// `None` when the bytes are no image, or that of another version.
    pub fn open(bytes: &'static [u8]) -> Option<Image> {
        let words = bytes.strip_prefix(MAGIC)?.as_chunks().0;
        let section = |s: Section| -> Option<&'static [u8]> {
            let [start, len] = row(words, s as usize * 2)?;
            let start = start as usize;
            bytes.get(start..start.checked_add(len as usize)?)
        };
        let table = |s: Section| section(s).map(|b| b.as_chunks().0);
        Some(Image {
            names: FixedNames::read(section(Section::Names)?)?,
            stream: section(Section::Stream)?,
            tokens: table(Section::Tokens)?,
            parts: table(Section::Parts)?,
            marks: table(Section::Marks)?,
            modules: table(Section::Modules)?,
            index: table(Section::Index)?,
            lists: table(Section::Lists)?,
        })
    }
    pub fn names(&self) -> FixedNames {
        self.names
    }
    /// A name in the bytes. Damaged ones may contain numbers that no name has.
    fn name(&self, number: u32) -> Name {
        match (number as usize) < self.names.len() {
            true => Name(number),
            false => Name::NONE,
        }
    }
    /// The names of the modules, in the order of their numbers.
    pub fn modules(&self) -> impl Iterator<Item = Name> + use<> {
        let image = *self;
        let modules = self.modules.as_chunks::<MODULE>().0.iter();
        modules.map(move |m| image.name(u32::from_le_bytes(m[0])))
    }
    /// How the text of a module was read.
    pub fn options(&self, module: usize) -> Options {
        let [_, version, bits] = row(self.modules, module * MODULE).unwrap_or_default();
        Options {
            version,
            glsl: bits & 1 != 0,
            hlsl: bits & 2 != 0,
            library: bits & 4 != 0,
            experimental: bits & 8 != 0,
            dialect: Dialect::NONE,
        }
    }
    fn rows(&self, module: usize, table: Table) -> Words {
        let at = module * MODULE + 3 + 2 * table as usize;
        let [start, count] = row(self.modules, at).unwrap_or_default();
        let range = (start as usize, count as usize * 3);
        let end = range.0.saturating_add(range.1);
        self.index.get(range.0..end).unwrap_or_default()
    }
    fn entry(&self, row: [u32; 3]) -> Entry {
        let [name, about, at] = row;
        Entry {
            name: self.name(name),
            class: NameClass {
                is_type: about & 1 != 0,
                is_generic: about & 2 != 0,
            },
            lists: self.lists,
            count: about >> 8,
            at,
        }
    }
    pub fn entries(&self, module: usize, table: Table) -> impl Iterator<Item = Entry> + use<> {
        let (image, rows) = (*self, self.rows(module, table));
        (0..rows.len() / 3).filter_map(move |i| Some(image.entry(row(rows, i * 3)?)))
    }
    pub fn find(&self, module: usize, table: Table, name: Name) -> Option<Entry> {
        let rows = self.rows(module, table);
        let (mut low, mut high) = (0, rows.len() / 3);
        while low < high {
            let middle = low.midpoint(high);
            let found = row(rows, middle * 3)?;
            match found[0].cmp(&name.0) {
                core::cmp::Ordering::Less => low = middle + 1,
                core::cmp::Ordering::Equal => return Some(self.entry(found)),
                core::cmp::Ordering::Greater => high = middle,
            }
        }
        None
    }
    /// The number of all parts of all modules.
    pub fn parts(&self) -> u32 {
        (self.parts.len() / 4) as u32
    }
    /// The number of positions that a part needs.
    pub fn len_of(&self, part: u32) -> usize {
        let [_, count, ..] = self.part(part);
        // Every token has at least one byte in the stream.
        (count as usize).min(self.stream.len()) * WIDTH as usize
    }
    /// Where the declarations of a part were written: an offset among its positions, the name of the file and the line.
    pub fn marks(&self, part: u32) -> impl Iterator<Item = (u32, Name, u32)> + use<> {
        let image = *self;
        let [_, _, first, count] = self.part(part);
        let rows = self.marks.as_chunks::<3>().0.iter();
        rows.skip(first as usize)
            .take(count as usize)
            .map(move |row| {
                let [token, file, line] = row.map(u32::from_le_bytes);
                (token.saturating_mul(WIDTH), image.name(file), line)
            })
    }
    fn part(&self, part: u32) -> [u32; 4] {
        row(self.parts, part as usize * 4).unwrap_or_default()
    }
    /// The tokens of a part, which gets the positions from `start` on.
    pub fn tokens(&self, part: u32, start: Loc) -> Tokens {
        let [first, count, ..] = self.part(part);
        let mut bytes = self.stream.get(first as usize..).unwrap_or_default().iter();
        // A damaged number does not take all memory.
        let count = (count as usize).min(bytes.len());
        let mut next = move || {
            let mut n = 0u32;
            for shift in (0..32).step_by(7) {
                let b = *bytes.next()?;
                n |= u32::from(b & 0x7f) << shift;
                if b < 0x80 {
                    break;
                }
            }
            row(self.tokens, n as usize * 2)
        };
        let token = |i: usize| {
            let end = [Kind::End as u32, 0];
            let [about, name] = if i < count { next() } else { None }.unwrap_or(end);
            Token {
                kind: *Kind::ALL.get(about as usize & 0xff).unwrap_or(&Kind::End),
                flags: (about >> 8) as u8,
                len: (about >> 16) as u16,
                text: self.name(name),
                loc: start.offset(i * WIDTH as usize),
            }
        };
        (0..=count).map(token).collect()
    }
}
