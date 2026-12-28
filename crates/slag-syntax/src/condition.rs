//! The conditions of `#if` and `#elif`.

use crate::codes;
use crate::expand::{Stream, spelling};
use crate::preprocess::{MAX_DEPTH, Preprocessor, to_int};
use crate::token::{Kind, Token};
use slag_base::{Diag, List, Severity, Span, Stop, text};

/// A condition while it is read. All values are 32-bit integers, as upstream has them.
pub(crate) struct Condition {
    stream: Stream,
    end: Span,
    depth: u32,
    /// Something was wrong and has been reported. What follows is of no interest.
    failed: bool,
}

/// How tightly an operator binds. Upstream puts `|` above `^`, unlike C.
fn strength(kind: Kind) -> u8 {
    match kind {
        Kind::Star | Kind::Slash | Kind::Percent => 10,
        Kind::Plus | Kind::Minus => 9,
        Kind::Shl | Kind::Shr => 8,
        Kind::Less | Kind::Greater | Kind::LessEq | Kind::GreaterEq => 7,
        Kind::EqEq | Kind::BangEq => 6,
        Kind::Amp => 5,
        Kind::Pipe => 4,
        Kind::Caret => 3,
        Kind::AmpAmp => 2,
        Kind::PipePipe => 1,
        _ => 0,
    }
}

impl Condition {
    pub(crate) fn new(tokens: List<Token>, end: Span) -> Self {
        Condition {
            stream: Stream::of_list(tokens),
            end,
            depth: 0,
            failed: false,
        }
    }
    pub(crate) fn evaluate(mut self, p: &mut Preprocessor) -> Result<bool, Stop> {
        let value = self.binary(p, 1)?;
        if let Some(t) = p.peek(&mut self.stream)? {
            let d = Diag::error(
                15103,
                t.span(),
                "the condition is complete here, but the line goes on",
            )
            .here("expected an operator or the end of the line");
            self.fail(p, d);
        }
        Ok(value != 0 && !self.failed)
    }
    fn fail(&mut self, p: &mut Preprocessor, d: Diag) {
        if !self.failed {
            p.cx.diags.push(d);
        }
        self.failed = true;
    }

