//! Brings a body into a form that can be read backwards.
//!
//! In this form a region is only left at its end:
//! - `return` stands once, at the end of the outermost region.
//! - `if` is the only branch, and both of its regions end with a `break` to it.
//! - Region 0 of a loop computes a condition, leaves the loop with an `if` when it is false, goes on with the body and ends with `continue`.
//!   Region 1 is empty.
//!
//! What follows an `if` that something leaves early moves into the side that goes on.
//! Where both sides go on, or in a loop, a variable holds the number of the jump that is under way, and what is skipped tests it.

use super::make::Make;
use super::walk::Old;
use super::{Env, WRITTEN_OUT};
use slag_base::{List, Map, Range, Set, Table};
use slag_ir::*;
use slag_lower::GenericFunc;
use slag_sema::Res;

/// How many branches may contain each other. Each takes room on the stack of the compiler.
const DEEPEST: usize = 128;

/// How many instructions are looked at to find out that a value is the same in all rounds of a loop.
const PARTS: u32 = 32;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Jump {
    Break(InstId),
    Continue(InstId),
    Next(InstId),
    Return,
}

/// The instructions that are left of a region.
type Run = Range<OrderId>;

struct Straight<'a, 'b> {
    m: Make<'a>,
    old: Old<'b>,
    /// The number of the jump that is under way, or 0.
    exit: Option<Val>,
    /// Where the result waits for the end of the function.
    result: Option<Val>,
    codes: List<Jump>,
    /// What to do at a `break`, where it is known.
    follow: Map<InstId, Run>,
    /// The jumps whose numbers have been stored and not been looked at.
    pending: List<Jump>,
    /// Set when `exit` or `result` turns out to be needed.
    wants: (bool, bool),
    /// What cannot be written, once that has been found.
    refused: Option<&'static str>,
}

/// What the instructions of a region say about how it is left.
struct Exits {
    /// How many jumps go to the end of the instruction.
    falls: usize,
    /// All of these are at the ends of its own regions.
    is_plain: bool,
    /// Some jump goes further out.
    escapes: bool,
}

/// The body in the form that is described above.
pub(crate) fn straighten(env: &mut Env<'_>, f: &GenericFunc) -> Res<Option<GenericFunc>> {
    let mut wants = (false, false);
    loop {
        let mut s = Straight {
            m: Make::new(env.again(), &types_of(&f.body)),
            old: Old::new(&f.body),
            exit: None,
            result: None,
            codes: List::new(),
            follow: Map::new(),
            pending: List::new(),
            wants: (false, false),
            refused: None,
        };
        s.m.b.loc = f.span.start;
        for (i, v) in f.body.params().iter().enumerate() {
            let new = s.m.b.param(i);
            s.old.map(&mut s.m, v, new);
        }
        if wants.0 {
            let a = s.m.var(TermId::scalar(Scalar::I32));
            let zero = s.m.int(0);
            s.m.store(a, zero);
            s.exit = Some(a);
        }
        if wants.1 {
            s.result = Some(s.m.var(f.result));
        }
        let all = f.body.regions[f.body.root].insts;
        let end = s.run(all, &List::from([Jump::Return]), true)?;
        let args = match (end, s.result) {
            (Some(args), _) => args,
            (None, Some(a)) => List::from([s.m.load(a)?]),
            // The function ends without the value that it promises, so any value will do.
            (None, None) if f.result != TermId::VOID => List::from([s.m.zero(f.result)]),
            (None, None) => List::new(),
        };
        s.m.b.emit(Op::Return, 0, &args, &[]);
        if let Some(what) = s.refused {
            s.m.env().unsupported(
                what,
                "give the function a derivative of its own with '[BackwardDerivative(...)]'",
            );
            return Ok(None);
        }
        // The variables are only made when something needs them, which is known at the end.
        let found = (wants.0 || s.wants.0, wants.1 || s.wants.1);
        if found == wants {
            let body = s.m.b.finish();
            return Ok(Some(GenericFunc {
                body,
                params: f.params.clone(),
                ..*f
            }));
        }
        wants = found;
    }
}
fn types_of(b: &Body<Generic>) -> List<TermId> {
    b.params().iter().map(|v| b.values[v]).collect()
}

