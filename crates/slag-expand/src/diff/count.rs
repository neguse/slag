//! How often a loop with `[ForceUnroll]` runs.
//!
//! The checker finds the bound of other loops from their headers.
//! But here the program promises that it can be known once the generic arguments are, so it is found from the values.

use slag_ir::*;
use slag_sema::World;

/// More rounds than anybody writes out.
const ROUNDS: i64 = 1 << 16;
/// More parts than the header of a loop has, and few enough for the stack.
const DEPTH: u32 = 32;

/// The number of repetitions of a loop that starts with a test, or `None` when it is not known.
///
/// This goes through the values of one variable, which starts with a known value and is changed only at the end of a round.
/// `test` is the place of the test in the first region of the loop.
pub(crate) fn count(
    w: &World,
    body: &Body<Generic>,
    id: InstId,
    test: Option<usize>,
) -> Option<i64> {
    let first = body.insts_of(body.insts[id].regions.at(0));
    let cond = body.args(first[test?])[0];
    let mut c = Count {
        w,
        body,
        defs: body.definitions(),
        var: None,
    };
    let var = c.variable(cond, DEPTH)?;
    let (start, step) = c.writes(var, id)?;
    let (_, mut now) = c.value(start, 0, DEPTH)?;
    c.var = Some(var);
    for n in 0..=ROUNDS {
        if c.value(cond, now, DEPTH)?.1 == 0 {
            return Some(n);
        }
        (_, now) = c.value(step, now, DEPTH)?;
    }
    None
}

struct Count<'a> {
    w: &'a World,
    body: &'a Body<Generic>,
    defs: slag_base::Table<ValueId, Option<InstId>>,
    /// The variable of the loop, once its first value is known.
    var: Option<ValueId>,
}

impl Count<'_> {
    fn def(&self, v: Val) -> Option<InstId> {
        self.defs[v.as_value()?]
    }
    /// What a value is while the variable of the loop holds the bits `now`.
    fn value(&self, v: Val, now: u64, depth: u32) -> Option<(Scalar, u64)> {
        let depth = depth.checked_sub(1)?;
        if let Some(t) = v.as_const::<TermId>() {
            return match self.w.terms.get(t) {
                Term::Value { ty, bits } => Some((ty.as_scalar()?, bits)),
                _ => None,
            };
        }
        let d = self.def(v)?;
        let ty = self.body.values[v.as_value()?].as_scalar()?;
        let args = self.body.args(d);
        let op = self.body.insts[d].op;
        if op == Op::Load {
            return (args[0].as_value() == self.var).then_some((ty, now));
        }
        let mut from = None;
        let mut bits = [0; 3];
        for (bits, &a) in bits.get_mut(..args.len())?.iter_mut().zip(args) {
            let (ty, n) = self.value(a, now, depth)?;
            // The second operand of a shift may have a type of its own.
            from = from.or(Some(ty));
            *bits = n;
        }
        Some((ty, fold::scalar(op, from?, ty, bits.get(..args.len())?)?))
    }
    /// The first variable that a value depends on.
    fn variable(&self, v: Val, depth: u32) -> Option<ValueId> {
        let depth = depth.checked_sub(1)?;
        let d = self.def(v)?;
        let args = self.body.args(d);
        if self.body.insts[d].op == Op::Load {
            let by = self.def(args[0])?;
            return (self.body.insts[by].op == Op::Var).then_some(args[0].as_value()?);
        }
        args.iter().find_map(|&a| self.variable(a, depth))
    }
    /// What a variable gets before the loop and at the end of each round, when nothing else writes to it.
    fn writes(&self, var: ValueId, id: InstId) -> Option<(Val, Val)> {
        let (mut start, mut step) = (None, None);
        let steps = self.body.insts_of(self.body.insts[id].regions.at(1));
        let mut is_before = true;
        for i in self.body.walk() {
            is_before &= i != id;
            let args = self.body.args(i);
            if !args.contains(&Val::value(var)) {
                continue;
            }
            match self.body.insts[i].op {
                Op::Load => {}
                Op::Store if args[0] == Val::value(var) && args[1] != Val::value(var) => {
                    let known = match steps.contains(&i) {
                        true => &mut step,
                        false if is_before => &mut start,
                        false => return None,
                    };
                    if known.replace(args[1]).is_some() {
                        return None;
                    }
                }
                _ => return None,
            }
        }
        Some((start?, step?))
    }
}
