//! How often a `for` loop runs, where its header says so.
//!
//! A derivative that goes back through a loop keeps values for every repetition, so it needs a bound.
//! Only headers of the form `for (i = 0; i < 8; i += 2)` count, with constants in all three places.
//! Which loops need `[MaxIters]` depends on this form, so accepting more would let programs pass that fail elsewhere.

use crate::check::Fx;
use crate::tree::*;
use crate::world::*;
use slag_base::Name;
use slag_ir::{Scalar, TermId};
use slag_syntax::{BinaryOp, Expr, ExprId, Stmt, StmtId, UnaryOp};

/// A constant and its type.
type Constant = (Scalar, i128);

fn range(s: Scalar) -> Option<(i128, i128)> {
    Some(match s {
        Scalar::I8 => (i8::MIN.into(), i8::MAX.into()),
        Scalar::I16 => (i16::MIN.into(), i16::MAX.into()),
        Scalar::I32 => (i32::MIN.into(), i32::MAX.into()),
        Scalar::I64 => (i64::MIN.into(), i64::MAX.into()),
        Scalar::U8 => (0, u8::MAX.into()),
        Scalar::U16 => (0, u16::MAX.into()),
        Scalar::U32 => (0, u32::MAX.into()),
        Scalar::U64 => (0, u64::MAX.into()),
        _ => return None,
    })
}
fn holds(s: Scalar, x: i128) -> bool {
    range(s).is_some_and(|(low, high)| low <= x && x <= high)
}
/// The value that a number has after a conversion.
fn converted(s: Scalar, x: i128) -> Option<i128> {
    let (low, high) = range(s)?;
    Some((x - low).rem_euclid(high - low + 1) + low)
}
/// The type in which two integers are compared.
fn common(a: Scalar, b: Scalar) -> Scalar {
    let widened = |s| match s {
        Scalar::I8 | Scalar::I16 | Scalar::U8 | Scalar::U16 => Scalar::I32,
        s => s,
    };
    let (a, b) = (widened(a), widened(b));
    [Scalar::U64, Scalar::I64, Scalar::U32]
        .into_iter()
        .find(|&s| s == a || s == b)
        .unwrap_or(Scalar::I32)
}

