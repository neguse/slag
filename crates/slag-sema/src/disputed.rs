//! Shifts and divisions whose numbers have no result that all targets agree on.
//!
//! An operator between numbers that are written down is judged here, wherever the program needs a constant.
//! What only turns out along the ways through a function is found later, and has the same messages.

use crate::check::Fx;
use crate::tree::*;
use crate::world::*;
use slag_base::{Diag, List, Loc, Set, Sources, text};
use slag_ir::{Calc, Lang, ListId, Op, Scalar, Sym, Term, TermId, fold};

/// A shift or a division that is wrong for the numbers that it gets.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Disputed {
    pub op: Op,
    /// The type of the result, or of its parts.
    pub kind: Scalar,
    /// Whether the result is only one number.
    pub is_single: bool,
    /// The first operand, if it is known.
    pub left: Option<u64>,
    pub right: (Scalar, u64),
    /// The place of the operator.
    pub at: Loc,
}

/// Whether some number on the left makes a shift or division by `right` wrong.
pub fn can_be_wrong(op: Op, kind: Scalar, right: u64) -> bool {
    let smallest = kind.wrap(1 << (kind.bits() - 1));
    let divides = matches!(op, Op::Div | Op::Rem);
    divides && right == 0 || fold::depends_on_target(op, kind, Some(smallest), right)
}

impl Disputed {
    /// Whether it is the same calculation, at whatever place.
    pub fn repeats(&self, other: &Disputed) -> bool {
        Disputed {
            at: other.at,
            ..*self
        } == *other
    }
    pub(crate) fn divides_by_zero(&self) -> bool {
        matches!(self.op, Op::Div | Op::Rem) && self.right.1 == 0
    }
    /// The message for a calculation whose result has to be a constant.
    pub fn needed(&self, sources: &Sources) -> Diag {
        if self.divides_by_zero() {
            return self.message(sources);
        }
        let what =
            "targets disagree about a number that has to be known when the program is compiled";
        self.refused(sources, 40012, what)
    }
    /// The message for a target whose language does not allow the calculation between constants.
    pub fn refused_by(&self, sources: &Sources, lang: Lang) -> Option<Diag> {
        let is_shift = matches!(self.op, Op::Shl | Op::Shr);
        let refuses = match lang {
            Lang::Wgsl => true,
            // A shift takes the count modulo the width there.
            Lang::Hlsl | Lang::Dxil => !is_shift,
            _ => false,
        };
        if !refuses || self.left.is_none() || self.divides_by_zero() {
            return None;
        }
        let what = text!("{} has no value for this", lang.title());
        Some(self.refused(sources, 56116, &what))
    }
    fn refused(&self, sources: &Sources, code: u32, what: &str) -> Diag {
        let d = self.message(sources);
        let help = match self.op {
            Op::Shl | Op::Shr => text!("shift by 0 to {} bits", self.kind.bits() - 1),
            _ => text!("divide by another number, or use a type with more bits"),
        };
        Diag::error(code, d.span(), text!("{what}: {}", d.message)).help(help)
    }
    pub fn message(&self, sources: &Sources) -> Diag {
        let at = sources.token(self.at);
        let write = |kind: Scalar, n: u64| match kind.is_signed() {
            true => text!("{}", n as i64),
            false => text!("{n}"),
        };
        let (ty, bits) = (self.kind.name(), self.kind.bits());
        let right = write(self.right.0, self.right.1);
        let sign = match self.op {
            Op::Shl => "<<",
            Op::Shr => ">>",
            Op::Div => "/",
            _ => "%",
        };
        if self.divides_by_zero() {
            let what = "divide by zero";
            return match self.is_single {
                true => Diag::error(30002, at, what).here("the number behind this is always 0"),
                // Upstream takes this without a word.
                false => Diag::warning(30002, at, what).here(
                    "the number behind this is always 0, so no part of the result has a value",
                ),
            };
        }
        let whole = |left: u64| text!("'{} {sign} {right}'", write(self.kind, left));
        let same = "targets give different results for this";
        let Some(left) = self.left else {
            let code = if self.op == Op::Shl { 41030 } else { 41045 };
            let what =
                text!("a value of type '{ty}' has {bits} bits, and this shifts it by {right}");
            let help = text!("shift by 0 to {} bits", bits - 1);
            return Diag::warning(code, at, what).here(same).help(help);
        };
        let whole = whole(left);
        match self.op {
            Op::Shl | Op::Shr => {
                let what = text!("{whole} shifts by {right}, but '{ty}' has {bits} bits");
                let help = text!("shift by 0 to {} bits", bits - 1);
                Diag::warning(30005, at, what).here(same).help(help)
            }
            _ => {
                let what = text!("the quotient of {whole} does not fit into '{ty}'");
                Diag::warning(30005, at, what).here(same)
            }
        }
    }
}

