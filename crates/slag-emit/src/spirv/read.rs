//! Takes a SPIR-V binary apart with the help of the grammar tables.

use super::grammar::{self, KINDS, MANY, OPTIONAL, PATTERNS, SETS, kind};
use super::names::{fp_encoding, op};
use super::{HEADER, MAGIC};
use slag_base::{List, Map, Text, text};

/// The name that starts at a place of the names table.
pub fn name(at: u16) -> &'static str {
    let rest = &grammar::NAMES[at as usize..];
    &rest[..rest.find('\n').unwrap_or(rest.len())]
}

/// A row of a table: the name and the operands that follow.
#[derive(Clone, Copy)]
pub struct Row {
    pub name: &'static str,
    pub pattern: u16,
}

fn find(rows: &[(u32, u16, u16)], number: u32) -> Option<Row> {
    let i = rows.binary_search_by_key(&number, |r| r.0).ok()?;
    Some(Row {
        name: name(rows[i].1),
        pattern: rows[i].2,
    })
}

pub fn op_row(number: u32) -> Option<Row> {
    find(&grammar::OPS, number)
}

fn values_of(kind: u8) -> &'static [(u32, u16, u16)] {
    let (start, end, _) = KINDS[kind as usize];
    &grammar::ENUMS[start as usize..end as usize]
}

pub fn is_mask(kind: u8) -> bool {
    KINDS[kind as usize].2
}

pub fn is_enum(kind: u8) -> bool {
    !values_of(kind).is_empty()
}

/// The row of an enumerant. For a mask, `value` has at most one bit.
pub fn enum_row(kind: u8, value: u32) -> Option<Row> {
    find(values_of(kind), value)
}

/// The number and the operands of the enumerant with this name.
pub fn enum_named(kind: u8, wanted: &str) -> Option<(u32, u16)> {
    named(values_of(kind), wanted)
}

fn named(rows: &[(u32, u16, u16)], wanted: &str) -> Option<(u32, u16)> {
    let r = rows.iter().find(|r| name(r.1) == wanted)?;
    Some((r.0, r.2))
}

/// The number and the operands of the instruction with this name, without its `Op`.
pub fn op_named(wanted: &str) -> Option<(u32, u16)> {
    named(&grammar::OPS, wanted)
}

pub fn ext_named(set: Set, wanted: &str) -> Option<(u32, u16)> {
    named(ext_rows(set), wanted)
}

/// An imported set of extended instructions. `None` stands for a set whose instructions are not known but have no effect.
pub type Set = Option<u8>;

pub fn set_of(import: &str) -> Option<Set> {
    let known = SETS.iter().position(|&(at, is_prefix, ..)| {
        let n = name(at);
        n == import || is_prefix && import.starts_with(n)
    });
    match known {
        Some(i) => Some(Some(i as u8)),
        None => import.starts_with("NonSemantic.").then_some(None),
    }
}

/// Whether instructions of the set never change what the module does. Such sets may grow, so unknown instructions are fine.
pub fn is_nonsemantic(set: Set) -> bool {
    set.is_none_or(|s| name(SETS[s as usize].0).starts_with("NonSemantic."))
}

fn ext_rows(set: Set) -> &'static [(u32, u16, u16)] {
    set.map_or(&[], |s| {
        let (.., start, end) = SETS[s as usize];
        &grammar::EXTS[start as usize..end as usize]
    })
}

pub fn ext_row(set: Set, number: u32) -> Option<Row> {
    find(ext_rows(set), number)
}

/// The operands still to come, the next one last.
#[derive(Default)]
pub struct Pending(List<(u8, u8)>);

impl Pending {
    pub fn clear(&mut self) {
        self.0.clear();
    }
    /// Puts a list of operands before those that are already expected.
    pub fn push(&mut self, pattern: u16) {
        self.push_from(pattern, 0);
    }
    /// The same without the first operands.
    pub fn push_from(&mut self, pattern: u16, skip: usize) {
        let at = pattern as usize;
        let items = &PATTERNS[at + 1..at + 1 + PATTERNS[at] as usize];
        let start = self.0.len();
        let mut quantifier = 0;
        for &i in items {
            if i == OPTIONAL || i == MANY {
                quantifier = i;
            } else {
                self.0.push((quantifier, i));
                quantifier = 0;
            }
        }
        self.0[start..].reverse();
        let len = self.0.len();
        self.0.truncate(len - skip);
    }
    pub fn push_many(&mut self, kind: u8) {
        self.0.push((MANY, kind));
    }
    /// The next operand, when there is something left to read. Repeated and paired operands are taken apart.
    pub fn next(&mut self) -> Option<u8> {
        let (quantifier, k) = self.0.pop()?;
        if quantifier == MANY {
            self.0.push((MANY, k));
        }
        let (first, second) = match k {
            kind::PairIdRefIdRef => (kind::IdRef, kind::IdRef),
            kind::PairIdRefLiteralInteger => (kind::IdRef, kind::LiteralInteger),
            kind::PairLiteralIntegerIdRef => (kind::LiteralContextDependentNumber, kind::IdRef),
            k => return Some(k),
        };
        self.0.push((0, second));
        Some(first)
    }
    pub fn peek(&self) -> Option<u8> {
        self.0.last().map(|p| p.1)
    }
    /// Whether an instruction may end here.
    pub fn is_done(&self) -> bool {
        self.0.last().is_none_or(|p| p.0 != 0)
    }
}

