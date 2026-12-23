//! LLVM's bitstream: blocks of records, whose numbers take as many bits as they need.

use slag_base::{List, Map, list};

/// Reserved abbreviation numbers.
const END: u32 = 0;
const ENTER: u32 = 1;
const DEFINE: u32 = 2;
const PLAIN: u32 = 3;

/// The block that holds abbreviations for other blocks.
const BLOCK_INFO: u32 = 0;
const SET_BLOCK: u32 = 1;

/// Writes a stream without abbreviations, so every record takes the general form.
pub struct Writer {
    words: List<u32>,
    /// Bits that do not fill a word yet.
    rest: u64,
    used: u32,
    /// How many bits an abbreviation number takes in the block that is open.
    width: u32,
    /// The width outside of each open block, and where the length of the block goes.
    open: List<(u32, usize)>,
}

impl Writer {
    pub fn new() -> Writer {
        Writer {
            words: List::new(),
            rest: 0,
            used: 0,
            width: 2,
            open: List::new(),
        }
    }
    pub fn fixed(&mut self, value: u32, bits: u32) {
        debug_assert!(bits == 32 || value < 1 << bits);
        self.rest |= u64::from(value) << self.used;
        self.used += bits;
        if self.used >= 32 {
            self.words.push(self.rest as u32);
            self.rest >>= 32;
            self.used -= 32;
        }
    }
    /// Groups of `bits` bits, the highest of which says that another follows.
    pub fn vbr(&mut self, mut value: u64, bits: u32) {
        let more = 1u32 << (bits - 1);
        while value >= u64::from(more) {
            self.fixed((value as u32 & (more - 1)) | more, bits);
            value >>= bits - 1;
        }
        self.fixed(value as u32, bits);
    }
    fn align(&mut self) {
        if self.used > 0 {
            self.fixed(0, 32 - self.used);
        }
    }
    pub fn enter(&mut self, block: u32, width: u32) {
        self.fixed(ENTER, self.width);
        self.vbr(u64::from(block), 8);
        self.vbr(u64::from(width), 4);
        self.align();
        self.open.push((self.width, self.words.len()));
        self.words.push(0);
        self.width = width;
    }
    pub fn exit(&mut self) {
        self.fixed(END, self.width);
        self.align();
        if let Some((width, at)) = self.open.pop() {
            self.words[at] = (self.words.len() - at - 1) as u32;
            self.width = width;
        }
    }
    pub fn record(&mut self, code: u32, fields: &[u64]) {
        self.fixed(PLAIN, self.width);
        self.vbr(u64::from(code), 6);
        self.vbr(fields.len() as u64, 6);
        for &f in fields {
            self.vbr(f, 6);
        }
    }
    pub fn finish(mut self) -> List<u32> {
        self.align();
        self.words
    }
}

#[derive(Clone, Copy)]
enum Field {
    Literal(u64),
    Fixed(u32),
    Vbr(u32),
    /// The next field describes the elements.
    Array,
    /// Letters, digits, `.` and `_` in six bits.
    Char6,
    Blob,
}

type Abbreviation = List<Field>;

/// What the reader finds next.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Item {
    /// A block starts. The caller reads its items or skips it.
    Block(u32),
    /// A record. Its fields are in `Reader::fields`.
    Record(u32),
    /// The block that was entered last ends, or the stream does.
    End,
}

/// Reads a stream with any abbreviations. `None` stands for a broken stream everywhere.
pub struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
    width: u32,
    own: List<Abbreviation>,
    /// What is outside of each open block: the width and the abbreviations.
    open: List<(u32, List<Abbreviation>)>,
    /// The width and end of the block that `Item::Block` told about.
    next: Option<(u32, usize)>,
    info: Map<u32, List<Abbreviation>>,
    pub fields: List<u64>,
}

