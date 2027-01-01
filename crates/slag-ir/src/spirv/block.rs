//! The code of a `spirv_asm` block, as the instruction [`Op::Asm`](crate::Op::Asm) carries it.
//!
//! It is text, so that a body needs no table for it, it stays the same in all phases, and people can read it in the text form of the IR.
//! Whoever writes the text has checked it: every instruction exists, has the operands that it needs, and names only what is there.
//! All names of enumerants are numbers already. What comes from the program is a number too: that of an argument of the instruction.
//!
//! ```text
//! %x = OpLoad $$0 &1; result = OpExtInst $$0 glsl450 31 %x
//! ```

use super::grammar::kind;
use super::{
    Walk, computes_constants, instead_of, is_enum, is_extended, is_value, no_instruction, op_named,
    op_row, outline, set_of,
};
use crate::Space;
use core::cmp::Ordering;
use core::fmt::Write;
use slag_base::{List, Map, Set, Text};

#[derive(Clone, PartialEq, Eq, Default, Debug)]
pub struct Block {
    pub lines: List<Line>,
    /// The author has promised that nothing is lost when the block does not run because one of its resources was never set.
    pub assumes_valid: bool,
    /// The name of the function that is this instruction. Then the last line has all arguments of the call in their order.
    ///
    /// GLSL can declare such a function, so it takes this block and no other.
    pub call: Option<Text>,
}

/// How the text starts of a block with that promise.
const VALID: &str = "[valid] ";
/// How it goes on for a function.
const CALL: &str = "[call ";

/// One instruction.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Line {
    pub op: Opcode,
    pub target: Option<Target>,
    /// All operands but the result, in the order of the words.
    pub parts: List<Part>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Opcode {
    /// The number of an instruction.
    Op(u16),
    /// `__truncate`. The operands are the type of the result, the type of the value, and the value.
    Truncate,
}

/// The number of operands of [`Opcode::Truncate`].
const TRUNCATED: usize = 3;

/// Where a result goes.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Target {
    /// It is the value of the whole block.
    Result,
    Id(Text),
}

/// Which variable of a ray tracing shader is meant by its location.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Location {
    Payload,
    Attribute,
    Callable,
}

impl Location {
    /// The memory in which such a variable can be.
    pub fn spaces(self) -> [Space; 2] {
        match self {
            Location::Payload => [Space::RayPayload, Space::RayPayloadIn],
            Location::Attribute => [Space::HitObjectAttribute; 2],
            Location::Callable => [Space::CallableData, Space::CallableDataIn],
        }
    }
}

/// An operand. The numbers count the arguments of the block.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Part {
    /// What an earlier instruction gave.
    Id(Text),
    Value(u32),
    Type(u32),
    Address(u32),
    /// The value of a constant, written into the instruction itself.
    Immediate(u32),
    Number(u32),
    /// A constant of the type `uint`, for scopes and other values that an instruction takes as an id.
    Constant(u32),
    Str(Text),
    /// A vector of four components of the scalar in the type.
    SampledType(u32),
    /// The type of the texture that the argument is: of it alone, and of it together with a sampler.
    ImageType(u32),
    SampledImageType(u32),
    /// A value for the elements of a storage texture, which always takes four components.
    Texel(u32),
    /// A built-in variable, and the argument that has its type.
    BuiltIn(u32, u32),
    /// A variable whose location is the value of the argument. When the program declares one, the argument is its address instead.
    Location(Location, u32),
    EntryPoint,
    Glsl450,
    DebugPrintf,
}

/// The operands of an instruction with their kinds. The result is no operand here.
pub struct Operands<'l> {
    pub list: List<(u8, &'l Part)>,
    /// Whether there are more or fewer than the instruction takes, as far as that is known.
    pub misses: Ordering,
    /// What to say about the number of an extended instruction that its set does not have.
    pub wrong: Option<Text>,
    /// The set of an extended instruction, as far as it is known.
    pub set: Option<super::Set>,
    /// Whether the instruction can have these operands. Behind a number that is not known and can ask for others, nobody counts them.
    is_sound: bool,
}