/// Where a constant gets a part that has no value.
enum Found {
    Here(Disputed),
    /// In the value of another constant, for these generic arguments.
    In(Sym, ListId),
}

fn operator(op: Calc) -> Option<Op> {
    Some(match op {
        Calc::Shl => Op::Shl,
        Calc::Shr => Op::Shr,
        Calc::Div => Op::Div,
        Calc::Rem => Op::Rem,
        _ => return None,
    })
}

impl World {
    /// How many of them have been reported. Nothing says the same about them in other words later.
    pub fn told_disputed(&self) -> usize {
        self.disputed.len()
    }
    /// Whether nothing that is still to come can give a term the value that it lacks.
    pub fn has_no_value(&self, t: TermId) -> bool {
        self.disputed_in(t, Loc::NONE).is_some()
    }
    /// The first calculation in a term that has no value, for a place that only has the term.
    ///
    /// Before everything else in the term is known, nobody can say whether that matters.
    pub fn disputed_in(&self, t: TermId, at: Loc) -> Option<Disputed> {
        let is_known = |t| !self.terms.is_open(t) && !self.terms.is_specialized(t);
        let mut found = None;
        let mut open = List::from([t]);
        while let Some(t) = open.pop() {
            let Term::Calc { op, ty, args } = self.terms.get(t) else {
                continue;
            };
            if !is_known(t) || self.terms.has_error(t) {
                return None;
            }
            let args = self.terms.list(args);
            match operator(op).and_then(|op| self.disputed_between(op, ty, args, at)) {
                Some(u) => found = found.or(Some(u)),
                // The size of a type and the like are numbers that only the finished program has.
                None if !args.iter().any(|&a| self.lacks_value(a)) => return None,
                None => open.extend(args.iter().rev().copied()),
            }
        }
        found
    }
    fn lacks_value(&self, t: TermId) -> bool {
        matches!(self.terms.get(t), Term::Calc { .. })
    }
    fn disputed_between(&self, op: Op, ty: TermId, args: &[TermId], at: Loc) -> Option<Disputed> {
        let &[left, right] = args else { return None };
        let kind = ty.as_scalar()?;
        let of = self
            .terms
            .type_of_value(right)
            .and_then(TermId::as_scalar)?;
        let (left, right) = (self.terms.as_int(left)?, self.terms.as_int(right)?);
        let (left, right) = (left as u64, right as u64);
        let is_zero = matches!(op, Op::Div | Op::Rem) && right == 0;
        (is_zero || fold::depends_on_target(op, kind, Some(left), right)).then_some(Disputed {
            op,
            kind,
            is_single: true,
            left: Some(left),
            right: (of, right),
            at,
        })
    }
    /// The number that a running program gets from such a calculation, whose operands are known.
    ///
    /// The IR says what it is: a shift uses the count modulo the width, and a quotient that does not fit wraps around.
    pub fn computed(&mut self, t: TermId) -> Option<TermId> {
        let Term::Calc { op, ty, args } = self.terms.get(t) else {
            return None;
        };
        let u = self.disputed_between(operator(op)?, ty, self.terms.list(args), Loc::NONE)?;
        let left = u.left?;
        let bits = match u.op {
            Op::Shl | Op::Shr => fold::scalar(u.op, u.kind, u.kind, &[left, u.right.1])?,
            Op::Div => left,
            _ => 0,
        };
        Some(self.terms.value(ty, bits))
    }
    /// The place where the same calculation has been reported, for a caller that only knows the numbers.
    pub fn place_of_disputed(&self, u: &Disputed) -> Option<Loc> {
        let same = self.disputed.iter().filter(|k| k.repeats(u));
        same.map(|k| k.at).min()
    }
    /// Reports it, unless the same has been said about this place before.
    pub fn report_disputed(&mut self, u: Disputed) {
        if self.disputed.insert(u) {
            let d = u.message(&self.sources);
            self.report_once(d);
        }
    }
    /// Whether the message for one copy of a generic function would repeat what was said about the function itself.
    pub fn is_disputed_for_all(&self, u: &Disputed) -> bool {
        self.disputed.contains(u) || self.disputed.contains(&Disputed { left: None, ..*u })
    }
    /// Reports what is wrong in the value of a constant for these generic arguments, at the place where the value is written.
    pub fn check_value_of(&mut self, s: Sym, args: ListId) -> Res<()> {
        let (mut s, mut args) = (s, args);
        let mut seen = Set::new();
        while self.is_constant(s) && seen.insert((s, args)) {
            let Some(value) = self.late_value(s)? else {
                return Ok(());
            };
            let value = self.fill(value, args)?;
            if !self.has_no_value(value) {
                return Ok(());
            }
            let Some(e) = self.decl(s).init else {
                return Ok(());
            };
            let mut fx = Fx::for_decl(self, s)?;
            let n = fx.aside(|fx| fx.value(e))?;
            match fx.find_disputed(n, args)? {
                Some(Found::Here(u)) => {
                    self.report_disputed(u);
                    return Ok(());
                }
                Some(Found::In(other, with)) => (s, args) = (other, with),
                None => return Ok(()),
            }
        }
        Ok(())
    }
}

