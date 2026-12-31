//! Numbers that follow from specialization constants. The host sets these when it makes a pipeline, so the program only has the calculation.
//!
//! A type can also have a variable where its interface asks for a constant. What follows from it is computed where it is used.

use crate::Expansion;
use crate::func::{Copying, Replace};
use slag_base::{Diag, List, Set, text};
use slag_ir::fold::{self, split};
use slag_ir::{
    Calc, Const, ConstId, Edit, Generic, InstId, ListId, Mono, Op, Operand, Scalar, Space, Sym,
    Term, TermId, Val,
};
use slag_sema::{Kind, Res, World};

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
        Calc::Read => Op::Load,
        _ => return None,
    })
}

impl Expansion {
    /// The constant for a calculation with specialization constants. `None` when it is too long or needs something else, such as a variable.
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
        let Some(mut op) = instruction(op).filter(|&op| op != Op::Load) else {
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
        let what = text!("the length '{}', which is not known here,", w.show(t));
        self.unsupported(
            w,
            what,
            "write the length as a number, or as a 'static const' that is calculated from numbers",
        );
        Ok(self.module.consts.add(Const::Scalar(Scalar::I32, 1)))
    }
    /// Reports a number that decides about code or a type, although only the host or the shader knows it.
    pub(crate) fn report_late(&mut self, w: &mut World, t: TermId) {
        let what = w.show(t);
        let (who, help) = match is_computed(w, t) {
            true => (
                "the shader calculates it",
                "use a number here, or a 'static const' that is calculated from numbers",
            ),
            false => (
                "the host sets it later",
                "only the length of an array can follow from a specialization constant: use a 'static const' here",
            ),
        };
        let what =
            text!("the value of '{what}' has to be known when the program is compiled, but {who}");
        w.diags.push(Diag::error(39999, self.at, what).help(help));
    }
}

/// Whether a number follows from a variable that the program computes when it starts.
fn is_computed(w: &World, t: TermId) -> bool {
    // The same number can be in a term very often.
    let mut seen = Set::new();
    let mut open = List::from([t]);
    while let Some(t) = open.pop() {
        if let Term::Calc { op, args, .. } = w.terms.get(t)
            && w.terms.is_specialized(t)
            && seen.insert(t)
        {
            if op == Calc::Read {
                return true;
            }
            open.extend(w.terms.list(args).iter().copied());
        }
    }
    false
}

impl Replace<'_> {
    /// Computes the constants of an instruction that follow from variables.
    pub(crate) fn read_constants(&mut self, c: &mut Copying<'_>, id: InstId) {
        for n in 0..c.src.args(id).len() {
            let Operand::Const(t) = c.src.args(id)[n].operand::<TermId>() else {
                continue;
            };
            let terms = &self.w.terms;
            if !terms.is_open(t)
                && !terms.has_proj(t)
                && !terms.is_read(t)
                && self.variable_named(t).is_none()
            {
                continue;
            }
            let t = self.fill(t);
            // The operand of a block of code can also be a type.
            let is_value = match self.w.terms.get(t) {
                Term::Calc { .. } | Term::Composite { .. } => self.w.terms.is_read(t),
                _ => self.variable_named(t).is_some(),
            };
            if is_value {
                self.read(c, t);
            }
        }
    }
    fn variable_named(&self, t: TermId) -> Option<(Sym, ListId)> {
        match self.w.terms.get(t) {
            Term::Ref { sym, args } if self.w.kind(sym) == Kind::Global => Some((sym, args)),
            _ => None,
        }
    }
    /// The value of a constant. One that has to be computed is in [`Replace::chosen`] afterwards.
    fn read(&mut self, c: &mut Copying<'_>, t: TermId) -> Val {
        if self.chosen.contains_key(&t) {
            return self.constant(t);
        }
        if let Some((s, args)) = self.variable_named(t) {
            let r = self.w.is_read_anew(s);
            return match self.caught(r) {
                Some(true) => self.read_anew(c, t, s, args),
                _ => self.constant(t),
            };
        }
        if !self.w.terms.is_read(t) {
            return self.constant(t);
        }
        let (op, ty, parts) = match self.w.terms.get(t) {
            Term::Calc { op, ty, args } => (instruction(op), ty, args),
            Term::Composite { ty, items } => (Some(Op::Make), ty, items),
            _ => return self.constant(t),
        };
        let Some(op) = op else {
            return self.constant(t);
        };
        let mut args = List::new();
        for part in List::from(self.w.terms.list(parts)) {
            args.push(self.read(c, part));
        }
        let ty = Edit::<Generic, Mono>::ty(self, ty);
        let v = match op == Op::Cast && self.val_type(c, args[0]) == ty {
            true => args[0],
            false => c.out.val(op, 0, &args, ty),
        };
        self.chosen.insert(t, v);
        v
    }
    /// Computes the constant of a type for one place that names it.
    ///
    /// The code around it asks for an address, so the value gets a variable of its own.
    fn read_anew(&mut self, c: &mut Copying<'_>, t: TermId, s: Sym, args: ListId) -> Val {
        let r = self.x.init_function(self.w, s, args);
        let init = self.caught(r);
        let r = self.w.type_of(s).and_then(|ty| self.w.fill(ty, args));
        let (Some(init), Some(ty)) = (init, self.caught(r)) else {
            return self.constant(t);
        };
        let ty = Edit::<Generic, Mono>::ty(self, ty);
        let v = c.out.val(Op::Call, init.0, &[], ty);
        let place = self.x.module.types.ptr(ty, Space::Local);
        let var = c.out.val(Op::Var, 0, &[], place);
        c.out.emit(Op::Store, 0, &[var, v], &[]);
        self.chosen.insert(t, var);
        var
    }
}
