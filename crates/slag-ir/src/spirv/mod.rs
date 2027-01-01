//! What is known about SPIR-V before one word of it is written: the names, and the operands that follow each of them.
//!
//! The reader and the writer of the binary use it, and so does whoever checks the code of a `spirv_asm` block.

mod block;
pub mod grammar;
mod home;

pub use block::{Block, Line, Location, Opcode, Operands, Part, Target};
pub use home::Home;

use grammar::{KIND_NAMES, KINDS, MANY, NEEDS, OPTIONAL, PATTERNS, SETS, kind};
use slag_base::{List, Text, text};

/// The name that starts at a place of the names table.
pub fn name(at: u16) -> &'static str {
    let rest = &grammar::NAMES[at as usize..];
    &rest[..rest.find('\n').unwrap_or(rest.len())]
}

/// What to do about an instruction that cannot stand in a block. `None` when it can.
///
/// Some would change the order in which code runs, or belong to a module and not to a function.
/// A return would leave the function that the block ends up in, which is another one when its own is inlined.
pub fn instead_of(name: &str) -> Option<&'static str> {
    Some(match name {
        "Label" | "Branch" | "BranchConditional" | "Switch" | "Phi" | "SelectionMerge"
        | "LoopMerge" | "Return" | "ReturnValue" | "Function" | "FunctionParameter"
        | "FunctionEnd" | "FunctionCall" | "EntryPoint" | "MemoryModel" | "Source"
        | "SourceContinued" | "SourceExtension" | "ModuleProcessed" => {
            "write calls, jumps and returns in Slang, and what a module declares as options and attributes"
        }
        // It has to name a later instruction, and a name in a block always stands for an earlier one.
        "ExtInstWithForwardRefsKHR" => "write OpExtInst, which takes the same operands",
        _ => return None,
    })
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

/// Whether `OpSpecConstantOp` can do what an instruction does. OpenCL knows a few more.
pub fn computes_constants(number: u32) -> bool {
    let name = op_row(number).map_or("", |r| r.name);
    let all = "SConvert UConvert FConvert QuantizeToF16 SNegate Not IAdd ISub IMul UDiv SDiv UMod SRem SMod \
        ShiftRightLogical ShiftRightArithmetic ShiftLeftLogical BitwiseOr BitwiseXor BitwiseAnd \
        VectorShuffle CompositeExtract CompositeInsert Select \
        LogicalOr LogicalAnd LogicalNot LogicalEqual LogicalNotEqual \
        IEqual INotEqual ULessThan SLessThan UGreaterThan SGreaterThan \
        ULessThanEqual SLessThanEqual UGreaterThanEqual SGreaterThanEqual \
        CooperativeMatrixLengthKHR CooperativeMatrixLengthNV";
    all.split_whitespace().any(|n| n == name)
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

/// Whether the instruction itself holds such an operand, and not the id of something else.
pub fn is_literal(kind: u8) -> bool {
    is_mask(kind) || is_enum(kind) || kind_name(kind).starts_with("Literal")
}

/// The row of an enumerant. For a mask, `value` has at most one bit.
pub fn enum_row(kind: u8, value: u32) -> Option<Row> {
    find(values_of(kind), value)
}

/// Whether a number stands for an enumerant, or for several of a mask.
pub fn is_value(kind: u8, value: u32) -> bool {
    if !is_mask(kind) {
        return enum_row(kind, value).is_some();
    }
    let mut bits = (0..32).map(|b| 1 << b).filter(|b| value & b != 0);
    bits.all(|b| enum_row(kind, b).is_some())
}

/// The number and the operands of the enumerant with this name.
pub fn enum_named(kind: u8, wanted: &str) -> Option<(u32, u16)> {
    named(values_of(kind), wanted).or_else(|| {
        let other = |a: &&(u8, u16, u32)| a.0 == kind && name(a.1) == wanted;
        let number = grammar::ENUM_ALIASES.iter().find(other)?.2;
        Some((number, enum_row(kind, number)?.pattern))
    })
}

/// The number of the enumerant whose name has the name of its kind in front, such as `StorageClassFunction`.
pub fn enum_with_kind(wanted: &str) -> Option<u32> {
    KIND_NAMES.iter().enumerate().find_map(|(k, &at)| {
        let rest = wanted.strip_prefix(name(at))?;
        Some(enum_named(k as u8, rest)?.0)
    })
}

/// All names of the values of a kind, without other names for the same.
pub fn enum_names(kind: u8) -> impl Iterator<Item = &'static str> {
    values_of(kind).iter().map(|r| name(r.1))
}

pub fn kind_name(kind: u8) -> &'static str {
    name(KIND_NAMES[kind as usize])
}

/// The kind of value that an operand has whose id has to be that of a constant, such as `Scope` for an `IdScope`. Other kinds stay what they are.
pub fn kind_of_constant(kind: u8) -> u8 {
    if !matches!(kind, kind::IdScope | kind::IdMemorySemantics) {
        return kind;
    }
    let wanted = kind_name(kind).strip_prefix("Id");
    let at = KIND_NAMES.iter().position(|&n| Some(name(n)) == wanted);
    at.map_or(kind, |k| k as u8)
}

