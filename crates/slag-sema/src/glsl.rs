//! What looks like Slang in a file of GLSL and means something else.

use crate::check::{Fx, int_type};
use crate::tree::{NodeId, NodeKind};
use crate::world::*;
use slag_base::{Code, Diag, Severity, Span, text};
use slag_ir::{Scalar, Sym, Term, TermId};
use slag_syntax::{IntSuffix, Radix, Word};

const NO_DIAGONAL: Code = Code::own(201);

/// The type and the bits of an integer literal.
///
/// Without a letter behind it, a number of up to 32 bits is an `int` with these bits, also when the highest one is set.
/// Hash functions depend on that, because `0xffffffff >> 1` is -1 then.
pub(crate) fn int(n: u64, suffix: IntSuffix, radix: Radix) -> (TermId, u64) {
    match (suffix, u32::try_from(n)) {
        (IntSuffix::None, Ok(bits)) => (TermId::scalar(Scalar::I32), bits as i32 as i64 as u64),
        _ => (int_type(n, suffix, radix), n),
    }
}

// Variables outside of functions. In Slang the host provides each of them that is not `static`.
// In GLSL only those are its own that say so, or whose type is that of a resource.

impl World {
    /// Makes sure that the flags of a variable are final. In GLSL they follow from its type.
    pub fn own_global(&mut self, s: Sym) -> Res<()> {
        if self.is_undecided(s) {
            self.type_of(s)?;
        }
        Ok(())
    }
    /// Whether the type of a variable decides to whom it belongs.
    fn is_undecided(&self, s: Sym) -> bool {
        const DECIDED: u32 = flag::STATIC | flag::SHARED | flag::UNIFORM;
        let data = &self.syms[s];
        if data.kind != Kind::Global
            || data.flags & DECIDED != 0
            || !self.units[data.unit].options.glsl
            || self.owner(s).is_some()
        {
            return false;
        }
        let ast = &self.units[data.unit].ast;
        let is_exchanged = ast.has(data.decl, Word::In) || ast.has(data.decl, Word::Out);
        !is_exchanged && self.specializer(ast, data.decl).is_none()
    }
    /// Notes that a variable belongs to the program, once its type is known.
    pub(crate) fn own_with(&mut self, s: Sym, ty: TermId) -> Res<()> {
        if self.is_undecided(s) && !self.holds_resources(ty)? {
            self.syms[s].flags |= flag::STATIC;
        }
        Ok(())
    }
}

impl Fx<'_> {
    /// Warns about `mat4(1.0)`, which is the identity in GLSL.
    ///
    /// Upstream fills all of the matrix, and shaders that come from there rely on what they see.
    pub(crate) fn warn_about_diagonal(&mut self, to: TermId, n: NodeId, span: Span) {
        let is_zero = match self.t.nodes[n].kind {
            NodeKind::Const(v) => matches!(self.w.terms.get(v), Term::Value { bits: 0, .. }),
            _ => false,
        };
        if !self.w.units[self.unit].options.glsl
            || is_zero
            || self.w.as_matrix(to).is_none()
            || self.ty(n).as_scalar().is_none()
        {
            return;
        }
        let t = self.show(to);
        let what = text!("this gives every element of '{t}' the value, not only the diagonal");
        let d = Diag::new(Severity::Warning, NO_DIAGONAL, span, what);
        self.report(
            d.help("GLSL has zeros beside the diagonal, so write all columns if you want that"),
        );
    }
}
