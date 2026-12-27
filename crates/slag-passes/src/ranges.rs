//! Between which numbers the integers of a function lie.
//!
//! A calculation that wraps can give any number of its type.
//! That it does not wrap follows from what stands around it: the constants, and the conditions on the way there.
//! In a loop that runs while `i < n`, `i + 1` is never too large, whatever `n` is.

use crate::facts::Tables;
use slag_base::{Id, List, Map, Table};
use slag_ir::*;

/// How often a function is looked at before the numbers that its loops count with are taken for unknown.
const LOOKS: usize = 8;
/// How many parts of one condition are looked at.
const PARTS: u32 = 16;

/// The least and the greatest number that an integer can be. In a vector each component lies between them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Range {
    pub least: i128,
    pub most: i128,
}

impl Range {
    /// What stands for a value that nothing has given anything yet.
    const NOTHING: Range = Range {
        least: i128::MAX,
        most: i128::MIN,
    };

    pub const fn new(least: i128, most: i128) -> Range {
        Range { least, most }
    }
    /// All numbers of a type. Types without whole numbers have none.
    pub fn of(s: Scalar) -> Option<Range> {
        let bits = s.bits();
        match s {
            Scalar::Bool => Some(Range::new(0, 1)),
            _ if s.is_signed() => Some(Range::new(-1 << (bits - 1), (1 << (bits - 1)) - 1)),
            _ if s.is_unsigned() => Some(Range::new(0, (1 << bits) - 1)),
            _ => None,
        }
    }
    pub fn is_in(self, other: Range) -> bool {
        other.least <= self.least && self.most <= other.most
    }
    /// Whether some number is in both.
    pub fn meets(self, other: Range) -> bool {
        self.least <= other.most && other.least <= self.most
    }
    /// The smallest range with all numbers of both.
    fn and(self, other: Range) -> Range {
        Range::new(self.least.min(other.least), self.most.max(other.most))
    }
    /// What a calculation gives that is largest and smallest for the largest and smallest operands.
    fn corners(self, other: Range, f: impl Fn(i128, i128) -> Option<i128>) -> Option<Range> {
        let mut out = Range::NOTHING;
        for a in [self.least, self.most] {
            for b in [other.least, other.most] {
                let n = f(a, b)?;
                out = out.and(Range::new(n, n));
            }
        }
        Some(out)
    }
}

/// What an instruction would give if no number were too large for its type.
///
/// `None` means that nothing is known about it.
pub fn exact(op: Op, args: &[Range], bits: u32) -> Option<Range> {
    if args.iter().any(|r| r.least > r.most) {
        return None;
    }
    let a = *args.first()?;
    let b = args.get(1).copied().unwrap_or(a);
    let is_positive = |r: Range| r.least >= 0;
    // Whatever other bits there are, the highest one of the larger number is the highest one of the result.
    let below = |n: i128| (1 << (128 - n.leading_zeros())) - 1;
    Some(match op {
        Op::Add => a.corners(b, i128::checked_add)?,
        Op::Sub => a.corners(b, i128::checked_sub)?,
        Op::Mul => a.corners(b, i128::checked_mul)?,
        Op::Neg => Range::new(-a.most, -a.least),
        Op::Mad => exact(
            Op::Add,
            &[exact(Op::Mul, &[a, b], bits)?, *args.get(2)?],
            bits,
        )?,
        Op::Abs if is_positive(a) => a,
        Op::Abs => Range::new(0, a.most.max(-a.least)),
        Op::Min => Range::new(a.least.min(b.least), a.most.min(b.most)),
        Op::Max => Range::new(a.least.max(b.least), a.most.max(b.most)),
        Op::Clamp => {
            // When the limits are exchanged, it depends on the machine which of them counts.
            let high = *args.get(2)?;
            let one = exact(Op::Max, &[a, b], bits)?;
            let other = exact(Op::Min, &[a, high], bits)?;
            exact(Op::Min, &[one, high], bits)?.and(exact(Op::Max, &[other, b], bits)?)
        }
        Op::Div if b.least > 0 => a.corners(b, |x, y| Some(x / y))?,
        Op::Rem if b.least > 0 => {
            let most = b.most - 1;
            Range::new(a.least.clamp(-most, 0), a.most.clamp(0, most))
        }
        Op::BitAnd if is_positive(a) && is_positive(b) => Range::new(0, a.most.min(b.most)),
        Op::BitAnd if is_positive(b) => Range::new(0, b.most),
        Op::BitAnd if is_positive(a) => Range::new(0, a.most),
        Op::BitOr | Op::BitXor if is_positive(a) && is_positive(b) => {
            Range::new(0, below(a.most.max(b.most)))
        }
        Op::Shl | Op::Shr if b.least < 0 || b.most >= bits as i128 => return None,
        Op::Shl => a.corners(b, |x, n| x.checked_mul(1 << n))?,
        Op::Shr => a.corners(b, |x, n| Some(x >> n))?,
        Op::CountBits => Range::new(0, 64),
        _ => return None,
    })
}