impl Straight<'_, '_> {
    /// Gives up. The first reason counts.
    fn refuse(&mut self, what: &'static str) {
        self.refused.get_or_insert(what);
    }
    fn insts(&self, run: Run) -> &[InstId] {
        self.old.body.order.slice(run)
    }
    fn region(&self, id: InstId, index: usize) -> Run {
        let r = self.old.body.insts[id].regions.at(index);
        self.old.body.regions[r].insts
    }
    fn exits(&self, id: InstId) -> Exits {
        let body = self.old.body;
        let mut inside: Set<InstId> = Set::from_iter([id]);
        let mut open: List<(RegionId, bool)> = List::new();
        open.extend(body.insts[id].regions.iter().map(|r| (r, true)));
        let mut out = Exits {
            falls: 0,
            is_plain: true,
            escapes: false,
        };
        while let Some((r, own)) = open.pop() {
            for &i in body.insts_of(r) {
                let inst = &body.insts[i];
                let to = InstId(inst.data);
                match inst.op {
                    Op::Break if to == id => {
                        out.falls += 1;
                        out.is_plain &= own;
                    }
                    Op::Break | Op::Continue | Op::Next => out.escapes |= !inside.contains(&to),
                    Op::Return => out.escapes = true,
                    // The cases that follow are written again for each case that goes on with them.
                    Op::Fallthrough => out.falls += 2,
                    op if op.has_regions() => {
                        inside.insert(i);
                        open.extend(inst.regions.iter().map(|r| (r, false)));
                    }
                    _ => {}
                }
            }
        }
        out
    }