impl Block {
    pub fn write(&self) -> Text {
        let mut out = Text::from(if self.assumes_valid { VALID } else { "" });
        if let Some(name) = &self.call {
            let _ = write!(out, "{CALL}{name}] ");
        }
        for (i, l) in self.lines.iter().enumerate() {
            out.push_str(if i == 0 { "" } else { "; " });
            l.write(&mut out);
        }
        out
    }
    /// Whether an argument stands for its type.
    pub fn takes_type(&self, arg: u32) -> bool {
        self.lines.iter().flat_map(|l| &l.parts).any(|p| match *p {
            Part::Type(n) | Part::SampledType(n) | Part::BuiltIn(_, n) => n == arg,
            _ => false,
        })
    }
    /// Which variable an argument stands for, if it is a location.
    pub fn location(&self, arg: u32) -> Option<Location> {
        let mut all = self.lines.iter().flat_map(|l| &l.parts);
        all.find_map(|p| match *p {
            Part::Location(what, n) if n == arg => Some(what),
            _ => None,
        })
    }
    /// Whether an instruction works with an argument, and does not only ask for its type.
    pub fn takes_value(&self, arg: u32) -> bool {
        let mut all = self.lines.iter().flat_map(|l| &l.parts);
        all.any(|p| matches!(*p, Part::Value(n) | Part::Texel(n) if n == arg))
    }
    /// Whether the last instruction gives the value of the block.
    pub fn gives_value(&self) -> bool {
        self.lines
            .last()
            .is_some_and(|l| l.target == Some(Target::Result))
    }
    /// The sets of extended instructions that the block imports, by the name that it gives them.
    pub fn sets(&self) -> Map<Text, super::Set> {
        let mut sets = Map::new();
        for l in &self.lines {
            if let (Some(Target::Id(id)), Some(set)) = (&l.target, l.import().and_then(set_of)) {
                sets.insert(id.clone(), set);
            }
        }
        sets
    }
    /// Whether each instruction can stand in a block, has the operands that it takes, and names only what is there: one of so many arguments, or the result of an earlier instruction.
    ///
    /// Whoever writes the block into a module relies on all of this without asking.
    pub fn is_sound(&self, args: usize) -> bool {
        let (mut known, sets) = (Set::new(), self.sets());
        self.lines.iter().enumerate().all(|(k, l)| {
            let is_there = |p: &Part| match p {
                Part::Id(name) => known.contains(name),
                p => p.argument().is_none_or(|n| (n as usize) < args),
            };
            let gives = match l.op {
                Opcode::Op(n) => {
                    op_row(n as u32).is_some_and(|r| outline(r.pattern).result.is_some())
                }
                Opcode::Truncate => true,
            };
            instead_of(l.op.name()).is_none()
                && l.parts.iter().all(is_there)
                && l.kinds(|_| None, |id| sets.get(id).copied()).is_sound
                // A block can leave out the name of a result that nothing uses.
                && (gives || l.target.is_none())
                && match &l.target {
                    Some(Target::Id(name)) => known.insert(name.clone()),
                    Some(Target::Result) => k + 1 == self.lines.len(),
                    None => true,
                }
        })
    }
    /// `None` when the text does not come from [`Block::write`].
    pub fn read(text: &str) -> Option<Block> {
        let rest = text.strip_prefix(VALID);
        let assumes_valid = rest.is_some();
        let mut r = Reader {
            rest: rest.unwrap_or(text),
        };
        let mut call = None;
        if r.eat(CALL) {
            let (name, rest) = r.rest.split_once("] ")?;
            (call, r.rest) = (Some(Text::from(name)), rest);
        }
        let mut lines = List::new();
        while !r.rest.is_empty() {
            lines.push(r.line()?);
            if !r.eat(";") && !r.rest.is_empty() {
                return None;
            }
            r.spaces();
        }
        Some(Block {
            lines,
            assumes_valid,
            call,
        })
    }
}

