//! Calculations with specialization constants. A driver does them when it makes the pipeline.

use super::arith::simple;
use super::emit::{Emitter, Slot};
use super::names::op;
use slag_base::{List, text};
use slag_ir::*;

impl Emitter<'_> {
    /// The constant that an instruction gives for constants of which the host sets some.
    pub fn calculated(&mut self, op: Op, to: Type, args: &[ConstId]) -> u32 {
        let m = self.m;
        if let (Op::Load, Const::Global(g)) = (op, m.consts.get(args[0])) {
            return match self.slot(*g, 0) {
                Slot::Constant(id) => id,
                _ => self.internal(text!("a constant is calculated from a variable")),
            };
        }
        let ids: List<u32> = args.iter().map(|&a| self.constant(a)).collect();
        let from = match *m.consts.get(args[0]) {
            Const::Scalar(s, _) => s,
            Const::Calc { ty, .. } => m.ty(ty).scalar().unwrap_or(Scalar::F32),
            _ => Scalar::F32,
        };
        // Drivers calculate only with integers and `bool` here.
        let has_float = from.is_float() || to.scalar().is_none_or(Scalar::is_float);
        match (op, simple(op, from)) {
            _ if has_float => {}
            (Op::Cast, _) => return self.special_cast(ids[0], from, to),
            (Op::Select, _) => return self.special(op::Select, to, &ids),
            (Op::Shl | Op::Shr, Some(shift)) => {
                let is_small =
                    |c: &Const| matches!(c, Const::Scalar(_, n) if *n < from.bits() as u64);
                if is_small(m.consts.get(args[1])) {
                    return self.special(shift, to, &ids);
                }
                // SPIR-V leaves counts of the width and more undefined.
                let mask = self.number(from, from.bits() as u64 - 1);
                let by = self.special(op::BitwiseAnd, Type::Scalar(from), &[ids[1], mask]);
                return self.special(shift, to, &[ids[0], by]);
            }
            (_, Some(simple)) => return self.special(simple, to, &ids),
            _ => {}
        }
        self.unsupported(format_args!(
            "`{}` of a specialization constant in SPIR-V",
            op.name()
        ));
        0
    }
    fn special(&mut self, opcode: u16, ty: Type, args: &[u32]) -> u32 {
        let ty = Some(self.ty(ty));
        let mut words = List::from([opcode as u32]);
        words.extend_from_slice(args);
        self.w.declare(op::SpecConstantOp, ty, &words)
    }
    /// Gives a constant another type.
    pub fn special_cast(&mut self, x: u32, from: Scalar, to: Type) -> u32 {
        let Some(s) = to.scalar().filter(|s| *s != from) else {
            return x;
        };
        let zero = self.number(if s == Scalar::Bool { from } else { s }, 0);
        if s == Scalar::Bool {
            return self.special(op::INotEqual, to, &[x, zero]);
        }
        if from == Scalar::Bool {
            let one = self.number(s, 1);
            return self.special(op::Select, to, &[x, one, zero]);
        }
        if from.bits() == s.bits() {
            // `OpBitcast` is not among the instructions that drivers know here.
            return self.special(op::IAdd, to, &[x, zero]);
        }
        if !self.need((1, 4), "changing the width of a specialization constant") {
            return 0;
        }
        // The instructions extend by the sign of their own result.
        let (convert, wide) = match from.is_signed() {
            true => (op::SConvert, s.signed()),
            false => (op::UConvert, s.unsigned()),
        };
        let x = self.special(convert, Type::Scalar(wide), &[x]);
        self.special_cast(x, wide, to)
    }
}