/// What the integers of one function can be at the place that a walk through it has come to.
pub struct Ranges<'a, 't> {
    b: &'a Body<Mono>,
    t: &'a Tables<'t>,
    defs: Table<ValueId, Option<InstId>>,
    /// What each value can be. Those that are no integers have nothing.
    now: Table<ValueId, Option<Range>>,
    /// The values that conditions have narrowed, each with what it could be before.
    narrowed: List<(ValueId, Range)>,
    /// What the parameters of loops can be when a round starts, whichever round it is. This only grows.
    starts: Map<ValueId, Range>,
    /// What they can be when a round ends.
    ends: Map<ValueId, Range>,
    /// The constructs that something in them leaves, so that the program goes on behind them.
    left: Table<InstId, bool>,
    /// Whether something in `starts` has grown since the walk started.
    has_grown: bool,
    /// Whether nothing is asked any more about the parameters of loops.
    is_given_up: bool,
}

/// Goes through a function and shows each instruction, together with what its operands can be there.
pub fn walk(b: &Body<Mono>, t: &Tables, show: &mut dyn FnMut(&Ranges, InstId)) {
    let mut left = Table::new();
    left.resize(b.insts.len(), false);
    let mut now = Table::new();
    for (_, &ty) in b.values.iter() {
        now.push(all(t, ty));
    }
    let mut r = Ranges {
        b,
        t,
        defs: b.definitions(),
        now,
        narrowed: List::new(),
        starts: Map::new(),
        ends: Map::new(),
        left,
        has_grown: b.insts.iter().any(|(_, i)| i.op == Op::Loop),
        is_given_up: false,
    };
    for look in 0..=LOOKS {
        if !r.has_grown {
            break;
        }
        r.has_grown = false;
        // From then on the parameters can be anything, so nothing grows any more.
        r.is_given_up = look == LOOKS;
        r.region(b.root, &mut |_, _| {});
        r.undo(0);
    }
    r.region(b.root, show);
}

/// All numbers of a type that is an integer or a vector of integers.
fn all(t: &Tables, ty: TypeId) -> Option<Range> {
    match t.types.get(ty) {
        Type::Scalar(s) | Type::Vector(s, _) => Range::of(s),
        _ => None,
    }
}

type Show<'s> = &'s mut dyn FnMut(&Ranges, InstId);