    /// Writes instructions that end their region. The jumps in `same` mean the same as reaching the end of the new region.
    ///
    /// Gives the values that the last jump carries, when it was one of them.
    fn run(&mut self, run: Run, same: &List<Jump>, outermost: bool) -> Res<Option<List<Val>>> {
        let mut run = run;
        // Cases that go on with others are written several times, and those inside of them even more often.
        if self.m.b.body().insts.len() > super::LARGEST {
            self.refuse("a derivative of cases that go on with the next one so often");
        }
        if self.refused.is_some() {
            return Ok(None);
        }
        while !run.is_empty() {
            let id = self.old.body.order[run.at(0)];
            run.start += 1;
            let i = self.old.body.insts[id];
            self.m.step()?;
            self.m.b.loc = i.loc;
            match i.op {
                op if op.has_regions() => {
                    if self.m.b.depth() > DEEPEST {
                        self.refuse("a derivative of a function with so many ways out");
                        return Ok(None);
                    }
                    if let Some(end) = self.construct(id, run, same)? {
                        return Ok(end);
                    }
                }
                Op::Break => return self.jump(Jump::Break(InstId(i.data)), id, same, outermost),
                Op::Continue => {
                    return self.jump(Jump::Continue(InstId(i.data)), id, same, outermost);
                }
                Op::Next => return self.jump(Jump::Next(InstId(i.data)), id, same, outermost),
                Op::Return => return self.jump(Jump::Return, id, same, outermost),
                Op::Unreachable => return Ok(None),
                _ => _ = self.old.copy(&mut self.m, id),
            }
        }
        Ok(None)
    }
    fn jump(
        &mut self,
        j: Jump,
        id: InstId,
        same: &List<Jump>,
        outermost: bool,
    ) -> Res<Option<List<Val>>> {
        if let Jump::Break(to) = j
            && let Some(&rest) = self.follow.get(&to)
        {
            return self.run(rest, same, outermost);
        }
        let args = self.old.args(id);
        if j == Jump::Return
            && !outermost
            && let Some(&v) = args.first()
        {
            self.wants.1 = true;
            if let Some(a) = self.result {
                self.m.store(a, v);
            }
        }
        if same.contains(&j) {
            return Ok((j != Jump::Return || outermost).then_some(args));
        }
        let code = match self.codes.iter().position(|&c| c == j) {
            Some(at) => at,
            None => {
                self.codes.push(j);
                self.codes.len() - 1
            }
        };
        self.wants.0 = true;
        if let Some(a) = self.exit {
            let code = self.m.int(code as i64 + 1);
            self.m.store(a, code);
        }
        self.pending.push(j);
        Ok(None)
    }
    /// Whether no jump is under way.
    fn goes_on(&mut self) -> Res<Val> {
        let Some(a) = self.exit else {
            return Ok(self.m.bool(true));
        };
        let code = self.m.load(a)?;
        let zero = self.m.int(0);
        Ok(self.m.op(Op::Eq, &[code, zero], TermId::BOOL))
    }
    /// Ends the jumps to a place that has been reached. Says whether another one may be under way.
    fn arrive(&mut self, j: Jump, since: usize) -> Res<bool> {
        let before = self.pending.len();
        let mut at = since;
        while at < self.pending.len() {
            if self.pending[at] == j {
                self.pending.remove(at);
            } else {
                at += 1;
            }
        }
        let others = self.pending.len() > since;
        if self.pending.len() < before
            && let Some(a) = self.exit
        {
            let zero = self.m.int(0);
            let new = if others {
                let ty = TermId::scalar(Scalar::I32);
                let at = self.codes.iter().position(|&c| c == j).unwrap_or(0);
                let own = self.m.int(at as i64 + 1);
                let code = self.m.load(a)?;
                let is_own = self.m.op(Op::Eq, &[code, own], TermId::BOOL);
                self.m.select(is_own, zero, code, ty)
            } else {
                zero
            };
            self.m.store(a, new);
        }
        Ok(others)
    }
    /// Writes the rest of a region so that it is skipped while a jump is under way.
    fn guarded(&mut self, rest: Run, same: &List<Jump>) -> Res<()> {
        // A jump that means the end of the region needs no test.
        if let &[only] = self.insts(rest) {
            let i = &self.old.body.insts[only];
            let j = match i.op {
                Op::Unreachable => return Ok(()),
                Op::Break => Some(Jump::Break(InstId(i.data))),
                Op::Continue => Some(Jump::Continue(InstId(i.data))),
                Op::Next => Some(Jump::Next(InstId(i.data))),
                _ => None,
            };
            if let Some(j) = j
                && same.contains(&j)
            {
                return Ok(());
            }
        }
        let go = self.goes_on()?;
        let new = self.m.b.begin(Op::If, 0, &[go], 2, &[]);
        self.m.b.open(new, 0, &[]);
        self.run(rest, same, false)?;
        self.m.b.jump(Op::Break, new, &[]);
        self.m.b.close();
        self.empty_side(new, 1);
        Ok(())
    }
    fn empty_side(&mut self, new: InstId, index: usize) {
        self.m.b.open(new, index, &[]);
        self.m.b.jump(Op::Break, new, &[]);
        self.m.b.close();
    }

