//! How often a loop with `[ForceUnroll]` runs.
//!
//! The checker finds the bound of other loops from their headers.
//! But here the program promises that it can be known once the generic arguments are, so it is found from the values.

use slag_ir::*;
use slag_sema::World;

/// The number of repetitions of a loop that starts with a test, or `None` when it is not known.
///
/// This understands a variable that starts with a constant, moves by a constant and is compared with a constant.
/// `test` is the place of the test in the first region of the loop.
pub(crate) fn count(
    w: &World,
    body: &Body<Generic>,
    id: InstId,
    test: Option<usize>,
) -> Option<i64> {
    let c = Count {
        w,
        body,
        defs: body.definitions(),
    };
    let first = body.insts_of(body.insts[id].regions.at(0));
    let cond = body.args(first[test?])[0];
    let compare = c.def(cond)?;
    let op = body.insts[compare].op;
    let args = body.args(compare);
    // The variable may stand on either side.
    let (var, end, op) = match (c.variable(args[0]), c.variable(args[1])) {
        (Some(v), None) => (v, c.number(args[1])?, op),
        (None, Some(v)) => {
            let turned = match op {
                Op::Lt => Op::Gt,
                Op::Le => Op::Ge,
                Op::Gt => Op::Lt,
                Op::Ge => Op::Le,
                op => op,
            };
            (v, c.number(args[0])?, turned)
        }
        _ => return None,
    };
    let (start, step) = c.moves(var, id)?;
    let distance = i128::from(end) - i128::from(start);
    let step = i128::from(step);
    let n = match op {
        Op::Lt if step > 0 => up(distance, step),
        Op::Le if step > 0 => up(distance + 1, step),
        Op::Gt if step < 0 => up(-distance, -step),
        Op::Ge if step < 0 => up(-distance + 1, -step),
        Op::Ne if step != 0 && distance % step == 0 && distance / step >= 0 => distance / step,
        _ => return None,
    };
    i64::try_from(n).ok()
}
/// Division that rounds up, for a distance that may be negative.
fn up(distance: i128, step: i128) -> i128 {
    if distance <= 0 {
        0
    } else {
        (distance + step - 1) / step
    }
}

struct Count<'a> {
    w: &'a World,
    body: &'a Body<Generic>,
    defs: slag_base::Table<ValueId, Option<InstId>>,
}

impl Count<'_> {
    fn def(&self, v: Val) -> Option<InstId> {
        self.defs[v.as_value()?]
    }
    fn number(&self, v: Val) -> Option<i64> {
        if let Some(t) = v.as_const::<TermId>() {
            return self.w.terms.as_int(t);
        }
        // A constant of another integer type.
        let d = self.def(v)?;
        (self.body.insts[d].op == Op::Cast).then(|| self.number(self.body.args(d)[0]))?
    }
    /// The variable whose value this is.
    fn variable(&self, v: Val) -> Option<ValueId> {
        let mut d = self.def(v)?;
        if self.body.insts[d].op == Op::Cast {
            d = self.def(self.body.args(d)[0])?;
        }
        if self.body.insts[d].op != Op::Load {
            return None;
        }
        let a = self.body.args(d)[0];
        let by = self.def(a)?;
        (self.body.insts[by].op == Op::Var).then_some(a.as_value()?)
    }
    /// The first value of a variable and what each repetition adds, when nothing else writes to it.
    fn moves(&self, var: ValueId, id: InstId) -> Option<(i64, i64)> {
        let (mut start, mut step) = (None, None);
        let last = self.body.regions[self.body.insts[id].regions.at(1)].insts;
        for (at, &i) in self.body.order.iter() {
            let args = self.body.args(i);
            if !args.contains(&Val::value(var)) {
                continue;
            }
            match self.body.insts[i].op {
                Op::Load => {}
                Op::Store if args[0] == Val::value(var) && args[1] != Val::value(var) => {
                    let is_step = at.0 >= last.start && at.0 < last.end;
                    let known = if is_step { &mut step } else { &mut start };
                    if known.is_some() {
                        return None;
                    }
                    *known = Some(if is_step {
                        self.change(args[1], var)?
                    } else {
                        self.number(args[1])?
                    });
                }
                _ => return None,
            }
        }
        Some((start?, step?))
    }
    /// What an expression adds to a variable.
    fn change(&self, v: Val, var: ValueId) -> Option<i64> {
        let d = self.def(v)?;
        let args = self.body.args(d);
        match self.body.insts[d].op {
            Op::Add if self.variable(args[0]) == Some(var) => self.number(args[1]),
            Op::Add if self.variable(args[1]) == Some(var) => self.number(args[0]),
            Op::Sub if self.variable(args[0]) == Some(var) => self.number(args[1])?.checked_neg(),
            _ => None,
        }
    }
}
