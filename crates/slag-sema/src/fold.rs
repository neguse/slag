//! Values that are known while compiling.
//!
//! Only integers, `bool` and enums are calculated here, because only they can be generic arguments, lengths or `case` labels. They may come from the elements of a constant array.
//! Everything else is left to the optimizer, which works on the finished program.

use crate::check::Fx;
use crate::tree::*;
use crate::world::*;
use slag_base::{Id, List, Table, list};
use slag_ir::{Calc, Op, Term, TermId};

/// What is known about the value of a node.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Folded {
    NotAsked,
    /// It is only known while the program runs.
    Nothing,
    To(TermId),
}

/// What has been found out about the first nodes of a tree. It holds for as long as the nodes are there.
#[derive(Default)]
pub(crate) struct Answers {
    folds: Table<NodeId, Folded>,
    /// For a list, the types that somebody wanted it for, and whether it can give them a value.
    fits: Table<NodeId, List<(TermId, bool)>>,
}

impl Answers {
    /// Forgets the nodes from this one on. The next ones get the same numbers.
    pub(crate) fn truncate(&mut self, len: usize) {
        self.folds.truncate(len);
        self.fits.truncate(len);
    }
    /// Whether a list can give a value to a type, if somebody has asked before.
    pub(crate) fn fits(&self, list: NodeId, to: TermId) -> Option<bool> {
        let known = self.fits.get(list)?;
        known.iter().find(|k| k.0 == to).map(|k| k.1)
    }
    pub(crate) fn keep_fits(&mut self, list: NodeId, to: TermId, fits: bool) {
        if self.fits.len() <= list.index() {
            self.fits.resize(list.index() + 1, List::new());
        }
        self.fits[list].push((to, fits));
    }
}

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

impl World {
    /// Whether the checker calculates with values of this type.
    pub(crate) fn is_countable(&self, t: TermId) -> bool {
        t.as_scalar().is_some_and(|s| !s.is_float()) || self.is_enum(t).is_some()
    }
}

