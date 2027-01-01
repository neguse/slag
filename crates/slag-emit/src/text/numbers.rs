//! The last numbers that the compilers of a language take for what a shader shares with the host and with other stages.
//!
//! The source chooses these numbers, and without a message here only that compiler would say that there is no such place.
//! What a device allows is not here, because only the host knows that.

use super::Emitter;
use slag_base::{Diag, Span, text};
use slag_ir::*;

/// What a number belongs to.
#[derive(Clone, Copy)]
pub enum Numbered {
    RenderTarget,
    /// What a shader gets from the host for each vertex.
    Attribute,
    /// Every other value that one stage hands to the next.
    Location,
    Set,
    Binding,
    Attachment,
    Constant,
    /// How many threads a group has in one direction.
    Threads,
}

impl Numbered {
    /// What a message calls it, and the last number. `None` when the language has no end.
    fn last(self, lang: Lang) -> Option<(&'static str, u32)> {
        Some(match (lang, self) {
            (Lang::Metal, Numbered::RenderTarget) => ("render target", 7),
            (Lang::Metal, Numbered::Attribute) => ("vertex attribute", 30),
            (Lang::Metal | Lang::Wgsl, Numbered::Constant) => {
                ("specialization constant", u16::MAX.into())
            }
            (Lang::Glsl, Numbered::RenderTarget) => ("render target", 31),
            // The compiler of GLSL keeps each of these in a few bits, and all bits together mean that there is none.
            (Lang::Glsl, Numbered::Attribute | Numbered::Location) => ("location", 0xffe),
            (Lang::Glsl, Numbered::Set) => ("descriptor set", 0x3e),
            (Lang::Glsl, Numbered::Binding) => ("binding", 0xfffe),
            (Lang::Glsl, Numbered::Attachment) => ("input attachment", 0xfe),
            // It reads the others as numbers with a sign.
            (Lang::Glsl, Numbered::Constant) => ("specialization constant", i32::MAX as u32),
            (Lang::Glsl, Numbered::Threads) => ("number of threads", i32::MAX as u32),
            _ => return None,
        })
    }
}

impl Emitter<'_> {
    /// Reports a number behind the last one. Without a place in `at`, the message is about the function.
    pub fn check_number(&mut self, what: Numbered, n: u32, at: Span) {
        let Some((what, last)) = what.last(self.lang).filter(|&(_, last)| n > last) else {
            return;
        };
        let what = text!(
            "this shader needs the {what} {n}, and the last one in {} is {last}",
            self.lang.title()
        );
        let help = match self.lang {
            Lang::Glsl => "choose a smaller number, or compile for SPIR-V, which has more of them",
            _ => "choose a smaller number",
        };
        self.diags
            .push(Diag::error(55204, at.or(self.span), what).help(help));
    }
}
