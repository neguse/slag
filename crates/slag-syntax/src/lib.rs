//! From source text to a syntax tree.
//!
//! The stages are: [`lex`] turns text into tokens, [`preprocess`] follows directives and expands macros, and [`parse`] builds the tree.
//! None of them looks at the outside world. A missing source ends the stage with [`Stop::NeedSource`], and the host tries again.
//!
//! [`Stop::NeedSource`]: slag_base::Stop::NeedSource
#![no_std]
#![forbid(unsafe_code)]
#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

pub mod about;
pub mod ahead;
pub mod asm;
pub mod ast;
mod condition;
mod dump;
mod expand;
pub mod lex;
pub mod literal;
pub mod macros;
pub mod markdown;
pub mod parse;
pub mod preprocess;
pub mod token;
pub mod warnings;

pub use about::{About, WordPlace};
pub use asm::*;
pub use ast::*;
pub use dump::{dump, dump_expr, dump_stmt};
pub use parse::{
    Dialect, NameClass, Options, Oracle, SPELLINGS, attribute_name, parse_body, parse_expression,
    parse_module,
};
pub use preprocess::{Files, Language, Reader, Unit, preprocess};
pub use token::{Kind, Token, TokenId, TokenRange, Tokens, spelled};
pub use warnings::Warnings;

use slag_base::{Diags, Holder, Meter, Names, Sources, Stop};

/// The parts of a session that every stage writes to.
pub struct Context<'a> {
    pub names: &'a mut Names,
    pub sources: &'a mut Sources,
    pub diags: &'a mut Diags,
    pub meter: &'a mut Meter,
}

impl Context<'_> {
    /// Ends the work when it takes too long, or when more is held than the host allows. `bytes` tells how many the file takes that is being read.
    fn check(&mut self, bytes: impl FnOnce() -> usize) -> Result<(), Stop> {
        if self.meter.is_due() {
            let texts = self.names.bytes() + self.sources.bytes();
            let now = [(Holder::Sources, texts), (Holder::File, bytes())];
            self.meter.hold(&now);
        }
        self.meter.check()
    }
}

/// Problems that upstream has no number for.
pub mod codes {
    use slag_base::Code;

    /// Parentheses, blocks, types or macro calls are nested more deeply than the stack allows.
    pub const TOO_DEEP: Code = Code::own(100);
    /// `/*` without `*/`.
    pub const OPEN_COMMENT: Code = Code::own(101);
    /// Macros make more tokens than anyone could have wanted.
    pub const TOO_MANY: Code = Code::own(102);
}
