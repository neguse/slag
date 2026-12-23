//! Reads and writes fields that are only some bits of an integer in memory.

use super::Lower;
use slag_ir::{Op, TermId, Val};
use slag_sema::Bits;

impl Lower<'_> {
    /// The integer `v` of type `from` holds the bits. The value gets the type `ty`.
    pub(super) fn take_bits(&mut self, v: Val, from: TermId, bits: Bits, ty: TermId) -> Val {
        let Some(whole) = from.as_scalar() else {
            return Val::constant(TermId::ERROR);
        };
        if bits.width == 0 {
            return self.zero(ty);
        }
        // The highest bit of the field has to become that of the integer, so that the shift back repeats the sign.
        let signed = self.w.is_signed(ty);
        let of = TermId::scalar(if signed { whole.signed() } else { whole });
        let v = self.changed(v, from, of);
        let above = whole.bits() - bits.start - bits.width;
        let v = self.shifted(Op::Shl, v, of, above);
        let v = self.shifted(Op::Shr, v, of, whole.bits() - bits.width);
        self.changed(v, of, ty)
    }
    /// The integer `old` of type `ty` with the lowest bits of `v` in place of the field.
    pub(super) fn replace_bits(
        &mut self,
        old: Val,
        ty: TermId,
        bits: Bits,
        v: Val,
        of: TermId,
    ) -> Val {
        let Some(whole) = ty.as_scalar() else {
            return Val::constant(TermId::ERROR);
        };
        let ones = match bits.width {
            0 => return old,
            64 => u64::MAX,
            n => (1 << n) - 1,
        };
        let mask = ones << bits.start;
        let all = u64::MAX >> (64 - whole.bits());
        let v = self.changed(v, of, ty);
        if mask == all {
            return v;
        }
        let v = self.shifted(Op::Shl, v, ty, bits.start);
        let [mask, others] = [mask, all & !mask].map(|n| Val::constant(self.w.terms.value(ty, n)));
        let v = self.b.val(Op::BitAnd, 0, &[v, mask], ty);
        let old = self.b.val(Op::BitAnd, 0, &[old, others], ty);
        self.b.val(Op::BitOr, 0, &[old, v], ty)
    }
    fn shifted(&mut self, op: Op, v: Val, ty: TermId, by: u32) -> Val {
        if by == 0 {
            return v;
        }
        let by = self.w.terms.value(ty, by as u64);
        self.b.val(op, 0, &[v, Val::constant(by)], ty)
    }
    fn changed(&mut self, v: Val, from: TermId, to: TermId) -> Val {
        match from == to {
            true => v,
            false => self.b.val(Op::Cast, 0, &[v], to),
        }
    }
}
