//! How often a `for` loop runs, where its header says so.
//!
//! A derivative that goes back through a loop keeps values for every repetition, so it needs a bound.
//! Only headers of the form `for (i = 0; i < 8; i += 2)` count, with constants in all three places.
//! Which loops need `[MaxIters]` depends on this form, so accepting more would let programs pass that fail elsewhere.

use crate::check::Fx;
use crate::tree::*;
use crate::world::*;
use slag_base::{Diag, List, Name, Span, text};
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
    ///
    /// Also warns about headers that cannot mean what they say.
    pub(crate) fn repetitions(
        &mut self,
        init: Option<StmtId>,
        cond: Option<ExprId>,
        step: Option<ExprId>,
        span: Span,
    ) -> Res<Option<(TermId, LocalId)>> {
        let (Some(init), Some(cond), Some(step)) = (init, cond, step) else {
            return Ok(None);
        };
        let quiet = core::mem::replace(&mut self.quiet, true);
        let mut found = List::new();
        let n = self.count(init, cond, step, span, &mut found);
        self.quiet = quiet;
        for d in found {
            self.report(d);
        }
        Ok(n?.map(|(n, var)| (self.w.terms.int(n), var)))
    }
    fn count(
        &mut self,
        init: StmtId,
        cond: ExprId,
        step: ExprId,
        span: Span,
        found: &mut List<Diag>,
    ) -> Res<Option<(i64, LocalId)>> {
        let Some((var, first)) = self.start_of(init) else {
            return Ok(None);
        };
        let Some((op, left, right)) = self.comparison(cond) else {
            return Ok(None);
        };
        // Which side is the variable that the condition looks at.
        let ast = self.ast.clone();
        let name = |e: ExprId| match ast.exprs[e] {
            Expr::Name(n) => Some(n),
            _ => None,
        };
        let (l, r) = (name(left), name(right));
        let is_left = if self.is_constant(right)? {
            true
        } else if self.is_constant(left)? {
            false
        } else {
            l == Some(var) || r != Some(var)
        };
        let ((own, checked), end) = if is_left {
            ((left, l), right)
        } else {
            ((right, r), left)
        };
        let op = match op {
            op if is_left => op,
            BinaryOp::Lt => BinaryOp::Gt,
            BinaryOp::Le => BinaryOp::Ge,
            BinaryOp::Gt => BinaryOp::Lt,
            _ => BinaryOp::Le,
        };
        let Some((changed, by, down)) = self.step_of(step) else {
            return Ok(None);
        };
        let Expr::Name(moved) = self.ast.exprs[changed] else {
            return Ok(None);
        };
        let (cond_at, step_at) = (self.ast.expr_tokens[cond], self.ast.expr_tokens[step]);
        let var_name = text!("{}", self.w.name(var));
        if moved != var {
            if checked == Some(var) {
                let moved = text!("{}", self.w.name(moved));
                found.push(
                    Diag::warning(
                        30507,
                        self.ast.expr_spans[changed],
                        text!("this loop starts and tests '{var_name}', but it changes '{moved}'"),
                    )
                    .help(text!("change '{var_name}' here")),
                );
            }
            return Ok(None);
        }
        let by = match by {
            Some(e) if self.is_constant(e)? => self.constant_number(e)?,
            Some(_) => return Ok(None),
            None => Some((Scalar::I32, 1)),
        };
        if checked != Some(var) {
            if let (Some(l), Some(_)) = (checked, name(own)) {
                if self.mentions(cond, var) {
                    return Ok(None);
                }
                let l = text!("{}", self.w.name(l));
                found.push(
                    Diag::warning(
                        30508,
                        cond_at,
                        text!("this loop starts and changes '{var_name}', but it tests '{l}'"),
                    )
                    .help(text!("test '{var_name}' here")),
                );
            }
            return Ok(None);
        }
        let own = self.value(own)?;
        let (Some(ty), Some((_, by))) = (self.ty(own).as_scalar(), by) else {
            return Ok(None);
        };
        let (first, end) = (self.constant_number(first)?, self.constant_number(end)?);
        let mut n = None;
        if let (Some((_, first)), Some((end_ty, end)), Some(_)) = (first, end, range(ty)) {
            let end_ty = common(ty, end_ty);
            if let Some(seen) = converted(end_ty, first)
                && seen != first
            {
                let t = self.show(TermId::scalar(end_ty));
                found.push(
                    Diag::warning(
                        30527,
                        cond_at,
                        text!("the comparison is made with the type '{t}', where the first value {first} becomes {seen}"),
                    )
                    .help("give both sides the same type"),
                );
            }
            if !holds(ty, end) {
                let t = self.show(TermId::scalar(ty));
                found.push(
                    Diag::warning(
                        30528,
                        cond_at,
                        text!("'{var_name}' has the type '{t}', which cannot hold {end}"),
                    )
                    .help("give the variable a larger type"),
                );
            }
            n = steps(ty, first, (end_ty, end), op, by, down);
        }
        if n == Some(0) {
            let at = self.w.sources.first_word(span);
            found.push(
                Diag::warning(30514, at, "this loop never runs, so it is removed")
                    .help("correct the first value or the condition"),
            );
            return Ok(match self.t.nodes[own].kind {
                NodeKind::Local(counter) => Some((0, counter)),
                _ => None,
            });
        }
        let falls = matches!(op, BinaryOp::Gt | BinaryOp::Ge);
        if by == 0 {
            found.push(
                Diag::warning(
                    30512,
                    step_at,
                    text!("this step leaves '{var_name}' as it is"),
                )
                .help("use another number than 0"),
            );
        } else if (by > 0) == (down != falls) {
            found.push(
                Diag::warning(
                    30511,
                    step_at,
                    text!("this step moves '{var_name}' away from the end of the loop"),
                )
                .help("turn the step or the condition round"),
            );
        }
        Ok(match (n, self.t.nodes[own].kind) {
            (Some(n), NodeKind::Local(counter)) => Some((n, counter)),
            _ => None,
        })
    }
    /// Whether an expression has a value that is known before the program runs, although it can depend on generic arguments.
    fn is_constant(&mut self, e: ExprId) -> Res<bool> {
        let n = self.value(e)?;
        let Some(s) = self.ty(n).as_scalar().filter(|s| s.is_int()) else {
            return Ok(false);
        };
        Ok(self.try_constant(e, TermId::scalar(s))?.is_some())
    }
    /// Whether a name stands somewhere in an expression.
    fn mentions(&self, e: ExprId, name: Name) -> bool {
        self.ast
            .parts_of(e)
            .any(|part| matches!(self.ast.exprs[part], Expr::Name(n) if n == name))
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
    /// What a step changes, how much it adds, where `None` means 1, and whether it takes that away instead.
    fn step_of(&self, step: ExprId) -> Option<(ExprId, Option<ExprId>, bool)> {
        Some(match self.ast.exprs[step] {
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
        })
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