fn named(rows: &[(u32, u16, u16)], wanted: &str) -> Option<(u32, u16)> {
    let r = rows.iter().find(|r| name(r.1) == wanted)?;
    Some((r.0, r.2))
}

/// The number and the operands of the instruction with this name, without its `Op`.
pub fn op_named(wanted: &str) -> Option<(u32, u16)> {
    named(&grammar::OPS, wanted).or_else(|| {
        let other = grammar::OP_ALIASES.iter().find(|a| name(a.0) == wanted)?;
        Some((other.1, op_row(other.1)?.pattern))
    })
}

/// What a module has to declare before it may use something.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Need {
    /// The version that has it without an extension.
    pub version: Option<(u8, u8)>,
    /// The extension that offers it before, or an empty name.
    pub extension: &'static str,
    /// One of these is enough. Without any, no capability is asked for.
    pub capabilities: &'static [u16],
}

impl Need {
    fn at(start: u16) -> Need {
        let [version, extension, count, ref rest @ ..] = NEEDS[start as usize..] else {
            return Need {
                version: None,
                extension: "",
                capabilities: &[],
            };
        };
        Need {
            version: (version != 255).then_some((version as u8 / 10, version as u8 % 10)),
            extension: name(extension),
            capabilities: &rest[..count as usize],
        }
    }
}

pub fn op_need(number: u32) -> Option<Need> {
    let i = grammar::OPS.binary_search_by_key(&number, |r| r.0).ok()?;
    Some(Need::at(grammar::OP_NEEDS[i]))
}

/// The same for an enumerant. For a mask, `value` has at most one bit.
pub fn enum_need(kind: u8, value: u32) -> Option<Need> {
    let i = values_of(kind).binary_search_by_key(&value, |r| r.0).ok()?;
    let start = KINDS[kind as usize].0 as usize;
    Some(Need::at(grammar::ENUM_NEEDS[start + i]))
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

/// Whether a set can have an instruction with this number. Sets without an effect grow, and nobody knows it of them.
pub fn is_extended(set: Set, number: u32) -> bool {
    is_nonsemantic(set) || ext_row(set, number).is_some()
}

/// What to say when it cannot.
pub fn no_instruction(set: Set, number: u32) -> Text {
    let set = set.map_or("", |s| name(SETS[s as usize].0));
    text!("'{set}' has no instruction with the number {number}")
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

/// What can be said about the operands of an instruction without looking at them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Outline {
    pub has_type: bool,
    /// How many operands stand before the result, if it has one.
    pub result: Option<usize>,
    /// The number of operands, when none of them can be repeated or bring others.
    pub most: Option<usize>,
}

pub fn outline(pattern: u16) -> Outline {
    let at = pattern as usize;
    let items = &PATTERNS[at + 1..at + 1 + PATTERNS[at] as usize];
    let mut kinds = items.iter().filter(|&&k| k < OPTIONAL);
    let is_open = |&k: &u8| k == MANY || k < OPTIONAL && kind_name(k) == "ImageOperands";
    Outline {
        has_type: items.first() == Some(&kind::IdResultType),
        result: kinds.clone().position(|&k| k == kind::IdResult),
        most: (!items.iter().any(is_open)).then(|| kinds.by_ref().count()),
    }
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
    pub fn take(&mut self) -> Option<u8> {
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

/// Goes through the operands of one instruction, and says what each of them has to be.
#[derive(Default)]
pub struct Walk {
    pending: Pending,
}

impl Walk {
    pub fn new(pattern: u16) -> Walk {
        let mut w = Walk::default();
        w.pending.push(pattern);
        w
    }
    /// The kind of the next operand. `None` when the instruction takes no more.
    pub fn take(&mut self) -> Option<u8> {
        self.pending.take()
    }
    pub fn peek(&self) -> Option<u8> {
        self.pending.peek()
    }
    /// Whether the instruction may end here.
    pub fn is_done(&self) -> bool {
        self.pending.is_done()
    }
    /// Tells what the operand before was, because some values bring operands of their own.
    pub fn value(&mut self, kind: u8, value: u32) {
        if !is_mask(kind) {
            if let Some(row) = enum_row(kind, value) {
                self.pending.push(row.pattern);
            }
            return;
        }
        // The operands of the lowest bit come first.
        for bit in (0..32).rev().map(|b| 1 << b).filter(|b| value & b != 0) {
            if let Some(row) = enum_row(kind, bit) {
                self.pending.push(row.pattern);
            }
        }
    }
    /// The same for the number of an instruction of an extended set, which decides about all operands that follow.
    pub fn extended(&mut self, set: Set, number: u32) {
        self.pending.clear();
        if is_nonsemantic(set) {
            self.pending.push_many(kind::IdRef);
        }
        if let Some(row) = ext_row(set, number) {
            self.pending.push(row.pattern);
        }
    }
    /// The same for the instruction that `OpSpecConstantOp` computes.
    pub fn computed(&mut self, number: u32) {
        if let Some(row) = op_row(number) {
            self.pending.push_from(row.pattern, 2);
        }
    }
}
