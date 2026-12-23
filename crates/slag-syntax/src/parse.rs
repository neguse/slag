//! Tokens to a syntax tree.

use crate::Context;
use crate::ast::{Ast, StmtId};
use crate::token::{TokenRange, Tokens};
use slag_base::{Name, Stop};

/// What the source language is like in one translation unit.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Options {
    /// The language version: 2018, 2025 or 2026.
    pub version: u32,
    /// Words and forms that only GLSL has are accepted.
    pub glsl: bool,
    /// The core library may use words that other modules may not.
    pub library: bool,
}

/// What a name stands for, as far as the parser needs to know.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct NameClass {
    pub is_type: bool,
    /// `<` after the name starts a list of arguments.
    pub is_generic: bool,
}

/// Tells the parser of a body what the names outside the body are.
pub trait Oracle {
    /// `None` when the name is not declared.
    fn classify(&mut self, name: Name) -> Option<NameClass>;
}

/// Reads all declarations of a translation unit. Bodies of functions are only skipped.
pub fn parse_module(tokens: &Tokens, options: Options, cx: &mut Context) -> Result<Ast, Stop> {
    let _ = (tokens, options, cx);
    todo!()
}

/// Reads the body of a function, which `range` gives with its braces.
pub fn parse_body(
    tokens: &Tokens,
    range: TokenRange,
    options: Options,
    oracle: &mut dyn Oracle,
    cx: &mut Context,
) -> Result<(Ast, StmtId), Stop> {
    let _ = (tokens, range, options, oracle, cx);
    todo!()
}