impl Opcode {
    pub fn name(self) -> &'static str {
        match self {
            Opcode::Op(n) => op_row(n as u32).map_or("", |r| r.name),
            Opcode::Truncate => "truncate",
        }
    }
}

impl Line {
    /// The name of the set of extended instructions that this imports.
    pub fn import(&self) -> Option<&str> {
        match self.parts.first() {
            Some(Part::Str(set)) if self.op.name() == "ExtInstImport" => Some(set),
            _ => None,
        }
    }
    /// `known` gives the numbers that stand outside of the instruction. Some of them ask for operands of their own.
    ///
    /// `import` gives the set behind a name. A number of a set that it does not know gets through unchecked.
    pub fn kinds(
        &self,
        known: impl Fn(u32) -> Option<u32>,
        import: impl Fn(&Text) -> Option<super::Set>,
    ) -> Operands<'_> {
        let mut out = Operands {
            list: List::new(),
            misses: Ordering::Equal,
            wrong: None,
            set: None,
            is_sound: true,
        };
        let Opcode::Op(number) = self.op else {
            out.is_sound = self.parts.len() == TRUNCATED;
            return out;
        };
        let pattern = op_row(number as u32).map_or(0, |r| r.pattern);
        let mut walk = Walk::new(pattern);
        let mut is_known = true;
        // Whether a number that nobody knows here can ask for whatever follows.
        let mut is_open = false;
        for p in &self.parts {
            let mut k = walk.take();
            if k == Some(kind::IdResult) {
                k = walk.take();
            }
            if k.is_none() {
                out.misses = Ordering::Greater;
            }
            out.is_sound &= k.map_or(is_open, |k| p.fits(k));
            // Behind such a number, everything that follows is written as it is.
            let k = k.unwrap_or(kind::IdRef);
            let number = match *p {
                Part::Number(n) => Some(n),
                Part::Immediate(n) => {
                    let n = known(n);
                    is_known &= n.is_some();
                    is_open |= n.is_none() && (is_enum(k) || k == kind::LiteralExtInstInteger);
                    n
                }
                _ => None,
            };
            match (k, number) {
                (kind::LiteralExtInstInteger, Some(n)) => match out.set {
                    Some(s) => {
                        if !is_extended(s, n) {
                            is_known = false;
                            out.wrong = Some(no_instruction(s, n));
                        }
                        walk.extended(s, n);
                    }
                    None => (is_known, is_open) = (false, true),
                },
                (kind::LiteralSpecConstantOpInteger, Some(n)) => {
                    // Others have no type and no result that the walk could leave out.
                    if computes_constants(n) {
                        walk.computed(n);
                    }
                }
                (k, Some(n)) => {
                    // A newer SPIR-V than this one can have more numbers.
                    is_known &= !is_enum(k) || is_value(k, n);
                    walk.value(k, n);
                }
                _ => {}
            }
            match p {
                Part::Id(id) if k == kind::IdRef => out.set = import(id).or(out.set),
                Part::Glsl450 => out.set = set_of("GLSL.std.450"),
                Part::DebugPrintf => out.set = set_of("NonSemantic.DebugPrintf"),
                _ => {}
            }
            out.list.push((k, p));
        }
        if walk.peek() == Some(kind::IdResult) {
            walk.take();
        }
        // The source can have too few or too many behind such a number, and the emitter reports it with the value.
        out.is_sound &= is_open || walk.is_done();
        if !is_known {
            out.misses = Ordering::Equal;
        } else if out.misses.is_eq() && !walk.is_done() {
            out.misses = Ordering::Less;
        }
        out
    }
    fn write(&self, out: &mut Text) {
        match &self.target {
            Some(Target::Result) => out.push_str("result = "),
            Some(Target::Id(name)) => {
                let _ = write!(out, "%{name} = ");
            }
            None => {}
        }
        if let Opcode::Op(_) = self.op {
            out.push_str("Op");
        }
        out.push_str(self.op.name());
        for p in &self.parts {
            out.push(' ');
            p.write(out);
        }
    }
}

