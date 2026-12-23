//! Reads the text form of SPIR-V.

use super::names::op;
use super::read::Number;
use super::{HEADER, MAGIC};
use slag_base::{List, Map, Text, float, text};
use slag_ir::spirv::grammar::kind;
use slag_ir::spirv::{self, Pending, Set};

struct Token {
    text: Text,
    is_string: bool,
    line: u32,
}

fn tokens(source: &str) -> Result<List<Token>, Text> {
    let mut out = List::new();
    let mut line = 1;
    let mut chars = source.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\n' => line += 1,
            c if c.is_whitespace() => {}
            ';' => while chars.next_if(|&c| c != '\n').is_some() {},
            '"' => {
                let start = line;
                let mut text = Text::new();
                loop {
                    let mut c = chars.next();
                    if c == Some('"') {
                        break;
                    }
                    if c == Some('\\') {
                        c = chars.next();
                    }
                    let Some(c) = c else {
                        return Err(text!("line {start}: the string has no end"));
                    };
                    line += (c == '\n') as u32;
                    text.push(c);
                }
                out.push(Token {
                    text,
                    is_string: true,
                    line: start,
                });
            }
            c => {
                let mut text = Text::new();
                text.push(c);
                while let Some(c) = chars.next_if(|&c| !c.is_whitespace() && c != ';') {
                    text.push(c);
                }
                out.push(Token {
                    text,
                    is_string: false,
                    line,
                });
            }
        }
    }
    Ok(out)
}

#[derive(Default)]
struct Assembler {
    ids: Map<Text, u32>,
    bound: u32,
    types: Map<u32, u32>,
    numbers: Map<u32, Number>,
    imports: Map<u32, Set>,
}

/// Turns text into a module of the given version. Ids that are numbers keep them.
pub fn assemble(source: &str, version: (u8, u8)) -> Result<List<u32>, Text> {
    let tokens = tokens(source)?;
    let mut a = Assembler {
        bound: 1,
        ..Assembler::default()
    };
    // Named ids get the numbers after the largest one in the text.
    for t in tokens.iter().filter(|t| !t.is_string) {
        if let Some(n) = t.text.strip_prefix('%').and_then(|n| n.parse::<u32>().ok()) {
            a.bound = a.bound.max(n.saturating_add(1));
        }
    }
    let mut words = List::from([
        MAGIC,
        (version.0 as u32) << 16 | (version.1 as u32) << 8,
        0,
        0,
        0,
    ]);
    debug_assert_eq!(words.len(), HEADER);
    let mut at = 0;
    while at < tokens.len() {
        let line = tokens[at].line;
        let end = (at + 1..tokens.len())
            .find(|&i| starts(&tokens, i) && !(i == at + 2 && is(&tokens, at + 1, "=")))
            .unwrap_or(tokens.len());
        a.inst(&tokens[at..end], &mut words)
            .map_err(|e| text!("line {line}: {e}"))?;
        at = end;
    }
    words[3] = a.bound;
    Ok(words)
}

fn is(tokens: &[Token], i: usize, text: &str) -> bool {
    tokens
        .get(i)
        .is_some_and(|t| !t.is_string && &*t.text == text)
}

/// Whether an instruction starts at the token. No operand starts with `Op`.
fn starts(tokens: &[Token], i: usize) -> bool {
    let t = &tokens[i];
    !t.is_string && (t.text.starts_with("Op") || is(tokens, i + 1, "="))
}

