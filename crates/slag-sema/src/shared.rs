//! Parameters with `groupshared`, which refer to memory that a group of threads shares.
//!
//! Such a parameter is always a reference, because a copy of the memory would be another one that no other thread sees.

use crate::check::Fx;
use crate::tree::*;
use crate::world::*;
use slag_base::{Diag, text};
use slag_ir::Pass;
use slag_syntax::{Ast, DeclId, ModKind, Modifier, Word};

pub(crate) fn is_shared(mods: &[Modifier]) -> bool {
    has(mods, Word::GroupShared)
}

fn has(mods: &[Modifier], w: Word) -> bool {
    mods.iter().any(|m| m.kind == ModKind::Word(w))
}

/// How a parameter with these modifiers is passed. `None` when it is not a shared one.
pub(crate) fn shared_pass(mods: &[Modifier]) -> Option<Pass> {
    let is_fixed = has(mods, Word::Const) || has(mods, Word::RefReadOnly);
    is_shared(mods).then_some(match is_fixed {
        true => Pass::ConstRef,
        false => Pass::Ref,
    })
}

impl World {
    /// Reports a shared parameter that says that it is a copy.
    pub(crate) fn check_shared_parameter(&mut self, ast: &Ast, p: DeclId) {
        let mods = ast.mods(p);
        let is_copy = |m: &&Modifier| {
            let words = [
                Word::In,
                Word::Out,
                Word::InOut,
                Word::Borrow,
                Word::ConstRef,
            ];
            words.iter().any(|&w| m.kind == ModKind::Word(w))
        };
        let Some(m) = mods.iter().find(is_copy).filter(|_| is_shared(mods)) else {
            return;
        };
        let word = match m.kind {
            _ if has(mods, Word::In) && has(mods, Word::Out) => "inout",
            ModKind::Word(w) => w.text(),
            _ => "",
        };
        let what = text!("a 'groupshared' parameter refers to memory, so it cannot be '{word}'");
        let d = Diag::error(30707, m.span, what);
        self.diags.push(d.help(text!(
            "remove '{word}', or write 'const groupshared' for a parameter that is only for reading"
        )));
    }
}

impl Fx<'_> {
    /// Whether a parameter can refer to an argument, which is reported otherwise. `node` is what the function gets for it.
    pub(crate) fn check_shared_argument(
        &mut self,
        p: &Param,
        argument: NodeId,
        node: NodeId,
    ) -> bool {
        if !p.is_shared
            || self.is_error(argument)
            || self.ty(argument).is_error()
            || self.is_in_shared(node)
        {
            return true;
        }
        let name = text!("{}", self.w.name(p.name));
        let span = self.span(argument);
        let what = text!("'{name}' refers to 'groupshared' memory, but this argument is not there");
        let d = Diag::error(30711, span, what).token(self.token_of(span));
        self.report(d.help(text!(
            "pass a 'groupshared' variable or a part of one, or declare '{name}' without 'groupshared'"
        )));
        false
    }
    fn is_in_shared(&mut self, n: NodeId) -> bool {
        let mut at = n;
        loop {
            at = match self.t.nodes[at].kind {
                NodeKind::Global(t) => {
                    let head = self.w.head(t);
                    return head.is_some_and(|(s, _)| self.w.has(s, flag::SHARED));
                }
                NodeKind::Local(l) => return self.t.locals[l].is_shared,
                NodeKind::Field { base, .. } if self.w.is_class(self.ty(base)) => return false,
                NodeKind::Field { base, .. } | NodeKind::Super(base) => base,
                NodeKind::Index { base, .. } if self.w.pointee(self.ty(base)).is_none() => base,
                NodeKind::Swizzle { base, mask } if mask.len() == 1 => base,
                NodeKind::Picks { base, .. } if self.ty(at).as_scalar().is_some() => base,
                NodeKind::Retype(base) | NodeKind::Open(base) => base,
                _ => return false,
            };
        }
    }
}
