//! What is said about an index that chooses nothing.
//!
//! The checker of functions, the expansion and the passes find such indexes one after the other, and a user should not see which of them it was.

use slag_base::{Code, Diag, Severity, Span, Text, text};

/// The number of the message.
pub const OUTSIDE: Code = Code::upstream(30029);

/// What an index chooses from.
pub struct Parts<'a> {
    /// What it is called, with the quotes if it is a type.
    pub whole: Text,
    /// What one of its parts is called.
    pub part: &'a str,
    /// How many parts there are, if that is known.
    pub count: Option<u32>,
}

impl Parts<'_> {
    /// The message about an index that is outside of them.
    pub fn refuse(&self, severity: Severity, at: Span, index: i64) -> Diag {
        let Parts { whole, part, count } = self;
        let s = if *count == Some(1) { "" } else { "s" };
        let what = match count {
            None => text!("index {index} is outside of {whole}"),
            Some(n) => text!("index {index} is outside of {whole}, which has {n} {part}{s}"),
        };
        let help = match count {
            Some(0) => text!("test the length first, because there is no {part} to choose"),
            Some(1) => text!("the only {part} has the index 0"),
            Some(n) => text!("the indexes go from 0 to {}", n - 1),
            None => text!("the first {part} has the index 0"),
        };
        Diag::new(severity, OUTSIDE, at, what).help(help)
    }
}