impl<'a> Reader<'a> {
    pub fn new(bytes: &'a [u8]) -> Reader<'a> {
        Reader {
            bytes,
            at: 0,
            width: 2,
            own: List::new(),
            open: List::new(),
            next: None,
            info: Map::new(),
            fields: List::new(),
        }
    }
    /// The size of the whole stream in bytes, which bounds everything it can ask for.
    pub fn len(&self) -> usize {
        self.bytes.len()
    }
    pub fn fixed(&mut self, bits: u32) -> Option<u64> {
        let mut out = 0;
        for i in 0..bits {
            let byte = *self.bytes.get(self.at >> 3)?;
            out |= u64::from(byte >> (self.at & 7) & 1) << i;
            self.at += 1;
        }
        Some(out)
    }
    fn vbr(&mut self, bits: u32) -> Option<u64> {
        let more = 1u64 << (bits - 1);
        let (mut out, mut shift) = (0u64, 0);
        loop {
            let v = self.fixed(bits)?;
            out |= (v & (more - 1)).checked_shl(shift).unwrap_or(0);
            if v & more == 0 {
                return Some(out);
            }
            shift += bits - 1;
        }
    }
    fn align(&mut self) {
        self.at = self.at.next_multiple_of(32);
    }
    /// The next item of the open block. A block that was told about and not entered is skipped.
    pub fn next(&mut self) -> Option<Item> {
        if let Some((_, end)) = self.next.take() {
            self.at = end;
        }
        loop {
            if self.open.is_empty() && self.at + 32 > self.bytes.len() * 8 {
                return Some(Item::End);
            }
            match self.fixed(self.width)? as u32 {
                END => {
                    self.align();
                    let (width, own) = self.open.pop()?;
                    self.width = width;
                    self.own = own;
                    return Some(Item::End);
                }
                ENTER => {
                    let block = self.vbr(8)? as u32;
                    let width = self.vbr(4)? as u32;
                    self.align();
                    let words = self.fixed(32)? as usize;
                    let end = self.at.checked_add(words.checked_mul(32)?)?;
                    if !(2..=32).contains(&width) || end > self.bytes.len() * 8 {
                        return None;
                    }
                    self.next = Some((width, end));
                    if block == BLOCK_INFO {
                        self.block_info()?;
                        continue;
                    }
                    return Some(Item::Block(block));
                }
                DEFINE => {
                    let a = self.abbreviation()?;
                    self.own.push(a);
                }
                PLAIN => {
                    let code = self.vbr(6)? as u32;
                    let n = self.vbr(6)?;
                    self.fields.clear();
                    for _ in 0..n {
                        let v = self.vbr(6)?;
                        self.fields.push(v);
                    }
                    return Some(Item::Record(code));
                }
                n => return self.abbreviated(n as usize - 4).map(Item::Record),
            }
        }
    }
    /// Enters the block that `next` told about.
    pub fn enter(&mut self, block: u32) -> Option<()> {
        let (width, _) = self.next.take()?;
        let own = self.info.get(&block).cloned().unwrap_or_default();
        self.open
            .push((self.width, core::mem::replace(&mut self.own, own)));
        self.width = width;
        Some(())
    }
    fn block_info(&mut self) -> Option<()> {
        self.enter(BLOCK_INFO)?;
        let mut block = None;
        loop {
            match self.fixed(self.width)? as u32 {
                END => {
                    self.align();
                    let (width, own) = self.open.pop()?;
                    self.width = width;
                    self.own = own;
                    return Some(());
                }
                DEFINE => {
                    let a = self.abbreviation()?;
                    self.info.get_or_insert_with(block?, List::new).push(a);
                }
                PLAIN => {
                    let code = self.vbr(6)? as u32;
                    let n = self.vbr(6)?;
                    for i in 0..n {
                        let v = self.vbr(6)?;
                        if i == 0 && code == SET_BLOCK {
                            block = Some(v as u32);
                        }
                    }
                }
                _ => return None,
            }
        }
    }
    fn abbreviation(&mut self) -> Option<Abbreviation> {
        let n = self.vbr(5)?;
        let mut out = list![];
        for _ in 0..n {
            if self.fixed(1)? == 1 {
                out.push(Field::Literal(self.vbr(8)?));
                continue;
            }
            out.push(match self.fixed(3)? {
                1 => Field::Fixed(self.vbr(5)? as u32),
                2 => Field::Vbr(self.vbr(5)? as u32),
                3 => Field::Array,
                4 => Field::Char6,
                5 => Field::Blob,
                _ => return None,
            });
        }
        // A field of no bits is a zero, and one of more than 64 bits does not exist.
        out.iter()
            .all(|f| !matches!(f, Field::Fixed(n) | Field::Vbr(n) if *n > 64))
            .then_some(out)
    }
    fn field(&mut self, f: Field) -> Option<u64> {
        Some(match f {
            Field::Literal(v) => v,
            Field::Fixed(n) => self.fixed(n)?,
            Field::Vbr(0) => 0,
            Field::Vbr(1) => return None,
            Field::Vbr(n) => self.vbr(n)?,
            Field::Char6 => {
                const CHARS: &[u8; 64] =
                    b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789._";
                u64::from(CHARS[self.fixed(6)? as usize])
            }
            Field::Array | Field::Blob => return None,
        })
    }
    fn abbreviated(&mut self, n: usize) -> Option<u32> {
        let a = self.own.get(n)?.clone();
        self.fields.clear();
        let mut code = None;
        let mut i = 0;
        while i < a.len() {
            match a[i] {
                Field::Array => {
                    let elem = *a.get(i + 1)?;
                    let len = self.vbr(6)?;
                    for _ in 0..len {
                        // An element of no bits would let a short stream ask for any amount of memory.
                        if matches!(elem, Field::Literal(_) | Field::Fixed(0) | Field::Vbr(0)) {
                            return None;
                        }
                        let v = self.field(elem)?;
                        self.fields.push(v);
                    }
                    i += 1;
                }
                Field::Blob => {
                    let len = self.vbr(6)?;
                    self.align();
                    for _ in 0..len {
                        let v = self.fixed(8)?;
                        self.fields.push(v);
                    }
                    self.align();
                }
                f => {
                    let v = self.field(f)?;
                    match code {
                        None => code = Some(v as u32),
                        Some(_) => self.fields.push(v),
                    }
                }
            }
            i += 1;
        }
        // The code can also be the first element of an array.
        match code {
            Some(c) => Some(c),
            None if self.fields.is_empty() => None,
            None => Some(self.fields.remove(0) as u32),
        }
    }
}