impl Ranges<'_, '_> {
    pub fn tables(&self) -> &Tables<'_> {
        self.t
    }
    /// What a value can be here. Values that are no integers have nothing.
    pub fn of(&self, v: Val) -> Option<Range> {
        let c = match v.operand::<ConstId>() {
            Operand::Value(v) => return self.now[v],
            Operand::Const(c) => c,
        };
        if let Some(n) = fold::numbers(self.t, c) {
            Range::of(n.scalar)?;
            let each = n.bits().iter().map(|&x| match n.scalar.is_signed() {
                true => x as i64 as i128,
                false => x as i128,
            });
            return Some(each.fold(Range::NOTHING, |r, x| r.and(Range::new(x, x))));
        }
        match self.t.consts.get(c) {
            Const::Undef(ty) | Const::Calc { ty, .. } => all(self.t, *ty),
            _ => None,
        }
    }

    fn region(&mut self, r: RegionId, show: Show) {
        for &id in self.b.insts_of(r) {
            show(self, id);
            self.step(id, show);
        }
    }

    fn step(&mut self, id: InstId, show: Show) {
        let i = self.b.insts[id];
        let args = self.b.args(id);
        if i.op.has_regions() {
            self.forget(i.results);
            self.left[id] = false;
        }
        let mark = self.narrowed.len();
        match i.op {
            Op::Block => {
                self.region(i.regions.at(0), show);
                self.undo(mark);
            }
            Op::If => {
                let mut comes_back = [false; 2];
                for (side, r) in i.regions.iter().enumerate() {
                    self.left[id] = false;
                    self.given(args[0], side == 0);
                    self.region(r, show);
                    self.undo(mark);
                    comes_back[side] = self.left[id];
                }
                self.settle(i.results);
                // When only one side goes on, its condition still holds behind the choice.
                if comes_back[0] != comes_back[1] {
                    self.given(args[0], comes_back[0]);
                }
                return;
            }
            Op::Switch => {
                let mut falls = false;
                for (r, case) in i.regions.iter().zip(self.b.cases_of(id)) {
                    if !falls && !case.default {
                        let values = self.b.args.slice(case.values).iter();
                        let each = values.filter_map(|&v| self.of(v));
                        let of = each.fold(Range::NOTHING, Range::and);
                        self.narrow(args[0], of);
                    }
                    self.region(r, show);
                    self.undo(mark);
                    let last = self.b.terminator(r).map(|l| self.b.insts[l].op);
                    falls = last == Some(Op::Fallthrough);
                }
            }
            Op::Loop => self.rounds(id, show),
            Op::Break | Op::Continue | Op::Next => {
                self.jump(i.op, InstId::new(i.data as usize), args);
                return;
            }
            _ => {
                if let (1, Some(v)) = (i.results.len(), i.results.first())
                    && let Some(all) = all(self.t, self.b.values[v])
                {
                    let new = self.result(id).filter(|r| r.is_in(all));
                    self.now[v] = Some(new.unwrap_or(all));
                }
                return;
            }
        }
        self.settle(i.results);
    }

    /// Goes through a loop once, with what its parameters can be in any round as far as that is known.
    fn rounds(&mut self, id: InstId, show: Show) {
        let i = self.b.insts[id];
        let [round, step] = [0, 1].map(|k| i.regions.at(k));
        let params = self.b.regions[round].params;
        for (p, &a) in params.iter().zip(self.b.args(id)) {
            let Some(first) = self.of(a) else { continue };
            let known = match self.is_given_up {
                true => all(self.t, self.b.values[p]).unwrap_or(first),
                false => self.starts.get(&p).map_or(first, |s| s.and(first)),
            };
            self.starts.insert(p, known);
            self.now[p] = Some(known);
            self.ends.insert(p, Range::NOTHING);
        }
        let between = self.b.regions[step].params;
        self.forget(between);
        let mark = self.narrowed.len();
        self.region(round, show);
        self.undo(mark);
        self.settle(between);
        // What holds wherever a round ends holds between the rounds, too.
        for p in params.iter() {
            if let Some(&end) = self.ends.get(&p) {
                self.narrow(Val::value(p), end);
            }
        }
        self.region(step, show);
        self.undo(mark);
    }

    fn jump(&mut self, op: Op, to: InstId, args: &[Val]) {
        let target = self.b.insts[to];
        let params = |k| self.b.regions[target.regions.at(k)].params;
        let into = match op {
            Op::Break => {
                self.left[to] = true;
                target.results
            }
            Op::Continue => {
                for p in params(0).iter() {
                    if let (Some(now), Some(end)) = (self.now[p], self.ends.get_mut(&p)) {
                        *end = end.and(now);
                    }
                }
                params(1)
            }
            _ => {
                for (p, &a) in params(0).iter().zip(args) {
                    self.grow(p, a);
                }
                return;
            }
        };
        for (v, &a) in into.iter().zip(args) {
            if let (Some(old), Some(new)) = (self.now[v], self.of(a)) {
                self.now[v] = Some(old.and(new));
            }
        }
    }
    /// Notes with what a further round of a loop starts.
    ///
    /// A number that has got larger once will do so again, so it counts as any larger number at once.
    fn grow(&mut self, p: ValueId, a: Val) {
        let all = all(self.t, self.b.values[p]);
        let (Some(new), Some(all), Some(old)) = (self.of(a), all, self.starts.get_mut(&p)) else {
            return;
        };
        if new.is_in(*old) {
            return;
        }
        self.has_grown = true;
        if new.least < old.least {
            old.least = all.least;
        }
        if new.most > old.most {
            old.most = all.most;
        }
    }

    /// Lets values start without any number, before the places are looked at that give them some.
    fn forget(&mut self, values: slag_base::Range<ValueId>) {
        for v in values.iter() {
            self.now[v] = self.now[v].map(|_| Range::NOTHING);
        }
    }
    /// Values that no place has given anything are never there. Nobody has to know that.
    fn settle(&mut self, values: slag_base::Range<ValueId>) {
        for v in values.iter() {
            if self.now[v] == Some(Range::NOTHING) {
                self.now[v] = all(self.t, self.b.values[v]);
            }
        }
    }

    /// Narrows what a value can be until [`Ranges::undo`].
    fn narrow(&mut self, v: Val, to: Range) {
        let Some(mut v) = v.as_value() else { return };
        // The number is the same before a conversion that can hold it.
        while let Some(old) = self.now[v] {
            let new = Range::new(old.least.max(to.least), old.most.min(to.most));
            // Where the condition can never hold, nothing runs, and nothing has to be known.
            if new == old || new.least > new.most {
                return;
            }
            self.narrowed.push((v, old));
            self.now[v] = Some(new);
            let from = self.defs[v].filter(|&d| self.b.insts[d].op == Op::Cast);
            let from = from.and_then(|d| self.b.args(d)[0].as_value());
            match from.filter(|&f| self.now[f].is_some_and(|r| self.keeps(r, v))) {
                Some(f) => v = f,
                None => return,
            }
        }
    }
    /// Whether the type of `v` has all these numbers.
    fn keeps(&self, r: Range, v: ValueId) -> bool {
        all(self.t, self.b.values[v]).is_some_and(|all| r.is_in(all))
    }
    fn undo(&mut self, mark: usize) {
        while self.narrowed.len() > mark {
            if let Some((v, old)) = self.narrowed.pop() {
                self.now[v] = Some(old);
            }
        }
    }

    /// Narrows what a condition speaks of, because it holds or does not hold here.
    fn given(&mut self, cond: Val, holds: bool) {
        let mut parts = PARTS;
        self.assume(cond, holds, &mut parts);
    }
    fn assume(&mut self, cond: Val, holds: bool, parts: &mut u32) {
        let Some(rest) = parts.checked_sub(1) else {
            return;
        };
        *parts = rest;
        let Some(id) = cond.as_value().and_then(|v| self.defs[v]) else {
            return;
        };
        let (i, args) = (self.b.insts[id], self.b.args(id));
        match (i.op, holds) {
            (Op::Not, _) => self.assume(args[0], !holds, parts),
            (Op::And, true) | (Op::Or, false) => {
                self.assume(args[0], holds, parts);
                self.assume(args[1], holds, parts);
            }
            (Op::If, _) => self.assume_side(id, cond, holds, parts),
            (Op::Lt, true) | (Op::Ge, false) => self.order(args[0], args[1], 1),
            (Op::Le, true) | (Op::Gt, false) => self.order(args[0], args[1], 0),
            (Op::Gt, true) | (Op::Le, false) => self.order(args[1], args[0], 1),
            (Op::Ge, true) | (Op::Lt, false) => self.order(args[1], args[0], 0),
            (Op::Eq, true) | (Op::Ne, false) => {
                if let (Some(a), Some(b)) = (self.of(args[0]), self.of(args[1])) {
                    self.narrow(args[0], b);
                    self.narrow(args[1], a);
                }
            }
            (Op::Ne, true) | (Op::Eq, false) => {
                self.differ(args[0], args[1]);
                self.differ(args[1], args[0]);
            }
            _ => {}
        }
    }
    /// Narrows two numbers of which the first is smaller than the second by at least `by`.
    fn order(&mut self, small: Val, large: Val, by: i128) {
        if let (Some(a), Some(b)) = (self.of(small), self.of(large)) {
            self.narrow(small, Range::new(i128::MIN, b.most - by));
            self.narrow(large, Range::new(a.least + by, i128::MAX));
        }
    }
    /// Narrows a number that is not the other one, which tells something only about the first and the last number of a range.
    fn differ(&mut self, a: Val, b: Val) {
        let (Some(x), Some(y)) = (self.of(a), self.of(b)) else {
            return;
        };
        if y.least == y.most {
            let least = x.least + (x.least == y.least) as i128;
            let most = x.most - (x.most == y.most) as i128;
            self.narrow(a, Range::new(least, most));
        }
    }
    /// Narrows what `a && b` or `a || b` speaks of, which are choices whose other side gives a constant.
    fn assume_side(&mut self, id: InstId, cond: Val, holds: bool, parts: &mut u32) {
        let i = self.b.insts[id];
        let k = i.results.iter().position(|v| cond == Val::value(v));
        let Some(k) = k else { return };
        // What a side gives when it runs straight to its end.
        let given = |r: RegionId| {
            let is_straight = |&&x: &&InstId| self.b.insts[x].regions.is_empty();
            let all = self.b.insts_of(r);
            let last = *all.last().filter(|_| all.iter().all(|x| is_straight(&x)))?;
            let l = self.b.insts[last];
            let comes = l.op == Op::Break && l.data as usize == id.index();
            comes.then(|| self.b.args(last)[k])
        };
        let [Some(yes), Some(no)] = [0, 1].map(|s| given(i.regions.at(s))) else {
            return;
        };
        let is_other = |v: Val| self.of(v) == Some(Range::new(!holds as i128, !holds as i128));
        let (side, value) = match (is_other(yes), is_other(no)) {
            (false, true) => (true, yes),
            (true, false) => (false, no),
            _ => return,
        };
        self.assume(self.b.args(id)[0], side, parts);
        self.assume(value, holds, parts);
    }

    /// What an instruction gives, as far as its operands tell.
    fn result(&self, id: InstId) -> Option<Range> {
        let (i, args) = (self.b.insts[id], self.b.args(id));
        let hull = |of: &[Val]| {
            let mut out = Range::NOTHING;
            for &v in of {
                out = out.and(self.of(v)?);
            }
            Some(out)
        };
        match i.op {
            Op::Cast | Op::Swizzle | Op::Splat | Op::NonUniform => self.of(args[0]),
            Op::Elem if args.len() == 2 => self.of(args[0]),
            Op::Make if !args.is_empty() => hull(args),
            Op::Select => hull(&args[1..]),
            Op::WithSwizzle => hull(args),
            Op::WithElem => hull(&[args[0], args[2]]),
            _ => {
                let mut of = [Range::NOTHING; 3];
                for (o, &v) in of.iter_mut().zip(args) {
                    *o = self.of(v)?;
                }
                let ty = self.b.values[i.results.first()?];
                let bits = self.t.types.get(ty).scalar()?.bits();
                exact(i.op, of.get(..args.len())?, bits)
            }
        }
    }
}