/// How the bits of a literal are to be read.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Number {
    Int {
        signed: bool,
        bits: u32,
    },
    Float {
        bits: u32,
        /// `None` for the formats of IEEE 754.
        encoding: Option<u32>,
    },
}

impl Number {
    pub fn words(self) -> usize {
        let (Number::Int { bits, .. } | Number::Float { bits, .. }) = self;
        bits.div_ceil(32) as usize
    }
    /// The bits of the exponent and of the fraction of a float.
    pub fn float_parts(bits: u32, encoding: Option<u32>) -> (u32, u32) {
        match (encoding, bits) {
            (Some(fp_encoding::BFloat16KHR), _) => (8, 7),
            (Some(fp_encoding::Float8E4M3EXT), _) => (4, 3),
            (Some(fp_encoding::Float8E5M2EXT), _) => (5, 2),
            (Some(fp_encoding::Float6E2M3EXT), _) => (2, 3),
            (Some(fp_encoding::Float6E3M2EXT), _) => (3, 2),
            (Some(fp_encoding::Float4E2M1EXT), _) => (2, 1),
            (_, 64) => (11, 52),
            (_, 32) => (8, 23),
            _ => (5, 10),
        }
    }
    /// The number that a type instruction declares, from its words after the result.
    pub fn of_type(opcode: u16, rest: &[u32]) -> Option<Number> {
        match (opcode, rest) {
            (op::TypeInt, &[bits, signed]) => Some(Number::Int {
                signed: signed != 0,
                bits,
            }),
            (op::TypeFloat, &[bits, ref e @ ..]) => Some(Number::Float {
                bits,
                encoding: e.first().copied(),
            }),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Operand {
    pub kind: u8,
    /// Where the operand starts in the words of its instruction, and how many it has.
    pub at: u32,
    pub len: u32,
    /// Set for literals whose type decides how they are written.
    pub number: Option<Number>,
}

pub struct Inst<'a> {
    pub op: u16,
    pub name: &'static str,
    pub words: &'a [u32],
    pub operands: List<Operand>,
    pub ty: u32,
    pub result: u32,
    /// The set of an extended instruction.
    pub set: Set,
}

impl Inst<'_> {
    pub fn text(&self, o: &Operand) -> Text {
        string(&self.words[o.at as usize..]).0
    }
}

/// Reads a string and tells how many words it takes, or no words if it has no end.
fn string(words: &[u32]) -> (Text, usize) {
    let mut bytes = List::new();
    for (i, w) in words.iter().enumerate() {
        for b in w.to_le_bytes() {
            if b == 0 {
                return (Text::from_utf8_lossy(&bytes), i + 1);
            }
            bytes.push(b);
        }
    }
    (Text::new(), 0)
}

pub struct Reader<'a> {
    words: &'a [u32],
    at: usize,
    /// The type of every value, and 0 for results without a type.
    types: Map<u32, u32>,
    numbers: Map<u32, Number>,
    imports: Map<u32, Set>,
    pending: Pending,
}

