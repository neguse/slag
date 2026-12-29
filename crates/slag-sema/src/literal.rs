//! The types of integer literals.

use crate::check::Fx;
use crate::tree::NodeId;
use slag_base::{Diag, Span, text};
use slag_ir::{Scalar, TermId};
use slag_syntax::{IntSuffix, Radix};

/// One more than the largest `int`, and one more than the largest `int64_t`.
const INT_END: u64 = 1 << 31;
const LONG_END: u64 = 1 << 63;

/// The type of an integer literal, which is the first of a list that can hold the number.
///
/// Only a number that is not decimal can be a `uint` without a letter that says so, because such a number often means bits.
pub(crate) fn int_type(n: u64, suffix: IntSuffix, radix: Radix) -> TermId {
    let bits = radix == Radix::Other;
    TermId::scalar(match suffix {
        IntSuffix::Z if n < LONG_END || bits => return TermId::INT_PTR,
        IntSuffix::Z | IntSuffix::UZ => return TermId::UINT_PTR,
        IntSuffix::None | IntSuffix::L if n < INT_END => Scalar::I32,
        IntSuffix::None | IntSuffix::L if n <= u32::MAX.into() && bits => Scalar::U32,
        IntSuffix::U | IntSuffix::UL if n <= u32::MAX.into() => Scalar::U32,
        IntSuffix::None | IntSuffix::L | IntSuffix::LL if n < LONG_END => Scalar::I64,
        _ => Scalar::U64,
    })
}

/// The type of the smallest number of a signed type, whose digits alone do not fit that type.
fn smallest(n: u64, suffix: IntSuffix, radix: Radix) -> Option<TermId> {
    if radix != Radix::Decimal {
        return None;
    }
    Some(match (suffix, n) {
        (IntSuffix::None | IntSuffix::L, INT_END) => TermId::scalar(Scalar::I32),
        (IntSuffix::None | IntSuffix::L | IntSuffix::LL, LONG_END) => TermId::scalar(Scalar::I64),
        (IntSuffix::Z, LONG_END) => TermId::INT_PTR,
        _ => return None,
    })
}

impl Fx<'_> {
    pub(crate) fn int_literal(
        &mut self,
        n: u64,
        suffix: IntSuffix,
        radix: Radix,
        span: Span,
    ) -> NodeId {
        // GLSL gives a number that fits 32 bits the sign that its highest bit says, so the value alone does not tell what was written.
        let written = n;
        let (ty, n) = match self.w.units[self.unit].options.glsl {
            true => crate::glsl::int(n, suffix, radix),
            false => (int_type(n, suffix, radix), n),
        };
        let signed = matches!(
            suffix,
            IntSuffix::None | IntSuffix::L | IntSuffix::LL | IntSuffix::Z
        );
        if signed && radix == Radix::Decimal && written >= LONG_END {
            let (ty, letter) = match suffix {
                IntSuffix::Z => ("uintptr_t", "uz"),
                _ => ("uint64_t", "u"),
            };
            let message = text!("this number is too large for a signed type, so it is a '{ty}'");
            let help = text!("write '{written}{letter}' if an unsigned number is meant");
            self.report(Diag::warning(40004, span, message).help(help));
        }
        self.literal_node(n, ty, span)
    }

    /// `-2147483648` and the like, which are numbers of their own because their digits without the sign do not fit the type.
    pub(crate) fn smallest_literal(
        &mut self,
        n: u64,
        suffix: IntSuffix,
        radix: Radix,
        span: Span,
    ) -> Option<NodeId> {
        let ty = smallest(n, suffix, radix)?;
        Some(self.literal_node(n.wrapping_neg(), ty, span))
    }

    pub(crate) fn literal_node(&mut self, n: u64, ty: TermId, span: Span) -> NodeId {
        let v = self.w.terms.value(ty, n);
        let node = self.constant_node(v, ty, span);
        self.t.nodes[node].literal = true;
        node
    }
}