impl Part {
    /// Whether an instruction takes this for an operand of a kind.
    fn fits(&self, k: u8) -> bool {
        let is_literal = matches!(self, Part::Number(_) | Part::Immediate(_));
        match (k, self) {
            (kind::IdResultType, p) => matches!(
                p,
                Part::Type(_)
                    | Part::SampledType(_)
                    | Part::ImageType(_)
                    | Part::SampledImageType(_)
                    | Part::Id(_)
            ),
            (kind::IdRef | kind::IdScope | kind::IdMemorySemantics, p) => {
                !is_literal && !matches!(p, Part::Str(_))
            }
            (kind::LiteralString, p) => matches!(p, Part::Str(_)),
            (kind::LiteralSpecConstantOpInteger, p) => {
                matches!(p, &Part::Number(n) if computes_constants(n))
            }
            (k, &Part::Number(n)) if is_enum(k) => is_value(k, n),
            // The front half writes the address of an argument even where a number belongs, and the emitter reports it.
            (_, Part::Address(_)) => true,
            _ => is_literal,
        }
    }
    /// The argument of the block that the operand names.
    fn argument(&self) -> Option<u32> {
        match *self {
            Part::Value(n)
            | Part::Type(n)
            | Part::Address(n)
            | Part::Immediate(n)
            | Part::SampledType(n)
            | Part::ImageType(n)
            | Part::SampledImageType(n)
            | Part::Texel(n)
            | Part::BuiltIn(_, n)
            | Part::Location(_, n) => Some(n),
            Part::Id(_)
            | Part::Number(_)
            | Part::Constant(_)
            | Part::Str(_)
            | Part::EntryPoint
            | Part::Glsl450
            | Part::DebugPrintf => None,
        }
    }
    fn write(&self, out: &mut Text) {
        let _ = match self {
            Part::Id(name) => write!(out, "%{name}"),
            Part::Value(n) => write!(out, "${n}"),
            Part::Type(n) => write!(out, "$${n}"),
            Part::Address(n) => write!(out, "&{n}"),
            Part::Immediate(n) => write!(out, "!{n}"),
            Part::Number(n) => write!(out, "{n}"),
            Part::Constant(n) => write!(out, "#{n}"),
            Part::BuiltIn(what, n) => write!(out, "builtin({what},{n})"),
            Part::EntryPoint => write!(out, "entry_point"),
            Part::Glsl450 => write!(out, "glsl450"),
            Part::DebugPrintf => write!(out, "debug_printf"),
            Part::Str(s) => {
                out.push('\'');
                for c in s.chars() {
                    if matches!(c, '\'' | '\\') {
                        out.push('\\');
                    }
                    out.push(c);
                }
                out.push('\'');
                Ok(())
            }
            Part::SampledType(n) => write!(out, "sampled_type({n})"),
            Part::ImageType(n) => write!(out, "image_type({n})"),
            Part::SampledImageType(n) => write!(out, "sampled_image_type({n})"),
            Part::Texel(n) => write!(out, "texel({n})"),
            Part::Location(Location::Payload, n) => write!(out, "payload({n})"),
            Part::Location(Location::Attribute, n) => write!(out, "attribute({n})"),
            Part::Location(Location::Callable, n) => write!(out, "callable({n})"),
        };
    }
}

struct Reader<'a> {
    rest: &'a str,
}

