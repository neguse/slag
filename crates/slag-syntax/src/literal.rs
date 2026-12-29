//! The values of literals.

use crate::ast::{FloatSuffix, IntSuffix};
use slag_base::float::{from_f16_bits, to_f16_bits};
use slag_base::{Diag, Diags, List, Span, Text, text};

/// An integer literal, taken apart.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Int<'a> {
    pub value: u64,
    /// The value needs more than 64 bits, and `value` has lost its upper part.
    pub overflow: bool,
    pub base: u32,
    pub suffix: &'a str,
}

pub fn int(spelling: &str) -> Int<'_> {
    let b = spelling.as_bytes();
    let (base, start) = match b {
        [b'0', b'x' | b'X', ..] => (16, 2),
        [b'0', b'b' | b'B', ..] => (2, 2),
        [b'0', b'0'..=b'9', ..] => (8, 1),
        _ => (10, 0),
    };
    let (mut value, mut overflow, mut end) = (0u64, false, start);
    for (i, &c) in b.iter().enumerate().skip(start) {
        if c != b'_' {
            // A digit that the base does not have was reported when the token was read.
            let digit = match (c as char).to_digit(base.max(10)) {
                Some(d) => d as u64,
                None => break,
            };
            let next = value.wrapping_mul(base as u64).wrapping_add(digit);
            overflow |= value > (u64::MAX - digit) / base as u64;
            value = next;
        }
        end = i + 1;
    }
    Int {
        value,
        overflow,
        base,
        suffix: &spelling[end..],
    }
}

/// The meaning of the letters after an integer. `None` when they mean nothing.
pub fn int_suffix(s: &str) -> Option<IntSuffix> {
    #[derive(PartialEq)]
    enum Width {
        Default,
        Long,
        LongLong,
        Pointer,
    }
    let b = s.as_bytes();
    let (mut width, mut unsigned, mut i) = (Width::Default, false, 0);
    while let Some(&c) = b.get(i) {
        i += 1;
        match c {
            b'u' | b'U' if !unsigned => unsigned = true,
            b'l' | b'L' if width == Width::Default => {
                width = Width::Long;
                if b.get(i) == Some(&c) {
                    i += 1;
                    width = Width::LongLong;
                }
            }
            b'z' | b'Z' if width == Width::Default => width = Width::Pointer,
            _ => return None,
        }
    }
    Some(match (width, unsigned) {
        (Width::Default, false) => IntSuffix::None,
        (Width::Default, true) => IntSuffix::U,
        (Width::Long, false) => IntSuffix::L,
        (Width::Long, true) => IntSuffix::UL,
        (Width::LongLong, false) => IntSuffix::LL,
        (Width::LongLong, true) => IntSuffix::ULL,
        (Width::Pointer, false) => IntSuffix::Z,
        (Width::Pointer, true) => IntSuffix::UZ,
    })
}

/// A floating-point literal. The value is rounded once, directly to the type that the suffix names.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Float<'a> {
    pub value: f64,
    /// `None` when the letters after the number mean nothing.
    pub suffix: Option<FloatSuffix>,
    pub suffix_text: &'a str,
    pub problem: FloatProblem,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FloatProblem {
    None,
    /// The characters before the suffix are not a number, such as `1e`.
    Malformed,
    TooLarge,
    /// A value that is not zero has become zero.
    TooSmall,
    /// A hexadecimal number has more digits than its type can hold.
    Inexact,
}

pub fn float(spelling: &str) -> Float<'_> {
    let hex = spelling.starts_with("0x") || spelling.starts_with("0X");
    let end = if hex {
        hex_end(spelling)
    } else {
        spelling
            .find(|c: char| !matches!(c, '0'..='9' | 'e' | 'E' | '+' | '-' | '.'))
            .unwrap_or(spelling.len())
    };
    let (number, rest) = spelling.split_at(end);
    let infinite = rest.starts_with("#INF");
    let suffix_text = if infinite { &rest[4..] } else { rest };
    let suffix = match suffix_text {
        "" => Some(FloatSuffix::None),
        "f" | "F" => Some(FloatSuffix::Float),
        "h" | "H" | "hf" | "HF" | "fh" | "FH" => Some(FloatSuffix::Half),
        "l" | "L" | "lf" | "LF" | "fl" | "FL" => Some(FloatSuffix::Double),
        _ => None,
    };
    let (value, problem) = if infinite {
        (f64::INFINITY, FloatProblem::None)
    } else if hex {
        hex_float(&number[2..], suffix)
    } else {
        decimal_float(number, suffix)
    };
    Float {
        value,
        suffix,
        suffix_text,
        problem,
    }
}