impl Fx<'_> {
    /// The same value as a constant, when generic arguments decide it.
    ///
    /// Each copy of the function then has only the code that can run for its arguments.
    /// A generic function that calls itself with other arguments would never end without this.
    pub(crate) fn decided(&mut self, n: NodeId) -> Res<NodeId> {
        let node = self.t.nodes[n];
        if matches!(node.kind, NodeKind::Const(_)) {
            return Ok(n);
        }
        Ok(match self.fold(n)? {
            Some(t) if self.always_has_value(t) => {
                let named = self.is_from_names(n);
                let c = self.constant_node(t, node.ty, node.span);
                self.t.nodes[c].named = named;
                c
            }
            _ => n,
        })
    }
    /// Whether the value of a constant expression needs a constant that is declared outside of functions.
    fn is_from_names(&self, n: NodeId) -> bool {
        let truth = |n: NodeId| match self.t.nodes[n].kind {
            NodeKind::Const(v) => self.w.terms.as_int(v).map(|v| v != 0),
            _ => None,
        };
        let mut open = list![n];
        while let Some(n) = open.pop() {
            let node = self.t.nodes[n];
            if node.named {
                return true;
            }
            match node.kind {
                // Nobody asks for the second operand when the first one decides.
                NodeKind::And(a, _) if truth(a) == Some(false) => open.push(a),
                NodeKind::Or(a, _) if truth(a) == Some(true) => open.push(a),
                NodeKind::Select { cond, yes, no } if let Some(is_yes) = truth(cond) => {
                    open.extend([cond, if is_yes { yes } else { no }]);
                }
                _ => open.extend(self.t.operands(n)),
            }
        }
        false
    }
    /// Whether a term is a number for all arguments. A division by zero has none, and the size of a type can depend on the target.
    fn always_has_value(&self, t: TermId) -> bool {
        match self.w.terms.get(t) {
            Term::Calc { op, args, .. } => {
                let args = self.w.terms.list(args);
                let second = || args.get(1).and_then(|&t| self.w.terms.as_int(t));
                let is_total = match op {
                    Calc::Div | Calc::Rem => second().is_some_and(|n| n > 0),
                    Calc::Shl | Calc::Shr => second().is_some_and(|n| (0..32).contains(&n)),
                    Calc::SizeOf | Calc::AlignOf => false,
                    _ => true,
                };
                is_total && args.iter().all(|&a| self.always_has_value(a))
            }
            _ => true,
        }
    }
    /// The value of an expression as a term, if it is known or only depends on generic arguments.
    pub(crate) fn fold(&mut self, n: NodeId) -> Res<Option<TermId>> {
        let v = self.fold_late(n)?;
        Ok(v.filter(|&t| !self.w.terms.is_specialized(t)))
    }
    /// The same, and values that also depend on specialization constants.
    ///
    /// Only the length of an array can be such a value. Everywhere else the program has to know the number itself.
    /// Each part of a long condition asks for the value of everything to its left, so the answers are kept.
    pub(crate) fn fold_late(&mut self, n: NodeId) -> Res<Option<TermId>> {
        if let NodeKind::Const(t) = self.t.nodes[n].kind {
            return Ok(Some(t));
        }
        let len = self.t.nodes.len();
        self.answers.folds.resize(len, Folded::NotAsked);
        let mut chain = List::new();
        let mut next = Some(n);
        while let Some(n) = next
            && self.answers.folds[n] == Folded::NotAsked
        {
            chain.push(n);
            next = self.first_counted(n);
        }
        while let Some(n) = chain.pop() {
            let v = self.fold_at(n)?;
            self.answers.folds[n] = v.map_or(Folded::Nothing, Folded::To);
        }
        Ok(match self.answers.folds[n] {
            Folded::To(t) => Some(t),
            _ => None,
        })
    }
    /// The first operand of an operator that this file calculates.
    fn first_counted(&self, n: NodeId) -> Option<NodeId> {
        let node = self.t.nodes[n];
        if !self.w.is_countable(node.ty) {
            return None;
        }
        match node.kind {
            NodeKind::Cast(a) | NodeKind::Retype(a) | NodeKind::And(a, _) | NodeKind::Or(a, _) => {
                Some(a)
            }
            NodeKind::Op { args, .. } | NodeKind::Call { args, .. } => {
                self.t.args(args).first().copied()
            }
            _ => None,
        }
    }
    fn fold_at(&mut self, n: NodeId) -> Res<Option<TermId>> {
        let node = self.t.nodes[n];
        self.w.meter.work(1);
        if let NodeKind::Const(t) = node.kind {
            return Ok(Some(t));
        }
        let ty = node.ty;
        match node.kind {
            NodeKind::Expand(a) => {
                let over = self.w.terms.pack(&[ty]);
                let v = self.fold_late(a)?;
                return Ok(v.map(|v| self.w.terms.expand(v, over)));
            }
            NodeKind::Each(a) if self.w.terms.is_pack_type(self.ty(a)) => {
                let v = self.fold_late(a)?;
                return Ok(v.map(|v| self.w.terms.each(v, 0)));
            }
            NodeKind::Take(take, a) => {
                let v = self.fold_late(a)?;
                return Ok(v.map(|v| match take {
                    Take::First => self.w.terms.end(v, false),
                    Take::Last => self.w.terms.end(v, true),
                    Take::WithoutFirst => self.w.terms.trim(v, false),
                    Take::WithoutLast => self.w.terms.trim(v, true),
                }));
            }
            NodeKind::Make(parts) if self.pack_in(ty).is_some() => {
                let mut items = List::new();
                for n in List::from(self.t.args(parts)) {
                    let is_pack = self.w.terms.is_pack_type(self.ty(n));
                    match self.fold_late(n)? {
                        Some(v) if is_pack => items.extend(self.w.terms.entries(v)),
                        Some(v) => items.push(v),
                        None => return Ok(None),
                    }
                }
                return Ok(Some(self.w.terms.pack(&items)));
            }
            _ => {}
        }
        if !self.w.is_countable(self.w.innermost(ty)) {
            return Ok(None);
        }
        Ok(match node.kind {
            NodeKind::Index { base, index } if self.w.as_array(self.ty(base)).is_some() => {
                let index = self.fold_late(index)?.and_then(|i| self.w.terms.as_int(i));
                let Some(index) = index.and_then(|i| usize::try_from(i).ok()) else {
                    return Ok(None);
                };
                match self.fold_late(base)?.map(|t| self.w.terms.get(t)) {
                    Some(Term::Composite { items, .. }) => {
                        self.w.terms.list(items).get(index).copied()
                    }
                    _ => None,
                }
            }
            NodeKind::Local(l) => match self.t.locals[l].init {
                Some(n) => return self.fold_late(n),
                None => None,
            },
            NodeKind::Global(t) => match self.w.terms.get(t) {
                Term::Ref { sym, .. } if self.w.is_specialized(sym) => {
                    Some(self.w.terms.calc(Calc::Specialized, ty, &[t]))
                }
                Term::Ref { sym, args } => {
                    let v = match self.w.as_array(ty) {
                        Some(_) => self.w.elements_of(sym)?,
                        // A constant with a number is that number already, and this one depends on the host.
                        None if !self.w.is_constant(sym) || self.w.is_recursive(sym, args)? => None,
                        None => self.w.late_value(sym)?,
                    };
                    match v {
                        Some(v) => Some(self.w.fill(v, args)?),
                        None => None,
                    }
                }
                _ => None,
            },
            NodeKind::Make(parts) if self.w.as_array(ty).is_some() => {
                let mut items = List::new();
                for n in List::from(self.t.args(parts)) {
                    match self.fold_late(n)? {
                        Some(v) => items.push(v),
                        None => return Ok(None),
                    }
                }
                let items = self.w.terms.add_list(&items);
                Some(self.w.terms.add(Term::Composite { ty, items }))
            }
            NodeKind::Zero if self.w.is_countable(ty) => Some(self.w.terms.value(ty, 0)),
            NodeKind::Cast(a) | NodeKind::Retype(a) if self.w.is_countable(self.ty(a)) => {
                let Some(v) = self.fold_late(a)? else {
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
                    match self.fold_late(a)? {
                        Some(v) if self.w.is_countable(self.ty(a)) => values.push(v),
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
                let Some(first) = self.fold_late(a)? else {
                    return Ok(None);
                };
                // The program does not look at the second one then, so it needs no value.
                match (self.w.terms.as_int(first), op) {
                    (Some(0), Calc::LogicAnd) | (Some(1), Calc::LogicOr) => return Ok(Some(first)),
                    (Some(_), _) => return self.fold_late(b),
                    _ => {}
                }
                let second = self.fold_late(b)?;
                second.map(|b| self.w.terms.calc(op, ty, &[first, b]))
            }
            NodeKind::Select { cond, yes, no } => {
                let Some(c) = self.fold_late(cond)? else {
                    return Ok(None);
                };
                match self.w.terms.as_int(c) {
                    Some(c) => return self.fold_late(if c != 0 { yes } else { no }),
                    None => match (self.fold_late(yes)?, self.fold_late(no)?) {
                        (Some(a), Some(b)) => Some(self.w.terms.calc(Calc::Select, ty, &[c, a, b])),
                        _ => None,
                    },
                }
            }
            _ => None,
        })
    }
}
