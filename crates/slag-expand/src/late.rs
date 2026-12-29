//! Numbers that follow from specialization constants. The host sets these when it makes a pipeline, so the program only has the calculation.

use crate::Expansion;
use slag_base::{Diag, List, text};
use slag_ir::fold::{self, split};
use slag_ir::{Calc, Const, ConstId, Op, Scalar, Term, TermId};
use slag_sema::{Res, World};

/// The instruction for a calculation, or `None` for one that asks about types or about the target.
fn instruction(op: Calc) -> Option<Op> {
    Some(match op {
        Calc::Add => Op::Add,
        Calc::Sub => Op::Sub,
        Calc::Mul => Op::Mul,
        Calc::Div => Op::Div,
        Calc::Rem => Op::Rem,
        Calc::Shl => Op::Shl,
        Calc::Shr => Op::Shr,
        Calc::And => Op::BitAnd,
        Calc::Or => Op::BitOr,
        Calc::Xor => Op::BitXor,
        Calc::Lt => Op::Lt,
        Calc::Le => Op::Le,
        Calc::Eq => Op::Eq,
        Calc::Ne => Op::Ne,
        Calc::LogicAnd => Op::And,
        Calc::LogicOr => Op::Or,
        Calc::Neg => Op::Neg,
        Calc::BitNot => Op::BitNot,
        Calc::Not => Op::Not,
        Calc::Select => Op::Select,
        Calc::Cast => Op::Cast,
        _ => return None,
    })
}

impl Expansion {
    /// The constant for a calculation with specialization constants. `None` when it is too long or needs something else.
    pub(crate) fn late_constant(&mut self, w: &mut World, t: TermId) -> Res<Option<ConstId>> {
        if !w.terms.is_specialized(t) {
            return self.constant(w, t);
        }
        if let Some(&known) = self.late.get(&t) {
            return Ok(known);
        }
        let made = self.new_late_constant(w, t)?;
        self.late.insert(t, made);
        Ok(made)
    }
    fn new_late_constant(&mut self, w: &mut World, t: TermId) -> Res<Option<ConstId>> {
        w.meter.work(1);
        let Term::Calc { op, ty, args } = w.terms.get(t) else {
            return Ok(None);
        };
        let args = List::from(w.terms.list(args));
        let ty = self.ty(w, ty)?;
        if op == Calc::Specialized {
            let g = self.global(w, args[0])?;
            let from = self.module.consts.add(Const::Global(g));
            return Ok(Some(self.module.consts.add(Const::Calc {
                op: Op::Load,
                ty,
                args: List::from([from]),
            })));
        }
        let Some(mut op) = instruction(op) else {
            return Ok(None);
        };
        let mut parts = List::new();
        for a in args {
            match self.late_constant(w, a)? {
                Some(c) => parts.push(c),
                None => return Ok(None),
            }
        }
        // Sums and products have their number at the end, and the reference compiler writes it first.
        // It writes comparisons as they are in the source, where a number mostly comes last, but a term only knows `<` and `<=`.
        let is_number = |c: ConstId| matches!(self.module.consts.get(c), Const::Scalar(..));
        let swapped = match op {
            Op::Add | Op::Mul if is_number(parts[1]) => Some(op),
            Op::Lt if is_number(parts[0]) => Some(Op::Gt),
            Op::Le if is_number(parts[0]) => Some(Op::Ge),
            _ => None,
        };
        if let Some(swapped) = swapped {
            op = swapped;
            parts.swap(0, 1);
        }
        let (mut tables, _) = split(&mut self.module);
        Ok(fold::calculation(&mut tables, op, 0, &parts, ty))
    }
    /// The length of an array that the host decides.
    pub(crate) fn late_length(&mut self, w: &mut World, t: TermId) -> Res<ConstId> {
        let t = w.norm(t)?;
        if let Some(c) = self.late_constant(w, t)? {
            return Ok(c);
        }
        let what = text!("the length '{}', which the host decides,", w.show(t));
        self.unsupported(w, what, "write the length as a number or a 'static const'");
        Ok(self.module.consts.add(Const::Scalar(Scalar::I32, 1)))
    }
    /// Reports a number that decides about code or a type, although only the host knows it.
    pub(crate) fn report_late(&mut self, w: &mut World, t: TermId) {
        let what = w.show(t);
        let d = Diag::error(
            39999,
            self.at,
            text!(
                "the value of '{what}' has to be known when the program is compiled, but the host sets it later"
            ),
        );
        w.diags.push(d.help(
            "only the length of an array can follow from a specialization constant: use a 'static const' here",
        ));
    }
}