fn hex_end(s: &str) -> usize {
    let b = s.as_bytes();
    let mut i = 2;
    while b
        .get(i)
        .is_some_and(|c| c.is_ascii_hexdigit() || *c == b'.')
    {
        i += 1;
    }
    if matches!(b.get(i), Some(b'p' | b'P')) {
        i += 1;
        if matches!(b.get(i), Some(b'+' | b'-')) {
            i += 1;
        }
        while b.get(i).is_some_and(u8::is_ascii_digit) {
            i += 1;
        }
    }
    i
}

fn decimal_float(number: &str, suffix: Option<FloatSuffix>) -> (f64, FloatProblem) {
    let exact = match suffix {
        // Going through `double` could round twice.
        Some(FloatSuffix::None | FloatSuffix::Float) | None => {
            number.parse::<f32>().map(|v| v as f64)
        }
        Some(FloatSuffix::Double) => number.parse::<f64>(),
        Some(FloatSuffix::Half) => number
            .parse::<f64>()
            .map(|v| from_f16_bits(to_f16_bits(v)) as f64),
    };
    let Ok(value) = exact else {
        return (0.0, FloatProblem::Malformed);
    };
    let digits = number.split(['e', 'E']).next().unwrap_or("");
    let zero = !digits.bytes().any(|c| matches!(c, b'1'..=b'9'));
    let problem = if value.is_infinite() {
        FloatProblem::TooLarge
    } else if value == 0.0 && !zero {
        FloatProblem::TooSmall
    } else {
        FloatProblem::None
    };
    (value, problem)
}

/// Bits that do not fit are cut off instead of rounded, as upstream does.
fn hex_float(number: &str, suffix: Option<FloatSuffix>) -> (f64, FloatProblem) {
    let (mut mantissa, mut exponent, mut inexact, mut seen_dot) = (0u64, 0i64, false, false);
    let mut chars = number.chars();
    for c in chars.by_ref() {
        match c.to_digit(16) {
            Some(d) if mantissa >> 60 == 0 => {
                mantissa = mantissa << 4 | d as u64;
                exponent -= if seen_dot { 4 } else { 0 };
            }
            Some(d) => {
                inexact |= d != 0;
                exponent += if seen_dot { 0 } else { 4 };
            }
            None if c == '.' && !seen_dot => seen_dot = true,
            None if matches!(c, 'p' | 'P') => {
                let text = chars.as_str();
                let (negative, digits) = match text.strip_prefix('-') {
                    Some(d) => (true, d),
                    None => (false, text.strip_prefix('+').unwrap_or(text)),
                };
                if digits.is_empty() {
                    return (0.0, FloatProblem::Malformed);
                }
                // The bound is far outside of every type, and keeps the sum below from overflowing.
                let power = digits.bytes().fold(0i64, |p, d| {
                    (p * 10 + (d.wrapping_sub(b'0')) as i64).min(1 << 40)
                });
                exponent += if negative { -power } else { power };
                break;
            }
            None => return (0.0, FloatProblem::Malformed),
        }
    }
    if mantissa == 0 {
        return (0.0, FloatProblem::None);
    }
    // Smallest exponent and number of bits of each type, for a mantissa between 1 and 2.
    let (lowest, highest, bits) = match suffix {
        Some(FloatSuffix::Half) => (-14, 15, 11),
        Some(FloatSuffix::Double) => (-1022, 1023, 53),
        _ => (-126, 127, 24),
    };
    let shift = mantissa.leading_zeros();
    let mantissa = mantissa << shift;
    let power = exponent + 63 - shift as i64;
    if power > highest {
        return (f64::INFINITY, FloatProblem::TooLarge);
    }
    let kept = bits - (lowest - power).max(0);
    if kept <= 0 {
        return (0.0, FloatProblem::TooSmall);
    }
    let cut = mantissa >> (64 - kept) << (64 - kept);
    inexact |= cut != mantissa;
    // `cut` has at most 53 bits, so both the conversion and the scaling are exact.
    let value = scale(cut as f64, power - 63);
    let problem = if inexact {
        FloatProblem::Inexact
    } else {
        FloatProblem::None
    };
    (value, problem)
}