    /// Writes an instruction with regions. Gives `Some` when that also wrote everything behind it.
    #[allow(clippy::option_option)]
    fn construct(
        &mut self,
        id: InstId,
        rest: Run,
        same: &List<Jump>,
    ) -> Res<Option<Option<List<Val>>>> {
        let op = self.old.body.insts[id].op;
        let since = self.pending.len();
        if op == Op::Loop {
            self.repeat(id)?;
            if self.arrive(Jump::Break(id), since)? {
                self.guarded(rest, same)?;
                return Ok(Some(None));
            }
            return Ok(None);
        }
        let exits = self.exits(id);
        if !exits.escapes && exits.is_plain {
            self.sides(id, &List::from([Jump::Break(id)]))?;
            return Ok(None);
        }
        if !self.old.body.insts[id].results.is_empty() {
            // Only expressions have results, and nothing leaves an expression in the middle.
            self.refuse("a derivative of a branch that gives a value and is left early");
            return Ok(Some(None));
        }
        if exits.falls <= 1 || self.insts(rest).len() == 1 {
            self.follow.insert(id, rest);
            self.sides(id, same)?;
            return Ok(Some(None));
        }
        self.sides(id, &List::from([Jump::Break(id)]))?;
        if self.arrive(Jump::Break(id), since)? {
            self.guarded(rest, same)?;
            return Ok(Some(None));
        }
        Ok(None)
    }
    /// Writes the regions of anything but a loop.
    fn sides(&mut self, id: InstId, same: &List<Jump>) -> Res<()> {
        let i = self.old.body.insts[id];
        match i.op {
            Op::Block => {
                let end = self.run(self.region(id, 0), same, false)?;
                for (n, r) in i.results.iter().enumerate() {
                    let ty = self.old.body.values[r];
                    let v = end.as_ref().and_then(|e| e.get(n)).copied();
                    let v = v.unwrap_or_else(|| self.m.zero(ty));
                    self.old.map(&mut self.m, r, v);
                }
            }
            Op::If => {
                let args = self.old.args(id);
                let types = self.old.result_types(id);
                let new = self.m.b.begin(Op::If, i.data, &args, 2, &types);
                self.m.b.set_flags(new, i.flags);
                for n in 0..2 {
                    self.m.b.open(new, n, &[]);
                    let end = self.run(self.region(id, n), same, false)?;
                    let end = match end {
                        Some(e) if e.len() == types.len() => e,
                        _ => types.iter().map(|&t| self.m.zero(t)).collect(),
                    };
                    self.m.b.jump(Op::Break, new, &end);
                    self.m.b.close();
                }
                self.old.map_results(&mut self.m, id, new);
            }
            _ => self.cases(id, same)?,
        }
        Ok(())
    }
    /// Writes a `switch` as a chain of `if`.
    fn cases(&mut self, id: InstId, same: &List<Jump>) -> Res<()> {
        let value = self.old.args(id)[0];
        let cases = List::from(self.old.body.cases_of(id));
        let mut open: List<InstId> = List::new();
        for (n, c) in cases.iter().enumerate() {
            if c.default {
                continue;
            }
            let mut hit: Option<Val> = None;
            for &v in self.old.body.args.slice(c.values) {
                let v = self.old.val(v);
                let one = self.m.op(Op::Eq, &[value, v], TermId::BOOL);
                hit = Some(match hit {
                    Some(h) => self.m.op(Op::Or, &[h, one], TermId::BOOL),
                    None => one,
                });
            }
            let hit = hit.unwrap_or_else(|| self.m.bool(false));
            let new = self.m.b.begin(Op::If, 0, &[hit], 2, &[]);
            self.m.b.open(new, 0, &[]);
            self.case(id, n, same)?;
            self.m.b.jump(Op::Break, new, &[]);
            self.m.b.close();
            self.m.b.open(new, 1, &[]);
            open.push(new);
            if self.m.b.depth() > 2 * DEEPEST {
                self.refuse("a derivative of a function with so many ways out");
                break;
            }
        }
        if let Some(n) = cases.iter().position(|c| c.default) {
            self.case(id, n, same)?;
        }
        while let Some(new) = open.pop() {
            self.m.b.jump(Op::Break, new, &[]);
            self.m.b.close();
        }
        Ok(())
    }
    /// Writes one region of a `switch`, and those that it goes on with.
    fn case(&mut self, id: InstId, index: usize, same: &List<Jump>) -> Res<()> {
        let mut at = index;
        loop {
            let run = self.region(id, at);
            let goes_on = self
                .insts(run)
                .last()
                .is_some_and(|&l| self.old.body.insts[l].op == Op::Fallthrough);
            if !goes_on {
                self.run(run, same, false)?;
                return Ok(());
            }
            let since = self.pending.len();
            self.run(Range::new(run.start, run.end - 1), same, false)?;
            if self.pending.len() > since {
                // Something may have left the case before its end.
                self.refuse(
                    "a derivative of a case that is left early or goes on with the next one",
                );
                return Ok(());
            }
            at += 1;
        }
    }

    // Loops.