impl Assembler {
    fn id(&mut self, t: &Token) -> Result<u32, Text> {
        let Some(name) = t.text.strip_prefix('%').filter(|_| !t.is_string) else {
            return Err(text!("expected an id, found '{}'", t.text));
        };
        if let Ok(n) = name.parse() {
            return Ok(n);
        }
        let next = self.bound;
        let id = *self.ids.get_or_insert_with(Text::from(name), || next);
        self.bound = self.bound.max(id.saturating_add(1));
        Ok(id)
    }
    fn inst(&mut self, tokens: &[Token], words: &mut List<u32>) -> Result<(), Text> {
        let result = match is(tokens, 1, "=") {
            true => self.id(&tokens[0])?,
            false => 0,
        };
        let mut rest = tokens[if result != 0 { 2 } else { 0 }..].iter();
        let name = rest.next().map_or("", |t| &*t.text);
        let row = name.strip_prefix("Op").and_then(spirv::op_named);
        let Some((opcode, pattern)) = row else {
            return Err(text!("there is no instruction '{name}'"));
        };
        let opcode = opcode as u16;
        let start = words.len();
        words.push(0);
        let mut pending = Pending::default();
        pending.push(pattern);
        let mut ty = 0;
        let mut has_result = false;
        loop {
            // The result is written before the name, so it is due even when no token is left.
            if pending.peek() == Some(kind::IdResult) {
                pending.take();
                has_result = true;
                words.push(result);
                self.types.insert(result, ty);
                continue;
            }
            let Some(t) = rest.next() else { break };
            let Some(k) = pending.take() else {
                return Err(text!("{name} does not take '{}'", t.text));
            };
            match k {
                kind::IdResultType => {
                    ty = self.id(t)?;
                    words.push(ty);
                }
                kind::IdRef | kind::IdScope | kind::IdMemorySemantics => words.push(self.id(t)?),
                kind::LiteralInteger => words.push(integer(&t.text)? as u32),
                kind::LiteralFloat => {
                    let n = Number::Float {
                        bits: 32,
                        encoding: None,
                    };
                    words.push(number(&t.text, n)? as u32);
                }
                kind::LiteralContextDependentNumber => {
                    let of = match opcode {
                        op::Switch => self.types.get(&words[start + 1]).copied().unwrap_or(0),
                        _ => ty,
                    };
                    let Some(&n) = self.numbers.get(&of) else {
                        return Err(text!("{name} needs the type of a number"));
                    };
                    let bits = number(&t.text, n)?;
                    words.push(bits as u32);
                    if n.words() > 1 {
                        words.push((bits >> 32) as u32);
                    }
                }
                kind::LiteralString => {
                    if !t.is_string {
                        return Err(text!("expected a string, found '{}'", t.text));
                    }
                    if opcode == op::ExtInstImport {
                        let Some(set) = spirv::set_of(&t.text) else {
                            return Err(text!("the set '{}' is not known", t.text));
                        };
                        self.imports.insert(result, set);
                    }
                    push_string(words, &t.text);
                }
                kind::LiteralExtInstInteger => {
                    let import = words[words.len() - 1];
                    let set = *self
                        .imports
                        .get(&import)
                        .ok_or(text!("{name} needs an imported set"))?;
                    let (n, pattern) = match spirv::ext_named(set, &t.text) {
                        Some(x) => x,
                        None if spirv::is_nonsemantic(set) => (integer(&t.text)? as u32, 0),
                        None => return Err(text!("the set has no instruction '{}'", t.text)),
                    };
                    words.push(n);
                    pending.clear();
                    if spirv::is_nonsemantic(set) {
                        pending.push_many(kind::IdRef);
                    }
                    pending.push(pattern);
                }
                kind::LiteralSpecConstantOpInteger => {
                    let Some((n, pattern)) = spirv::op_named(&t.text) else {
                        return Err(text!("there is no instruction '{}'", t.text));
                    };
                    words.push(n);
                    pending.push_from(pattern, 2);
                }
                k => {
                    let mut value = 0;
                    let mut patterns = List::new();
                    for part in t.text.split('|') {
                        let Some((v, pattern)) = spirv::enum_named(k, part) else {
                            return Err(text!("{name} does not know '{part}'"));
                        };
                        value |= v;
                        patterns.push((v, pattern));
                    }
                    words.push(value);
                    // The operands of the lowest bit come first.
                    patterns.sort_unstable();
                    patterns.iter().rev().for_each(|p| pending.push(p.1));
                }
            }
        }
        if !pending.is_done() {
            return Err(text!("{name} lacks operands"));
        }
        if has_result != (result != 0) {
            let what = if has_result { "needs" } else { "has no" };
            return Err(text!("{name} {what} result"));
        }
        let rest = words.get(start + 2..).unwrap_or(&[]);
        if let Some(n) = Number::of_type(opcode, rest) {
            self.numbers.insert(result, n);
        }
        let len = words.len() - start;
        if len > u16::MAX as usize {
            return Err(text!("{name} is too long"));
        }
        words[start] = (len as u32) << 16 | opcode as u32;
        Ok(())
    }
}