/// Multiplies by a power of two in steps that stay inside the range of exponents.
fn scale(mut v: f64, mut power: i64) -> f64 {
    let two_to = |n: i64| f64::from_bits(((n + 1023) as u64) << 52);
    while power < -1000 {
        v *= two_to(-1000);
        power += 1000;
    }
    v * two_to(power)
}

/// The text of a string literal, with its escapes resolved. `span` is the place of the literal.
pub fn string(spelling: &str, span: Span, diags: &mut Diags) -> Text {
    if let Some(raw) = spelling.strip_prefix('R') {
        return Text::from(raw_text(raw));
    }
    let mut r = Escapes::new(spelling, span, true, diags);
    let mut out = List::new();
    while let Some(c) = r.next() {
        match c {
            Unit::Char(c) => {
                let mut utf8 = [0; 4];
                out.extend_from_slice(c.encode_utf8(&mut utf8).as_bytes());
            }
            Unit::Number(n) => out.push(n as u8),
        }
    }
    if core::str::from_utf8(&out).is_err() {
        diags.push(Diag::unsupported(
            span,
            "strings with bytes that are not UTF-8",
            "write the character itself, or its number as `\\u{...}`",
        ));
    }
    Text::from_utf8_lossy(&out)
}

fn raw_text(quoted: &str) -> &str {
    let Some((delimiter, rest)) = quoted.strip_prefix('"').and_then(|s| s.split_once('(')) else {
        return "";
    };
    rest.strip_suffix('"')
        .and_then(|s| s.strip_suffix(delimiter))
        .and_then(|s| s.strip_suffix(')'))
        .unwrap_or(rest)
}

/// The value of a character literal.
pub fn character(spelling: &str, span: Span, diags: &mut Diags) -> u32 {
    let before = diags.len();
    let mut r = Escapes::new(spelling, span, false, diags);
    let first = r.next();
    let more = r.next().is_some();
    let failed = diags.len() > before;
    match first {
        Some(c) if !more || failed => match c {
            Unit::Char(c) => c as u32,
            Unit::Number(n) => n,
        },
        _ if failed => 0,
        _ => {
            let d = Diag::error(
                10001,
                span,
                "a character literal must contain exactly one character",
            );
            diags.push(if more {
                d.help("use double quotes for a string")
            } else {
                d.help("write the character between the quotes, or `0` for the number zero")
            });
            0
        }
    }
}

enum Unit {
    Char(char),
    /// A byte of a string, or the value of a character literal.
    Number(u32),
}

/// Reads the characters between the quotes.
struct Escapes<'a, 'd> {
    text: &'a str,
    at: usize,
    span: Span,
    /// Offsets in the spelling are offsets in the source too, because nothing was removed.
    exact: bool,
    /// A string has to be UTF-8 in the end. A character literal is a number, which can be anything.
    in_string: bool,
    diags: &'d mut Diags,
}

