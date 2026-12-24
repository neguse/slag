//! The code of a `spirv_asm` block, as the instruction [`Op::Asm`](crate::Op::Asm) carries it.
//!
//! It is text, so that a body needs no table for it, it stays the same in all phases, and people can read it in the text form of the IR.
//! Whoever writes the text has checked it: every instruction exists, has the operands that it needs, and names only what is there.
//! All names of enumerants are numbers already. What comes from the program is a number too: that of an argument of the instruction.
//!
//! ```text
//! %x = OpLoad $$0 &1; result = OpExtInst $$0 glsl450 31 %x
//! ```

use super::{op_named, op_row};
use crate::Space;
use core::fmt::Write;
use slag_base::{List, Text};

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