/// Appends text as SPIR-V stores it: four bytes in a word, with at least one zero at the end.
pub fn push_string(words: &mut List<u32>, s: &str) {
    let b = s.as_bytes();
    for i in 0..=b.len() / 4 {
        let byte = |k: usize| b.get(4 * i + k).copied().unwrap_or(0) as u32;
        words.push(byte(0) | byte(1) << 8 | byte(2) << 16 | byte(3) << 24);
    }
}

fn integer(s: &str) -> Result<i128, Text> {
    let (negative, digits) = match s.strip_prefix('-') {
        Some(d) => (true, d),
        None => (false, s),
    };
    let n = match digits.strip_prefix("0x") {
        Some(h) => i128::from_str_radix(h, 16),
        None => digits.parse(),
    };
    match n {
        Ok(n) if n < 1 << 64 => Ok(if negative { -n } else { n }),
        _ => Err(text!("expected a whole number, found '{s}'")),
    }
}

/// The bits of a literal, extended to 64 as SPIR-V wants for numbers narrower than a word.
fn number(s: &str, n: Number) -> Result<u64, Text> {
    let bad = || text!("expected a number, found '{s}'");
    let bits = match n {
        Number::Int { signed, bits } => {
            let v = integer(s)?;
            let bits = bits.min(64);
            let (low, high) = match signed {
                // An unsigned spelling of the same bits is fine for hexadecimal numbers.
                true => (-(1i128 << (bits - 1)), 1i128 << bits),
                false => (0, 1i128 << bits),
            };
            if v < low || v >= high {
                return Err(text!("{s} does not fit into {bits} bits"));
            }
            let up = 64 - bits;
            return Ok(match signed {
                true => ((v as u64) << up) as i64 >> up,
                false => v as i64,
            } as u64);
        }
        Number::Float { bits, encoding } => {
            if s.trim_start_matches('-').starts_with("0x") {
                return hex_float(s, Number::float_parts(bits, encoding)).ok_or_else(bad);
            }
            if encoding.is_some() {
                return Err(text!("numbers of this format are written like 0x1.8p+0"));
            }
            bits
        }
    };
    match bits {
        64 => s.parse::<f64>().map(f64::to_bits).map_err(|_| bad()),
        32 => match s.parse::<f32>() {
            Ok(x) => Ok(x.to_bits() as u64),
            Err(_) => Err(bad()),
        },
        _ => match s.parse::<f64>() {
            Ok(x) => Ok(float::to_f16_bits(x) as u64),
            Err(_) => Err(bad()),
        },
    }
}

/// Reads `0x1.8p+3`. The exponent may be the one that stands for infinity and NaN.
fn hex_float(s: &str, (exponent_bits, fraction_bits): (u32, u32)) -> Option<u64> {
    let (sign, s) = match s.strip_prefix('-') {
        Some(s) => (1u64 << (exponent_bits + fraction_bits), s),
        None => (0, s),
    };
    let (mantissa, exponent) = s.strip_prefix("0x")?.split_once('p')?;
    let (whole, digits) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    if whole == "0" && digits.trim_end_matches('0').is_empty() {
        return Some(sign);
    }
    if whole != "1" || digits.len() > 13 {
        return None;
    }
    let mut fraction = match digits {
        "" => 0,
        d => u64::from_str_radix(d, 16).ok()? << (52 - 4 * d.len()),
    };
    fraction >>= 52 - fraction_bits;
    let bias = (1i64 << (exponent_bits - 1)) - 1;
    let biased = exponent.parse::<i64>().ok()?.checked_add(bias)?;
    if biased >= 1 << exponent_bits || biased < -(fraction_bits as i64) {
        return None;
    }
    if biased > 0 {
        return Some(sign | (biased as u64) << fraction_bits | fraction);
    }
    Some(sign | (fraction | 1 << fraction_bits) >> (1 - biased))
}
