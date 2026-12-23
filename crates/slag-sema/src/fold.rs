//! Values that are known while compiling.
//!
//! Only integers, `bool` and enums are calculated here, because only they can be generic arguments, lengths or `case` labels. They may come from the elements of a constant array.
//! Everything else is left to the optimizer, which works on the finished program.

use crate::check::Fx;
use crate::tree::*;
use crate::world::*;
use slag_base::List;
use slag_ir::{Calc, Op, Term, TermId};

/// The calculation that an instruction stands for, and whether its operands change places.
fn calculation(op: Op) -> Option<(Calc, bool)> {
    Some(match op {
        Op::Add => (Calc::Add, false),
        Op::Sub => (Calc::Sub, false),
        Op::Mul => (Calc::Mul, false),
        Op::Div => (Calc::Div, false),
        Op::Rem => (Calc::Rem, false),
        Op::Shl => (Calc::Shl, false),
        Op::Shr => (Calc::Shr, false),
        Op::BitAnd => (Calc::And, false),
        Op::BitOr => (Calc::Or, false),
        Op::BitXor => (Calc::Xor, false),
        Op::Lt => (Calc::Lt, false),
        Op::Le => (Calc::Le, false),
        Op::Gt => (Calc::Lt, true),
        Op::Ge => (Calc::Le, true),
        Op::Eq => (Calc::Eq, false),
        Op::Ne => (Calc::Ne, false),
        Op::And => (Calc::LogicAnd, false),
        Op::Or => (Calc::LogicOr, false),
        Op::Neg => (Calc::Neg, false),
        Op::Not => (Calc::Not, false),
        Op::BitNot => (Calc::BitNot, false),
        Op::Select => (Calc::Select, false),
        _ => return None,
    })
}

impl Fx<'_> {
    /// Whether the checker calculates with values of this type.
    pub(crate) fn is_countable(&self, t: TermId) -> bool {
        t.as_scalar().is_some_and(|s| !s.is_float()) || self.w.is_enum(t).is_some()
    }
    /// The value of an expression as a term, if it is known or only depends on generic arguments.
    pub(crate) fn fold(&mut self, n: NodeId) -> Res<Option<TermId>> {
        let node = self.t.nodes[n];
        self.w.meter.work(1);
        if let NodeKind::Const(t) = node.kind {
            return Ok(Some(t));
        }
        let ty = node.ty;
        if !self.is_countable(self.w.innermost(ty)) {
            return Ok(None);
        }
        Ok(match node.kind {
            NodeKind::Index { base, index } if self.w.as_array(self.ty(base)).is_some() => {
                let index = self.fold(index)?.and_then(|i| self.w.terms.as_int(i));
                let Some(index) = index.and_then(|i| usize::try_from(i).ok()) else {
                    return Ok(None);
                };
                match self.fold(base)?.map(|t| self.w.terms.get(t)) {
                    Some(Term::Composite { items, .. }) => {
                        self.w.terms.list(items).get(index).copied()
                    }
                    _ => None,
                }
            }
            NodeKind::Local(l) => match self.t.locals[l].init {
                Some(n) => return self.fold(n),
                None => None,
            },
            NodeKind::Global(t) => match self.w.terms.get(t) {
                Term::Ref { sym, args } if self.w.as_array(ty).is_some() => {
                    match self.w.elements_of(sym)? {
                        Some(v) => Some(self.w.fill(v, args)?),
                        None => None,
                    }
                }
                _ => None,
            },
            NodeKind::Make(parts) if self.w.as_array(ty).is_some() => {
                let mut items = List::new();
                for n in List::from(self.t.args(parts)) {
                    match self.fold(n)? {
                        Some(v) => items.push(v),
                        None => return Ok(None),
                    }
                }
                let items = self.w.terms.add_list(&items);
                Some(self.w.terms.add(Term::Composite { ty, items }))
            }
            NodeKind::Zero if self.is_countable(ty) => Some(self.w.terms.value(ty, 0)),
            NodeKind::Cast(a) | NodeKind::Retype(a) if self.is_countable(self.ty(a)) => {
                let Some(v) = self.fold(a)? else {
                    return Ok(None);
                };
                Some(match self.w.terms.as_int(v) {
                    Some(bits) => self.w.terms.value(ty, bits as u64),
                    None => self.w.terms.calc(Calc::Cast, ty, &[v]),
                })
            }
            NodeKind::Op { args, .. } | NodeKind::Call { args, .. } => {
                // A function of the library may stand for an instruction, such as the operators for enums.
                let op = match node.kind {
                    NodeKind::Op { op, .. } => Some(op),
                    NodeKind::Call { func, .. } => match self.w.terms.get(func) {
                        Term::Ref { sym, .. } => self.w.ops.get(&sym).map(|&(op, _)| op),
                        _ => None,
                    },
                    _ => None,
                };
                let Some((op, swap)) = op.and_then(calculation) else {
                    return Ok(None);
                };
                let mut values = List::new();
                for a in List::from(self.t.args(args)) {
                    match self.fold(a)? {
                        Some(v) if self.is_countable(self.ty(a)) => values.push(v),
                        _ => return Ok(None),
                    }
                }
                if swap {
                    values.reverse();
                }
                // Division by zero has no value. It has been reported where it stands.
                if matches!(op, Calc::Div | Calc::Rem) && self.w.terms.as_int(values[1]) == Some(0)
                {
                    return Ok(None);
                }
                Some(self.w.terms.calc(op, ty, &values))
            }
            NodeKind::And(a, b) | NodeKind::Or(a, b) => {
                let op = match node.kind {
                    NodeKind::And(..) => Calc::LogicAnd,
                    _ => Calc::LogicOr,
                };
                match (self.fold(a)?, self.fold(b)?) {
                    (Some(a), Some(b)) => Some(self.w.terms.calc(op, ty, &[a, b])),
                    _ => None,
                }
            }
            NodeKind::Select { cond, yes, no } => {
                let Some(c) = self.fold(cond)? else {
                    return Ok(None);
                };
                match self.w.terms.as_int(c) {
                    Some(c) => return self.fold(if c != 0 { yes } else { no }),
                    None => match (self.fold(yes)?, self.fold(no)?) {
                        (Some(a), Some(b)) => Some(self.w.terms.calc(Calc::Select, ty, &[c, a, b])),
                        _ => None,
                    },
                }
            }
            _ => None,
        })
    }
}