impl<'a> Reader<'a> {
    pub fn new(words: &'a [u32]) -> Result<Reader<'a>, Text> {
        if words.len() < HEADER {
            return Err(text!(
                "a SPIR-V module starts with {HEADER} words, but there are only {}",
                words.len()
            ));
        }
        if words[0] != MAGIC {
            return Err(text!(
                "this is not SPIR-V: the first word is {:#010x} instead of {MAGIC:#010x}",
                words[0]
            ));
        }
        Ok(Reader {
            words,
            at: HEADER,
            types: Map::new(),
            numbers: Map::new(),
            imports: Map::new(),
            pending: Pending::default(),
        })
    }
    /// The next instruction, or `None` at the end.
    pub fn next(&mut self) -> Result<Option<Inst<'a>>, Text> {
        if self.at == self.words.len() {
            return Ok(None);
        }
        let start = self.at;
        self.inst(start)
            .map(Some)
            .map_err(|e| text!("word {start}: {e}"))
    }
    fn inst(&mut self, start: usize) -> Result<Inst<'a>, Text> {
        let first = self.words[start];
        let (len, opcode) = ((first >> 16) as usize, first as u16);
        let Some(row) = op_row(opcode as u32) else {
            return Err(text!("there is no instruction with the number {opcode}"));
        };
        if len == 0 || start + len > self.words.len() {
            return Err(text!(
                "Op{} claims {len} words, but {} are left",
                row.name,
                self.words.len() - start
            ));
        }
        let mut i = Inst {
            op: opcode,
            name: row.name,
            words: &self.words[start..start + len],
            operands: List::new(),
            ty: 0,
            result: 0,
            set: None,
        };
        self.pending.clear();
        self.pending.push(row.pattern);
        let mut at = 1;
        while at < len {
            let Some(k) = self.pending.next() else {
                return Err(text!("Op{} has more than its {at} words", row.name));
            };
            let operand = self.operand(&mut i, k, at)?;
            at += operand.len as usize;
            if at > len {
                return Err(text!("Op{} ends inside of an operand", row.name));
            }
            i.operands.push(operand);
        }
        if !self.pending.is_done() {
            return Err(text!("Op{} lacks operands", row.name));
        }
        if let Some(n) = Number::of_type(opcode, i.words.get(2..).unwrap_or(&[])) {
            self.numbers.insert(i.result, n);
        }
        self.at = start + len;
        Ok(i)
    }
    fn operand(&mut self, i: &mut Inst<'a>, k: u8, at: usize) -> Result<Operand, Text> {
        let word = i.words[at];
        let mut o = Operand {
            kind: k,
            at: at as u32,
            len: 1,
            number: None,
        };
        let is_id = matches!(
            k,
            kind::IdResultType
                | kind::IdResult
                | kind::IdRef
                | kind::IdScope
                | kind::IdMemorySemantics
        );
        if is_id && word == 0 {
            return Err(text!("Op{} uses 0 as an id", i.name));
        }
        match k {
            kind::IdResultType => i.ty = word,
            kind::IdResult => {
                i.result = word;
                if self.types.insert(word, i.ty).is_some() {
                    return Err(text!("the id {word} is defined more than once"));
                }
            }
            kind::LiteralExtInstInteger => {
                // The set is the operand before the number.
                let set = i.words[at - 1];
                let Some(&set) = self.imports.get(&set) else {
                    return Err(text!("the id {set} is not an imported set"));
                };
                i.set = set;
                let row = ext_row(set, word);
                if row.is_none() && !is_nonsemantic(set) {
                    return Err(text!("the set has no instruction with the number {word}"));
                }
                self.pending.clear();
                if is_nonsemantic(set) {
                    self.pending.push_many(kind::IdRef);
                }
                if let Some(row) = row {
                    self.pending.push(row.pattern);
                }
            }
            kind::LiteralSpecConstantOpInteger => {
                let Some(row) = op_row(word) else {
                    return Err(text!("there is no instruction with the number {word}"));
                };
                // The type and the result belong to OpSpecConstantOp.
                self.pending.push_from(row.pattern, 2);
            }
            kind::LiteralContextDependentNumber => {
                let ty = match i.op {
                    op::Switch => self.types.get(&i.words[1]).copied().unwrap_or(0),
                    _ => i.ty,
                };
                let Some(&n) = self.numbers.get(&ty) else {
                    return Err(text!("Op{} needs the type of a number", i.name));
                };
                o.number = Some(n);
                o.len = n.words() as u32;
            }
            kind::LiteralString => {
                let (s, len) = string(&i.words[at..]);
                if len == 0 {
                    return Err(text!("Op{} has a string without an end", i.name));
                }
                o.len = len as u32;
                if i.op == op::ExtInstImport {
                    let Some(set) = set_of(&s) else {
                        return Err(text!("the set of instructions '{s}' is not known"));
                    };
                    self.imports.insert(i.result, set);
                }
            }
            k if is_mask(k) => {
                // The operands of the lowest bit come first, and the last pushed list is read first.
                for bit in (0..32).rev().map(|b| 1 << b).filter(|b| word & b != 0) {
                    match enum_row(k, bit) {
                        Some(row) => self.pending.push(row.pattern),
                        None => return Err(text!("Op{} has the unknown flag {bit:#x}", i.name)),
                    }
                }
            }
            k if is_enum(k) => match enum_row(k, word) {
                Some(row) => self.pending.push(row.pattern),
                None => return Err(text!("Op{} has the unknown value {word}", i.name)),
            },
            _ => {}
        }
        Ok(o)
    }
}