impl Fx<'_> {
    /// Reports the shift or the division because of which a constant has no value.
    pub(crate) fn report_disputed(&mut self, n: NodeId) -> Res<()> {
        if self.quiet {
            return Ok(());
        }
        match self.find_disputed(n, ListId::EMPTY)? {
            Some(Found::Here(u)) => self.w.report_disputed(u),
            Some(Found::In(s, args)) => self.w.check_value_of(s, args)?,
            None => {}
        }
        Ok(())
    }
    /// Looks for the innermost calculation without a value. What is not needed for the result does not count.
    fn find_disputed(&mut self, n: NodeId, args: ListId) -> Res<Option<Found>> {
        let mut open = List::from([n]);
        while let Some(n) = open.pop() {
            self.w.meter.work(1);
            let value = match self.fold_late(n)? {
                Some(v) => Some(self.w.fill(v, args)?),
                None => None,
            };
            if value.is_some_and(|v| !self.w.has_no_value(v)) {
                continue;
            }
            let node = self.t.nodes[n];
            match node.kind {
                NodeKind::Global(t) => {
                    if let Term::Ref { sym, args: own } = self.w.terms.get(t) {
                        let own = self.w.fill_list(own, args)?;
                        return Ok(Some(Found::In(sym, own)));
                    }
                }
                NodeKind::Select { cond, yes, no } => {
                    let c = match self.fold_late(cond)? {
                        Some(c) => Some(self.w.fill(c, args)?),
                        None => None,
                    };
                    match c.and_then(|c| self.w.terms.as_int(c)) {
                        Some(c) => open.push(if c != 0 { yes } else { no }),
                        None => open.extend([no, yes, cond]),
                    }
                }
                _ => {
                    let term = value.map(|v| self.w.terms.get(v));
                    if let Some(Term::Calc { op, ty, args }) = term
                        && matches!(node.kind, NodeKind::Op { .. } | NodeKind::Call { .. })
                        && let Some(op) = operator(op)
                    {
                        let parts = self.w.terms.list(args);
                        if let Some(u) = self.w.disputed_between(op, ty, parts, node.at) {
                            return Ok(Some(Found::Here(u)));
                        }
                    }
                    open.extend(self.t.operands(n).rev());
                }
            }
        }
        Ok(None)
    }
}