impl<'a> Reader<'a> {
    fn eat(&mut self, s: &str) -> bool {
        match self.rest.strip_prefix(s) {
            Some(rest) => {
                self.rest = rest;
                true
            }
            None => false,
        }
    }
    fn spaces(&mut self) {
        self.rest = self.rest.trim_start_matches(' ');
    }
    fn word(&mut self) -> &'a str {
        let is_part = |c: char| c.is_alphanumeric() || c == '_';
        let end = self.rest.find(|c| !is_part(c));
        let (word, rest) = self.rest.split_at(end.unwrap_or(self.rest.len()));
        self.rest = rest;
        word
    }
    fn number(&mut self) -> Option<u32> {
        self.word().parse().ok()
    }
    fn line(&mut self) -> Option<Line> {
        let start = self.rest;
        let is_id = self.eat("%");
        let name = self.word();
        let target = match (self.eat(" = "), is_id) {
            (true, true) => Some(Target::Id(Text::from(name))),
            (true, false) => (name == "result").then_some(Target::Result),
            _ => {
                self.rest = start;
                None
            }
        };
        let op = match self.word() {
            "truncate" => Opcode::Truncate,
            op => Opcode::Op(op_named(op.strip_prefix("Op")?)?.0 as u16),
        };
        let mut parts = List::new();
        while self.eat(" ") {
            parts.push(self.part()?);
        }
        Some(Line { op, target, parts })
    }
    fn part(&mut self) -> Option<Part> {
        if self.eat("%") {
            return Some(Part::Id(Text::from(self.word())));
        }
        if self.eat("'") {
            let mut s = Text::new();
            let mut chars = self.rest.char_indices();
            loop {
                match chars.next()? {
                    (at, '\'') => {
                        self.rest = &self.rest[at + 1..];
                        return Some(Part::Str(s));
                    }
                    (_, '\\') => s.push(chars.next()?.1),
                    (_, c) => s.push(c),
                }
            }
        }
        for mark in ["$$", "$", "&", "!", "#"] {
            if self.eat(mark) {
                let n = self.number()?;
                return Some(match mark {
                    "$$" => Part::Type(n),
                    "$" => Part::Value(n),
                    "&" => Part::Address(n),
                    "!" => Part::Immediate(n),
                    _ => Part::Constant(n),
                });
            }
        }
        if self.rest.starts_with(|c: char| c.is_ascii_digit()) {
            return Some(Part::Number(self.number()?));
        }
        let word = self.word();
        match word {
            "entry_point" => return Some(Part::EntryPoint),
            "glsl450" => return Some(Part::Glsl450),
            "debug_printf" => return Some(Part::DebugPrintf),
            _ => {}
        }
        if !self.eat("(") {
            return None;
        }
        let n = self.number()?;
        let part = match word {
            "builtin" => {
                if !self.eat(",") {
                    return None;
                }
                Part::BuiltIn(n, self.number()?)
            }
            "sampled_type" => Part::SampledType(n),
            "image_type" => Part::ImageType(n),
            "sampled_image_type" => Part::SampledImageType(n),
            "texel" => Part::Texel(n),
            "payload" => Part::Location(Location::Payload, n),
            "attribute" => Part::Location(Location::Attribute, n),
            "callable" => Part::Location(Location::Callable, n),
            _ => return None,
        };
        self.eat(")").then_some(part)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_comes_back_as_it_was() {
        for text in [
            "",
            "[valid] OpNop",
            "[call f] result = OpIAdd $$2 $0 $1",
            "OpNop",
            "%6 = OpConstant $$0 5; result = OpIAdd $$0 %6 $1",
            "OpDecorate %x 11 24; OpStore &2 $3 2 16; OpExtension 'it\\'s \\\\ %a; b'",
            "result = truncate $$0 sampled_type(1) %t",
            "OpX image_type(1)",
            "result = OpImageRead $$0 sampled_image_type(1) texel(2) builtin(22,3) payload(4) attribute(5) callable(6)",
            "result = OpExtInst $$0 debug_printf 1 %s glsl450 entry_point !7 #64",
        ] {
            let read = Block::read(text);
            let is_known = !text.starts_with("OpX");
            assert_eq!(read.is_some(), is_known, "{text}");
            if let Some(b) = read {
                assert_eq!(b.write().as_str(), text);
            }
        }
        for text in [
            "OpNop;OpNop x",
            "%a OpNop",
            "OpLoad $",
            "OpLoad texel(1",
            "[call f OpNop",
            "'",
        ] {
            assert_eq!(Block::read(text), None, "{text}");
        }
    }
}