impl<'a, 'd> Escapes<'a, 'd> {
    fn new(spelling: &'a str, span: Span, in_string: bool, diags: &'d mut Diags) -> Self {
        // The tokens of a damaged image can have any text.
        let is_quoted = spelling.starts_with(['"', '\'']);
        let spelling = if is_quoted { spelling } else { "\"" };
        let (quote, rest) = spelling.split_at(1);
        let text = match rest.strip_suffix(quote) {
            // A quote after an odd number of backslashes does not close the literal.
            Some(t) if t.bytes().rev().take_while(|&c| c == b'\\').count() % 2 == 0 => {
                &spelling[..t.len() + 1]
            }
            _ => spelling,
        };
        Escapes {
            text,
            at: 1,
            span,
            exact: (span.end.0 - span.start.0) as usize == spelling.len(),
            in_string,
            diags,
        }
    }
    fn wrong(&mut self, code: u32, start: usize, what: Text) -> Diag {
        let span = match self.exact {
            true => Span::at(self.span.start.offset(start), self.at - start),
            false => self.span,
        };
        Diag::error(code, span, what).token(self.span)
    }
    fn digits(&mut self, base: u32, max: usize) -> (u32, usize, bool) {
        let (mut value, mut count, mut overflow) = (0u32, 0, false);
        for c in self.text.as_bytes()[self.at..].iter().take(max) {
            let Some(d) = (*c as char).to_digit(base) else {
                break;
            };
            overflow |= value > (u32::MAX - d) / base;
            value = value.wrapping_mul(base).wrapping_add(d);
            count += 1;
        }
        self.at += count;
        (value, count, overflow)
    }
    /// Hexadecimal digits in braces. The opening brace has been read.
    fn braced(&mut self) -> Option<u32> {
        let (value, count, overflow) = self.digits(16, usize::MAX);
        let closed = self.text.as_bytes().get(self.at) == Some(&b'}');
        self.at += closed as usize;
        (closed && count > 0 && !overflow).then_some(value)
    }
    fn next(&mut self) -> Option<Unit> {
        loop {
            let start = self.at;
            let c = self.text[self.at..].chars().next()?;
            self.at += c.len_utf8();
            if c != '\\' {
                return Some(Unit::Char(c));
            }
            if let Some(unit) = self.escape(start) {
                return Some(unit);
            }
        }
    }
    fn escape(&mut self, start: usize) -> Option<Unit> {
        let c = self.text[self.at..].chars().next();
        self.at += c.map_or(0, char::len_utf8);
        let brace = self.text.as_bytes().get(self.at) == Some(&b'{');
        let plain = |c| Some(Unit::Char(c));
        let code_point = match c {
            Some(c @ ('\'' | '"' | '\\' | '?')) => return plain(c),
            Some('a') => return plain('\x07'),
            Some('b') => return plain('\x08'),
            Some('f') => return plain('\x0c'),
            Some('n') => return plain('\n'),
            Some('r') => return plain('\r'),
            Some('t') => return plain('\t'),
            Some('v') => return plain('\x0b'),
            Some(c @ ('0'..='7' | 'x')) => {
                let value = match c {
                    'x' if brace => {
                        self.at += 1;
                        self.braced()
                    }
                    'x' => match self.digits(16, usize::MAX) {
                        (value, 1.., false) => Some(value),
                        _ => None,
                    },
                    _ => {
                        self.at -= 1;
                        Some(self.digits(8, 3).0)
                    }
                };
                let Some(value) = value else {
                    return self.invalid(start);
                };
                if !self.in_string || value <= 0xFF {
                    return Some(Unit::Number(value));
                }
                let d = self
                    .wrong(
                        10009,
                        start,
                        text!("the value 0x{value:X} does not fit into one byte"),
                    )
                    .help("write `\\u{...}` for the number of a character");
                self.diags.push(d);
                return None;
            }
            Some('u') if brace => {
                self.at += 1;
                match self.braced() {
                    Some(value) => value,
                    None => return self.invalid(start),
                }
            }
            Some(c @ ('u' | 'U')) => {
                let want = if c == 'u' { 4 } else { 8 };
                let (value, count, _) = self.digits(16, want);
                if count != want {
                    let d = self
                        .wrong(
                            10008,
                            start,
                            text!("`\\{c}` needs exactly {want} hexadecimal digits"),
                        )
                        .help("write `\\u{...}` for any number of digits");
                    self.diags.push(d);
                    return None;
                }
                value
            }
            _ => return self.invalid(start),
        };
        if let Some(c) = char::from_u32(code_point) {
            return plain(c);
        }
        if !self.in_string {
            return Some(Unit::Number(code_point));
        }
        let d = self
            .wrong(
                10013,
                start,
                text!("U+{code_point:04X} is not the number of a character"),
            )
            .help("the numbers go up to 10FFFF, without D800 to DFFF");
        self.diags.push(d);
        None
    }
    fn invalid(&mut self, start: usize) -> Option<Unit> {
        let written = &self.text[start..self.at];
        let help = match written.as_bytes() {
            [_, _, b'{', ..] => "write hexadecimal digits between `{` and `}`, as in `\\u{20ac}`",
            [_, b'x', ..] => "write hexadecimal digits behind it, as in `\\x41`",
            _ => "remove the backslash, or write `\\\\` for a backslash",
        };
        let what = text!("`{written}` is not an escape sequence");
        let d = self.wrong(10007, start, what).help(help);
        self.diags.push(d);
        None
    }
}