    fn binary(&mut self, p: &mut Preprocessor, least: u8) -> Result<i32, Stop> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            let d = Diag::new(
                Severity::Error,
                codes::TOO_DEEP,
                self.end,
                "the condition is nested too deeply",
            )
            .help("compute parts of it in directives of their own");
            self.fail(p, d);
        }
        let mut left = self.unary(p)?;
        while let Some(t) = p.peek(&mut self.stream)?
            && strength(t.kind) >= least
            && !self.failed
        {
            p.next(&mut self.stream)?;
            let right = self.binary(p, strength(t.kind) + 1)?;
            left = self.apply(p, &t, left, right);
        }
        self.depth -= 1;
        Ok(left)
    }
    fn apply(&mut self, p: &mut Preprocessor, op: &Token, a: i32, b: i32) -> i32 {
        match op.kind {
            Kind::Star => a.wrapping_mul(b),
            Kind::Slash | Kind::Percent if b == 0 => {
                let d = Diag::error(15202, op.span(), "the condition divides by zero");
                self.fail(p, d);
                0
            }
            Kind::Slash => a.wrapping_div(b),
            Kind::Percent => a.wrapping_rem(b),
            Kind::Plus => a.wrapping_add(b),
            Kind::Minus => a.wrapping_sub(b),
            Kind::Shl => a.wrapping_shl(b as u32),
            Kind::Shr => a.wrapping_shr(b as u32),
            Kind::Less => (a < b) as i32,
            Kind::Greater => (a > b) as i32,
            Kind::LessEq => (a <= b) as i32,
            Kind::GreaterEq => (a >= b) as i32,
            Kind::EqEq => (a == b) as i32,
            Kind::BangEq => (a != b) as i32,
            Kind::Amp => a & b,
            Kind::Pipe => a | b,
            Kind::Caret => a ^ b,
            Kind::AmpAmp => (a != 0 && b != 0) as i32,
            _ => (a != 0 || b != 0) as i32,
        }
    }
    fn unary(&mut self, p: &mut Preprocessor) -> Result<i32, Stop> {
        // The signs before a value, without recursion because there may be any number of them.
        let mut signs = List::new();
        let mut value = loop {
            if self.failed {
                return Ok(0);
            }
            let Some(t) = p.next(&mut self.stream)? else {
                let d = Diag::error(15201, self.end, "the condition ends too early")
                    .here("expected a value here");
                self.fail(p, d);
                return Ok(0);
            };
            match t.kind {
                Kind::Minus | Kind::Bang | Kind::Tilde => signs.push(t.kind),
                Kind::LParen => {
                    let value = self.binary(p, 1)?;
                    let next = p.peek(&mut self.stream)?;
                    if next.is_some_and(|n| n.kind == Kind::RParen) {
                        p.next(&mut self.stream)?;
                    } else {
                        let d = Diag::error(
                            15200,
                            next.map_or(self.end, |n| n.span()),
                            "expected `)` in the condition",
                        )
                        .label(t.span(), "for this parenthesis");
                        self.fail(p, d);
                    }
                    break value;
                }
                Kind::Int => break to_int(spelling(&t, p.cx)),
                Kind::Ident => break self.word(p, &t),
                _ => {
                    let word = spelling(&t, p.cx);
                    let d = Diag::error(
                        15201,
                        t.span(),
                        text!("`{word}` cannot stand here in a condition"),
                    )
                    .here("expected a value");
                    let d = match t.kind {
                        Kind::Float | Kind::Str => {
                            d.help("conditions can only compute with integers")
                        }
                        _ => d,
                    };
                    self.fail(p, d);
                    return Ok(0);
                }
            }
        };
        while let Some(sign) = signs.pop() {
            value = match sign {
                Kind::Minus => value.wrapping_neg(),
                Kind::Bang => (value == 0) as i32,
                _ => !value,
            };
        }
        Ok(value)
    }
    fn word(&mut self, p: &mut Preprocessor, t: &Token) -> i32 {
        let known = match p.cx.names.get(t.text) {
            "defined" => match self.operand(p, t) {
                Some(name) => p.unit.macros.find(name.text).is_some(),
                None => false,
            },
            "__has_feature" => match self.operand(p, t) {
                Some(name) => p.cx.names.get(name.text) == "hlsl_vk_buffer_pointer",
                None => false,
            },
            word => {
                let d = Diag::warning(
                    15205,
                    t.span(),
                    text!("`{word}` is not a macro, so it counts as 0 here"),
                );
                p.cx.diags.push(match word {
                    "true" => d.help("write `1`, because conditions only know numbers"),
                    "false" => d.help("write `0`, because conditions only know numbers"),
                    _ => d.help(text!(
                        "define it above, or write `defined({word})` to ask whether it is defined"
                    )),
                });
                false
            }
        };
        known as i32
    }
    /// The name after `defined`, which is not expanded.
    fn operand(&mut self, p: &mut Preprocessor, what: &Token) -> Option<Token> {
        let mut next = p.next_raw(&mut self.stream);
        let open = next.filter(|t| t.kind == Kind::LParen);
        if open.is_some() {
            next = p.next_raw(&mut self.stream);
        }
        let word = p.cx.names.get(what.text);
        let Some(name) = next.filter(|t| t.kind == Kind::Ident) else {
            let place = next.map_or(self.end, |t| t.span());
            let d = Diag::error(15203, place, text!("`{word}` needs a name"));
            self.fail(p, d);
            return None;
        };
        if let Some(open) = open {
            let close = p.next_raw(&mut self.stream);
            if close.is_none_or(|t| t.kind != Kind::RParen) {
                let place = close.map_or(self.end, |t| t.span());
                let d = Diag::error(15203, place, text!("expected `)` after the name"))
                    .label(open.span(), "for this parenthesis");
                self.fail(p, d);
                return None;
            }
        }
        Some(name)
    }
}