impl Fx<'_> {
    /// The number of repetitions that the header of a `for` loop promises, and the variable that it counts with.
    pub(crate) fn repetitions(
        &mut self,
        init: Option<StmtId>,
        cond: Option<ExprId>,
        step: Option<ExprId>,
    ) -> Res<Option<(TermId, LocalId)>> {
        let (Some(init), Some(cond), Some(step)) = (init, cond, step) else {
            return Ok(None);
        };
        let quiet = core::mem::replace(&mut self.quiet, true);
        let n = self.count(init, cond, step);
        self.quiet = quiet;
        Ok(n?.map(|(n, var)| (self.w.terms.int(n), var)))
    }
    fn count(&mut self, init: StmtId, cond: ExprId, step: ExprId) -> Res<Option<(i64, LocalId)>> {
        let Some((var, first)) = self.start_of(init) else {
            return Ok(None);
        };
        let Some((mut op, left, right)) = self.comparison(cond) else {
            return Ok(None);
        };
        let Some((by, down)) = self.step_of(step, var) else {
            return Ok(None);
        };
        let end = if self.ast.exprs[left] == Expr::Name(var) {
            right
        } else if self.ast.exprs[right] == Expr::Name(var) {
            op = match op {
                BinaryOp::Lt => BinaryOp::Gt,
                BinaryOp::Le => BinaryOp::Ge,
                BinaryOp::Gt => BinaryOp::Lt,
                _ => BinaryOp::Le,
            };
            left
        } else {
            return Ok(None);
        };
        let own = if self.ast.exprs[left] == Expr::Name(var) {
            left
        } else {
            right
        };
        let own = self.value(own)?;
        let NodeKind::Local(counter) = self.t.nodes[own].kind else {
            return Ok(None);
        };
        let Some(own) = self.ty(own).as_scalar() else {
            return Ok(None);
        };
        let by = match by {
            Some(e) => self.constant_number(e)?,
            None => Some((Scalar::I32, 1)),
        };
        let (Some((_, first)), Some((ty, end)), Some((_, by))) =
            (self.constant_number(first)?, self.constant_number(end)?, by)
        else {
            return Ok(None);
        };
        Ok(steps(own, first, (ty, end), op, by, down).map(|n| (n, counter)))
    }
    /// The variable of `int i = 0` or `i = 0` and its first value.
    fn start_of(&self, init: StmtId) -> Option<(Name, ExprId)> {
        match self.ast.stmts[init] {
            Stmt::Decl(decls) => {
                let &[d] = self.ast.members(decls) else {
                    return None;
                };
                let d = &self.ast.decls[d];
                Some((d.name, d.init?))
            }
            Stmt::Expr(e) => match self.ast.exprs[e] {
                Expr::Assign {
                    op: None,
                    left,
                    right,
                } => match self.ast.exprs[left] {
                    Expr::Name(n) => Some((n, right)),
                    _ => None,
                },
                _ => None,
            },
            _ => None,
        }
    }
    fn comparison(&self, cond: ExprId) -> Option<(BinaryOp, ExprId, ExprId)> {
        match self.ast.exprs[cond] {
            Expr::Binary { op, left, right }
                if matches!(
                    op,
                    BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge
                ) =>
            {
                Some((op, left, right))
            }
            _ => None,
        }
    }
    /// How much a step adds to the variable, where `None` means 1, and whether it takes it away instead.
    fn step_of(&self, step: ExprId, var: Name) -> Option<(Option<ExprId>, bool)> {
        let (changed, by, down) = match self.ast.exprs[step] {
            Expr::Unary { op, arg } => match op {
                UnaryOp::PreInc | UnaryOp::PostInc => (arg, None, false),
                UnaryOp::PreDec | UnaryOp::PostDec => (arg, None, true),
                _ => return None,
            },
            Expr::Assign {
                op: Some(op),
                left,
                right,
            } => match op {
                BinaryOp::Add => (left, Some(right), false),
                BinaryOp::Sub => (left, Some(right), true),
                _ => return None,
            },
            _ => return None,
        };
        (self.ast.exprs[changed] == Expr::Name(var)).then_some((by, down))
    }
    fn constant_number(&mut self, e: ExprId) -> Res<Option<Constant>> {
        let n = self.value(e)?;
        let Some(s) = self.ty(n).as_scalar().filter(|s| s.is_int()) else {
            return Ok(None);
        };
        let Some(t) = self.try_constant(e, TermId::scalar(s))? else {
            return Ok(None);
        };
        Ok(self.w.terms.as_int(t).map(|x| match s {
            Scalar::U64 => (s, i128::from(x as u64)),
            _ => (s, i128::from(x)),
        }))
    }
}

/// How often a variable of the type `own` moves before the comparison fails. `None` when it may never fail.
fn steps(
    own: Scalar,
    first: i128,
    (ty, end): Constant,
    op: BinaryOp,
    by: i128,
    down: bool,
) -> Option<i64> {
    let ty = common(own, ty);
    let start = converted(ty, first)?;
    let end = converted(ty, end)?;
    let goes_on = match op {
        BinaryOp::Lt => start < end,
        BinaryOp::Le => start <= end,
        BinaryOp::Gt => start > end,
        _ => start >= end,
    };
    if !goes_on {
        return Some(0);
    }
    // The loop compares other values than it steps through.
    if start != first {
        return None;
    }
    let falls = matches!(op, BinaryOp::Gt | BinaryOp::Ge);
    let by = if down == falls { by } else { -by };
    if by <= 0 {
        return None;
    }
    let distance = if falls { start - end } else { end - start };
    let n = match op {
        BinaryOp::Lt | BinaryOp::Gt => (distance + by - 1) / by,
        _ => distance / by + 1,
    };
    // A variable that cannot hold the value after the last repetition starts again from the other side.
    let last = if falls {
        first - n * by
    } else {
        first + n * by
    };
    if !holds(own, last) || !holds(ty, last) {
        return None;
    }
    i32::try_from(n).ok().map(i64::from)
}
