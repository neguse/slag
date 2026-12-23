//! Values that the source wants computed exactly as it is written.

use crate::body::Lower;
use slag_base::Name;
use slag_ir::{Op, Sym, TermId, Val, flags};
use slag_sema::flag;

impl Lower<'_> {
    /// Whether the word `precise` stands at a declaration.
    pub(crate) fn is_precise(&self, s: Sym) -> bool {
        self.w.syms[s].flags & flag::PRECISE != 0
    }
    /// Says that what leads to a value may not be fused or reordered, and gives the same value.
    ///
    /// The word belongs to a place, but the arithmetic can lie before a value or in another function.
    /// So the value goes through a variable of its own, and a pass follows it back from there.
    pub(crate) fn exact(&mut self, v: Val, ty: TermId) -> Val {
        if v.as_value().is_none() {
            return v;
        }
        let a = self.variable(Name::NONE, ty);
        let i = self.b.emit(Op::Store, 0, &[a, v], &[]);
        self.b.set_flags(i, flags::EXACT);
        self.b.val(Op::Load, 0, &[a], ty)
    }
}