    /// The place of the test at the start of a loop, if everything before it can be computed once more without harm.
    fn test_of(&self, id: InstId) -> Option<usize> {
        let body = self.old.body;
        for (n, &i) in self.insts(self.region(id, 0)).iter().enumerate() {
            let inst = &body.insts[i];
            if inst.op == Op::If && inst.results.is_empty() {
                let leaves = |index: usize, to: InstId| {
                    let run = self.insts(self.region(i, index));
                    matches!(run, &[only] if body.insts[only].op == Op::Break && body.insts[only].data == to.0)
                };
                return (leaves(0, i) && leaves(1, id)).then_some(n);
            }
            let is_harmless = match inst.op {
                Op::Call => body.args(i).iter().all(|&a| !self.is_address(a)),
                Op::If => true,
                Op::Block => inst.results.len() == 1,
                op => matches!(op.effect(), Effect::Pure | Effect::Reads),
            };
            if !is_harmless {
                return None;
            }
        }
        None
    }
    fn is_address(&self, v: Val) -> bool {
        match v.as_value() {
            Some(v) => matches!(
                self.m.w.terms.get(self.old.body.values[v]),
                Term::Mode { .. }
            ),
            None => false,
        }
    }
    fn repeat(&mut self, id: InstId) -> Res<()> {
        let i = self.old.body.insts[id];
        let exits = self.exits(id);
        let test = self.test_of(id);
        let whole = self.region(id, 0);
        // The test itself holds one of the ways out.
        let leaves = exits.escapes || exits.falls > test.is_some() as usize;
        let mut times = TermId(i.data);
        if i.data == 0 {
            let repeats = self.old.body.walk().into_iter().any(|j| {
                let j = &self.old.body.insts[j];
                j.op == Op::Continue && j.data == id.0
            });
            if !repeats {
                times = self.m.w.terms.int(1);
            } else if i.flags & flags::FORCE_UNROLL != 0
                && let Some(n) = super::count::count(self.m.w, self.old.body, id, test)
            {
                times = self.m.w.terms.int(n);
            }
        } else if test.is_none()
            && let Some(n) = self.m.w.terms.as_int(times)
            && (0..i64::from(i32::MAX)).contains(&n)
        {
            // The last time only finds out that the loop is over.
            times = self.m.w.terms.int(n + 1);
        }
        let new = self.m.b.begin(Op::Loop, times.0, &[], 2, &[]);
        // Where a variable says whether the loop goes on, nobody can count its rounds any more, and writing them out would fail.
        let words = match leaves {
            true => i.flags & !WRITTEN_OUT,
            false => i.flags,
        };
        self.m.b.set_flags(new, words);
        self.m.b.open(new, 0, &[]);
        let since = self.pending.len();
        let go = match test {
            Some(n) if !leaves => self.condition(whole, n)?,
            Some(n) => {
                let go = self.goes_on()?;
                let both = self.m.b.begin(Op::If, 0, &[go], 2, &[TermId::BOOL]);
                self.m.b.open(both, 0, &[]);
                let c = self.condition(whole, n)?;
                self.m.b.jump(Op::Break, both, &[c]);
                self.m.b.close();
                self.m.b.open(both, 1, &[]);
                let no = self.m.bool(false);
                self.m.b.jump(Op::Break, both, &[no]);
                self.m.b.close();
                self.wants.0 = true;
                self.m.b.result(both, 0)
            }
            None => {
                self.wants.0 = true;
                self.goes_on()?
            }
        };
        let leave = self.m.b.begin(Op::If, 0, &[go], 2, &[]);
        self.empty_side(leave, 0);
        self.m.b.open(leave, 1, &[]);
        self.m.b.jump(Op::Break, new, &[]);
        self.m.b.close();
        let start = whole.start + test.map_or(0, |n| n as u32 + 1);
        self.run(
            Range::new(start, whole.end),
            &List::from([Jump::Continue(id)]),
            false,
        )?;
        let step = self.region(id, 1);
        let same = List::from([Jump::Next(id)]);
        if self.arrive(Jump::Continue(id), since)? {
            self.guarded(step, &same)?;
        } else {
            self.run(step, &same, false)?;
        }
        self.m.b.jump(Op::Continue, new, &[]);
        self.m.b.close();
        self.m.b.open(new, 1, &[]);
        self.m.b.jump(Op::Next, new, &[]);
        self.m.b.close();
        Ok(())
    }
    /// Writes what comes before the test of a loop, and gives the condition.
    fn condition(&mut self, run: Run, n: usize) -> Res<Val> {
        let test = self.insts(run)[n];
        self.run(
            Range::new(run.start, run.start + n as u32),
            &List::new(),
            false,
        )?;
        Ok(self.old.args(test)[0])
    }
}

/// The region that each instruction is in, and the region in which each value is made.
pub(crate) struct Places {
    pub insts: Table<InstId, RegionId>,
    pub values: Table<ValueId, RegionId>,
    /// The loops around each region, the outermost first.
    pub loops: Table<RegionId, List<InstId>>,
    /// The region around each region.
    around: Table<RegionId, Option<RegionId>>,
}

impl Places {
    pub fn new(body: &Body<Generic>) -> Places {
        let mut p = Places {
            insts: Table::new(),
            values: Table::new(),
            loops: Table::new(),
            around: Table::new(),
        };
        p.insts.resize(body.insts.len(), body.root);
        p.values.resize(body.values.len(), body.root);
        p.loops.resize(body.regions.len(), List::new());
        p.around.resize(body.regions.len(), None);
        let mut open = List::from([body.root]);
        while let Some(r) = open.pop() {
            for &i in body.insts_of(r) {
                p.insts[i] = r;
                for v in body.insts[i].results.iter() {
                    p.values[v] = r;
                }
                for inner in body.insts[i].regions.iter() {
                    let mut loops = p.loops[r].clone();
                    if body.insts[i].op == Op::Loop {
                        loops.push(i);
                    }
                    p.loops[inner] = loops;
                    p.around[inner] = Some(r);
                    open.push(inner);
                }
            }
        }
        p
    }
    /// The loops around a value in whose rounds it can be another one.
    ///
    /// A value that is the same in all rounds of a loop is kept once and not once for each.
    /// This also keeps a resource recognizable, which it is not after a way through an array.
    pub fn rounds(
        &self,
        body: &Body<Generic>,
        defs: &Table<ValueId, Option<InstId>>,
        v: ValueId,
    ) -> List<InstId> {
        let mut loops = self.loops[self.values[v]].clone();
        while let Some(&l) = loops.last() {
            let mut left = PARTS;
            if !self.is_same(body, defs, Val::value(v), l, &mut left) {
                break;
            }
            loops.pop();
        }
        loops
    }
    /// Whether a value is the same in all rounds of a loop, as far as `left` instructions tell, which counts down.
    fn is_same(
        &self,
        body: &Body<Generic>,
        defs: &Table<ValueId, Option<InstId>>,
        v: Val,
        l: InstId,
        left: &mut u32,
    ) -> bool {
        let Some(v) = v.as_value() else {
            return true;
        };
        if !self.loops[self.values[v]].contains(&l) {
            return true;
        }
        let Some(d) = defs[v].filter(|_| *left > 0) else {
            return false;
        };
        *left -= 1;
        let i = &body.insts[d];
        if i.op == Op::Load {
            let place = body.args(d)[0].as_value();
            return place.is_some_and(|p| !self.is_touched(body, defs, p, l));
        }
        i.op.effect() == Effect::Pure
            && i.regions.is_empty()
            && (body.args(d).iter()).all(|&a| self.is_same(body, defs, a, l, left))
    }
    /// Whether a loop may change what is in a place. It cannot when the place is a variable from outside that it only reads.
    ///
    /// Any address that is made from the variable counts as a change, because the loop can write there under another name.
    fn is_touched(
        &self,
        body: &Body<Generic>,
        defs: &Table<ValueId, Option<InstId>>,
        place: ValueId,
        l: InstId,
    ) -> bool {
        let is_var = defs[place].is_some_and(|d| body.insts[d].op == Op::Var);
        let changes = |i: InstId| {
            let op = body.insts[i].op;
            op != Op::Load
                && body.args(i).iter().any(|a| a.as_value() == Some(place))
                && (op.gives_address() || self.loops[self.insts[i]].contains(&l))
        };
        !is_var || self.loops[self.values[place]].contains(&l) || body.insts.ids().any(changes)
    }
    /// Whether a region is another one or around it.
    pub fn encloses(&self, outer: RegionId, inner: RegionId) -> bool {
        let mut at = Some(inner);
        while let Some(r) = at {
            if r == outer {
                return true;
            }
            at = self.around[r];
        }
        false
    }
}
