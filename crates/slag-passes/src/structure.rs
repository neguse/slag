//! Gives jumps the form that every structured language can express.
//!
//! Afterwards
//! - `break` to a `block` or an `if` ends a region of that very instruction,
//! - `break` to a `loop` or `switch` leaves the innermost of these, and `continue` repeats the innermost `loop`,
//!   from inside a `switch` too if the language allows it,
//! - the second region of a loop only leads to the next round. In SPIR-V it does not even end the shader.
//!
//! A jump that goes further is handled in one of these ways, and the first that fits is taken:
//! 1. Nothing follows the construct that the jump leaves. Then leaving the outer one and the inner one is the same.
//! 2. The code that follows runs on one way only. It moves to the end of that way.
//! 3. The outer construct becomes a loop that runs once, and the jump leaves the loop.
//! 4. The inner construct is a `loop` or `switch`. It gives a number that says how it was left, and a test follows it.

use crate::draft::Draft;
use crate::facts::Facts;
use slag_base::{List, Map, Set, Table};
use slag_ir::*;

/// How many constructs may move the code that follows them into themselves.
/// Each makes the nesting one deeper, and a loop that runs once does not.
const MOVES: usize = 8;

pub fn structure<P: Phase, F: Facts<P>>(body: &mut Body<P>, facts: &mut F, jumps: Jumps) {
    if unstructured_jump(body, jumps).is_none() {
        return;
    }
    let mut d = Draft::new(body);
    let mut breaks: Table<InstId, List<InstId>> = Table::new();
    breaks.resize(d.insts.len(), List::new());
    for &i in body.order.as_slice() {
        if body.insts[i].op == Op::Break {
            breaks[InstId(body.insts[i].data)].push(i);
        }
    }
    let loops: List<InstId> = body
        .walk()
        .into_iter()
        .filter(|i| body.insts[*i].op == Op::Loop)
        .collect();
    for &l in &loops {
        plain_step(&mut d, &mut breaks, l, jumps);
    }
    let mut s = Structure {
        d,
        breaks,
        moved: false,
        jumps,
        facts,
    };
    s.merge_tails();
    s.region(s.d.root);
    *body = s.d.finish(facts);
}

/// Moves the second region of a loop to the end of the first, if it does something else than lead to the next round.
fn plain_step<P: Phase>(
    d: &mut Draft<P>,
    breaks: &mut Table<InstId, List<InstId>>,
    l: InstId,
    jumps: Jumps,
) {
    let (body, step) = (d.insts[l].regions[0], d.insts[l].regions[1]);
    // Jumps out of the step, and whether it returns or ends the shader.
    let (mut leaves, mut ends) = (false, false);
    let mut continues: List<InstId> = List::new();
    let mut open: List<(RegionId, bool)> = List::from([(step, true), (body, false)]);
    let mut inside: Set<InstId> = Set::new();
    let mut targets: List<InstId> = List::new();
    while let Some((r, in_step)) = open.pop() {
        for &i in &d.regions[r].insts {
            let inst = &d.insts[i];
            let to = InstId(inst.data);
            match inst.op {
                Op::Continue if to == l => continues.push(i),
                Op::Return if in_step => leaves = true,
                Op::Unreachable => {}
                op if op.is_end() => ends |= in_step,
                Op::Break | Op::Continue if in_step => targets.push(to),
                _ => {}
            }
            if in_step && inst.op.has_regions() {
                inside.insert(i);
            }
            open.extend(inst.regions.iter().map(|r| (*r, in_step)));
        }
    }
    leaves |= targets.iter().any(|t| !inside.contains(t));
    leaves |= ends && !jumps.step_can_end && !continues.is_empty();
    if !leaves {
        return;
    }
    let loc = d.insts[l].loc;
    let params = core::mem::take(&mut d.regions[step].params);
    let code = d.cut(step, 0);
    let last = d.regions[body].insts.last().copied();
    if continues.len() == 1 && continues.first().copied() == last {
        // The body goes on with the step in only one place.
        let at = d.regions[body].insts.len() - 1;
        let jump = d.cut(body, at)[0];
        for (k, &p) in params.iter().enumerate() {
            let v = d.insts[jump].args[k];
            d.replace(p, v);
        }
        d.append_all(body, code);
    } else {
        let block = d.inst(Op::Block, 0, &[], loc);
        breaks.push(List::new());
        let inner = d.region(Some(block));
        let old = d.cut(body, 0);
        d.append_all(inner, old);
        d.insts[block].regions.push(inner);
        d.insts[block].results = params;
        for &c in &continues {
            d.insts[c].op = Op::Break;
            d.insts[c].data = block.0;
            breaks[block].push(c);
        }
        d.append(body, block);
        d.append_all(body, code);
    }
    // The step now only hands over the values.
    if let Some(&end) = d.regions[body].insts.last()
        && d.insts[end].op == Op::Next
    {
        d.insts[end].op = Op::Continue;
    }
    let outer = d.regions[body].params.clone();
    let mut new = List::new();
    for v in outer {
        let ty = d.values[v];
        new.push(d.value(ty));
    }
    let args: List<Val> = new.iter().map(|v| Val::value(*v)).collect();
    d.regions[step].params = new;
    let next = d.inst(Op::Next, l.0, &args, loc);
    breaks.push(List::new());
    d.append(step, next);
}

struct Structure<'a, P: Phase, F> {
    d: Draft<P>,
    /// The `break`s to each construct, and jumps that led there before they were changed. `jumps_to` drops those.
    breaks: Table<InstId, List<InstId>>,
    /// A construct inside the one that is being settled has become a loop, so jumps out of it have changed.
    moved: bool,
    jumps: Jumps,
    facts: &'a mut F,
}

impl<P: Phase, F: Facts<P>> Structure<'_, P, F> {
    fn op(&self, i: InstId) -> Op {
        self.d.insts[i].op
    }
    fn inst(&mut self, op: Op, data: u32, args: &[Val], like: InstId) -> InstId {
        self.breaks.push(List::new());
        let loc = self.d.insts[like].loc;
        self.d.inst(op, data, args, loc)
    }
    /// The `break`s to a construct.
    ///
    /// A jump that is changed stays in its old list until somebody asks here.
    /// Taking it out at once would go through the whole list for each construct that a jump leaves.
    fn jumps_to(&mut self, t: InstId) -> &mut List<InstId> {
        let insts = &self.d.insts;
        let list = &mut self.breaks[t];
        list.retain(|j| insts[*j].op == Op::Break && insts[*j].data == t.0);
        list
    }
    fn is_deep(&self, jump: InstId) -> bool {
        self.d.parent(jump) != Some(InstId(self.d.insts[jump].data))
    }
    /// The construct in region `r` that contains an instruction.
    fn child(&self, r: RegionId, mut i: InstId) -> InstId {
        while self.d.insts[i].home != r {
            i = self.d.parent(i).expect("the region is around it");
        }
        i
    }
    /// Whether nothing happens between the construct at position `at` and the end of `t`.
    fn ends(&self, r: RegionId, at: usize, t: InstId) -> bool {
        let insts = &self.d.regions[r].insts;
        let last = &self.d.insts[insts[insts.len() - 1]];
        at + 2 == insts.len()
            && (last.op == Op::Unreachable || last.op == Op::Break && last.data == t.0)
    }

    /// Way 1, for all constructs from the outside to the inside.
    ///
    /// It comes first, because a loop that is the last thing in its block can then be left with the result of the block.
    fn merge_tails(&mut self) {
        let mut open: List<RegionId> = List::from([self.d.root]);
        while let Some(r) = open.pop() {
            for k in 0..self.d.regions[r].insts.len() {
                let i = self.d.regions[r].insts[k];
                let mut inside = self.deep_jumps(i);
                for n in 0..self.d.insts[i].regions.len() {
                    let r = self.d.insts[i].regions[n];
                    self.merge_tail(i, r, &mut inside);
                    open.push(r);
                }
            }
        }
    }

    /// The jumps to `t` that leave other constructs too, by the one of these that is directly in a region of `t`.
    fn deep_jumps(&mut self, t: InstId) -> Map<InstId, List<InstId>> {
        let mut out: Map<InstId, List<InstId>> = Map::new();
        if !matches!(self.op(t), Op::Block | Op::If | Op::Switch) {
            return out;
        }
        for j in self.jumps_to(t).clone() {
            let mut child = j;
            while let Some(p) = self.d.parent(child)
                && p != t
            {
                child = p;
            }
            if child != j {
                out.get_or_insert_with(child, List::new).push(j);
            }
        }
        out
    }

    fn merge_tail(&mut self, t: InstId, r: RegionId, inside: &mut Map<InstId, List<InstId>>) {
        if self.op(t) == Op::Loop {
            return;
        }
        let n = self.d.regions[r].insts.len();
        if n < 2 || !self.ends(r, n - 2, t) {
            return;
        }
        let c = self.d.regions[r].insts[n - 2];
        // From inside an `if`, a `switch` can be left directly.
        let direct = self.op(t) == Op::Switch && matches!(self.op(c), Op::If | Op::Block);
        if self.op(c).has_regions()
            && !direct
            && let Some(inside) = inside.get_mut(&c)
        {
            let inside = core::mem::take(inside);
            self.merge(t, r, c, inside);
        }
    }

    /// Makes `inside`, the jumps from inside `c` to `t`, leave `c` instead. `c` is the last construct in region `r` of `t`.
    fn merge(&mut self, t: InstId, r: RegionId, c: InstId, inside: List<InstId>) {
        if inside.is_empty() {
            return;
        }
        let at = self.d.regions[r].insts.len() - 1;
        let last = self.d.cut(r, at)[0];
        let normal = core::mem::take(self.jumps_to(c));
        let old = core::mem::take(&mut self.d.insts[c].results);
        let ends = self.d.insts[last].op == Op::Break;
        for j in normal {
            if !ends {
                // Leaving `c` like this led to a place that is never reached.
                self.d.insts[j].op = Op::Unreachable;
                self.d.insts[j].args = List::new();
                continue;
            }
            let given = self.d.insts[j].args.clone();
            let args = self.d.insts[last].args.clone();
            self.d.insts[j].args = args
                .iter()
                .map(|&a| {
                    let a = self.d.now(a);
                    let k = old.iter().position(|o| Val::value(*o) == a);
                    k.map_or(a, |k| given[k])
                })
                .collect();
            self.breaks[c].push(j);
        }
        for j in inside {
            self.d.insts[j].data = c.0;
            self.breaks[c].push(j);
        }
        self.d.insts[last].op = Op::Unreachable;
        let mut results = List::new();
        for k in 0..self.d.insts[t].results.len() {
            let ty = self.d.values[self.d.insts[t].results[k]];
            results.push(self.d.value(ty));
        }
        let args: List<Val> = results.iter().map(|v| Val::value(*v)).collect();
        self.d.insts[c].results = results;
        let end = self.inst(Op::Break, t.0, &args, last);
        self.d.append(r, end);
        self.breaks[t].push(end);
    }

    fn contains(&self, c: InstId, mut i: InstId) -> bool {
        while let Some(p) = self.d.parent(i) {
            if p == c {
                return true;
            }
            i = p;
        }
        false
    }

    /// Handles everything in a region. Gives the jumps that leave it.
    fn region(&mut self, r: RegionId) -> List<InstId> {
        let mut out = List::new();
        let mut at = 0;
        while at < self.d.regions[r].insts.len() {
            let i = self.d.regions[r].insts[at];
            if matches!(self.op(i), Op::Break | Op::Continue) {
                out.push(i);
            } else if self.op(i).has_regions() {
                out.append(&mut self.construct(i));
            }
            // What a construct has put behind itself comes next.
            at += 1;
        }
        out
    }

    /// Handles one construct. Gives the jumps from inside it that go further out.
    fn construct(&mut self, t: InstId) -> List<InstId> {
        let mut out = List::new();
        for k in 0..self.d.insts[t].regions.len() {
            let r = self.d.insts[t].regions[k];
            out.append(&mut self.region(r));
        }
        let mut t = t;
        if matches!(self.op(t), Op::Block | Op::If) {
            if !self.settle(t) {
                t = self.run_once(t);
            }
            if core::mem::take(&mut self.moved) {
                out = self.leaving(t);
            }
        }
        // Settling has turned some jumps into others that stay inside.
        out.retain(|j| {
            let i = &self.d.insts[*j];
            matches!(i.op, Op::Break | Op::Continue)
                && i.data != t.0
                && !self.contains(t, InstId(i.data))
        });
        self.leave(t, &out)
    }

    /// Way 4 for those of the jumps that must not cross `t`. Gives the others.
    fn leave(&mut self, t: InstId, jumps: &[InstId]) -> List<InstId> {
        let (further, rest): (List<InstId>, List<InstId>) = match self.op(t) {
            Op::Loop => (List::from(jumps), List::new()),
            Op::Switch if !self.jumps.skips_switch => (List::from(jumps), List::new()),
            Op::Switch => {
                let (mut a, mut b) = (List::new(), List::new());
                for &j in jumps {
                    let other = self.op(j) == Op::Continue;
                    if other { &mut b } else { &mut a }.push(j);
                }
                (a, b)
            }
            _ => (List::new(), List::from(jumps)),
        };
        if !further.is_empty() {
            self.leave_by_number(t, &further);
        }
        rest
    }

    /// The jumps inside `t` that go further out.
    fn leaving(&self, t: InstId) -> List<InstId> {
        let mut out = List::new();
        let mut open: List<RegionId> = self.d.insts[t].regions.clone();
        while let Some(r) = open.pop() {
            for &i in &self.d.regions[r].insts {
                let inst = &self.d.insts[i];
                let to = InstId(inst.data);
                if matches!(inst.op, Op::Break | Op::Continue) && to != t && !self.contains(t, to) {
                    out.push(i);
                }
                open.extend(inst.regions.iter().copied());
            }
        }
        out
    }

    /// Ways 1 and 2 for the jumps to a `block` or `if`. Gives `false` when they do not suffice.
    fn settle(&mut self, t: InstId) -> bool {
        for k in 0..self.d.insts[t].regions.len() {
            let r = self.d.insts[t].regions[k];
            // The constructs in the region that contain jumps to `t`.
            let all = self.jumps_to(t).clone();
            let mut from: List<InstId> = all
                .into_iter()
                .filter(|j| self.is_deep(*j) && self.contains_region(r, *j))
                .map(|j| self.child(r, j))
                .collect();
            if from.is_empty() {
                continue;
            }
            from.sort_unstable();
            from.dedup();
            if from.len() > MOVES {
                return false;
            }
            let from: List<(usize, InstId)> = self.d.regions[r]
                .insts
                .iter()
                .copied()
                .enumerate()
                .filter(|(_, i)| from.contains(i))
                .collect();
            for (n, &(at, c)) in from.iter().enumerate() {
                let last = n + 1 == from.len();
                let end = last && self.ends(r, at, t);
                if !end && self.jumps_to(c).len() > 1 {
                    return false;
                }
            }
            for &(at, c) in from.iter().rev() {
                if !self.ends(r, at, t) {
                    let rest = self.d.cut(r, at + 1);
                    let normal = core::mem::take(self.jumps_to(c));
                    if let Some(&j) = normal.first() {
                        let home = self.d.insts[j].home;
                        let end = self.d.regions[home].insts.len() - 1;
                        self.d.cut(home, end);
                        for k in 0..self.d.insts[c].results.len() {
                            let (old, new) = (self.d.insts[c].results[k], self.d.insts[j].args[k]);
                            self.d.replace(old, new);
                        }
                        self.d.insts[c].results = List::new();
                        self.d.append_all(home, rest);
                    } else {
                        // The rest can never run.
                        self.forget(rest);
                    }
                    let end = self.inst(Op::Unreachable, 0, &[], c);
                    self.d.append(r, end);
                }
                let all = self.jumps_to(t).clone();
                let inside = all.into_iter().filter(|j| self.contains(c, *j));
                let inside: List<InstId> = inside.collect();
                self.merge(t, r, c, inside);
                if !self.settle(c) {
                    let l = self.run_once(c);
                    let out = self.leaving(l);
                    self.leave(l, &out);
                    self.moved = true;
                }
            }
        }
        true
    }

    /// Marks instructions as no longer part of the program.
    fn forget(&mut self, insts: List<InstId>) {
        let mut open = insts;
        while let Some(i) = open.pop() {
            self.d.insts[i].op = Op::Unreachable;
            for k in 0..self.d.insts[i].regions.len() {
                let r = self.d.insts[i].regions[k];
                open.append(&mut self.d.cut(r, 0));
            }
        }
    }

    fn contains_region(&self, r: RegionId, mut i: InstId) -> bool {
        loop {
            if self.d.insts[i].home == r {
                return true;
            }
            match self.d.parent(i) {
                Some(p) => i = p,
                None => return false,
            }
        }
    }

    /// Way 3. Gives the loop.
    fn run_once(&mut self, t: InstId) -> InstId {
        let l = if self.op(t) == Op::Block {
            self.d.insts[t].op = Op::Loop;
            self.d.insts[t].data = 0;
            t
        } else {
            let l = self.inst(Op::Loop, 0, &[], t);
            let (home, at) = (self.d.insts[t].home, self.d.position(t));
            self.d.regions[home].insts[at] = l;
            self.d.insts[l].home = home;
            let body = self.d.region(Some(l));
            self.d.insts[l].regions.push(body);
            self.d.insts[l].results = core::mem::take(&mut self.d.insts[t].results);
            let end = self.inst(Op::Unreachable, 0, &[], t);
            self.d.append(body, t);
            self.d.append(body, end);
            let all = core::mem::take(self.jumps_to(t));
            for &j in &all {
                self.d.insts[j].data = l.0;
            }
            self.breaks[l] = all;
            l
        };
        let step = self.d.region(Some(l));
        let end = self.inst(Op::Unreachable, 0, &[], l);
        self.d.append(step, end);
        self.d.insts[l].regions.push(step);
        l
    }

    /// Way 4: `jumps` leave the loop or switch `t`, and what follows it does the rest.
    fn leave_by_number(&mut self, t: InstId, jumps: &[InstId]) {
        // A `continue` may also cross a `switch` inside `t`, which it was allowed to until `t` became a loop.
        let mut jumps: List<InstId> = List::from(jumps);
        for j in &mut jumps {
            while let Some(s) = self.switch_between(*j, t) {
                *j = self.cross(s, &[*j])[0];
            }
        }
        let made = self.cross(t, &jumps);
        debug_assert!(!made.is_empty());
    }

    fn switch_between(&self, mut i: InstId, t: InstId) -> Option<InstId> {
        while let Some(p) = self.d.parent(i) {
            if p == t {
                return None;
            }
            if self.op(p) == Op::Switch {
                return Some(p);
            }
            i = p;
        }
        None
    }

    /// Rewrites jumps out of `t` and puts tests behind it. Gives the jumps that continue the way.
    fn cross(&mut self, t: InstId, jumps: &[InstId]) -> List<InstId> {
        let bool_ = self.facts.bool_ty();
        let uint = self.facts.uint_ty();
        // The different places to go to.
        let mut goals: List<(Op, u32)> = List::new();
        for &j in jumps {
            let goal = (self.op(j), self.d.insts[j].data);
            if !goals.contains(&goal) {
                goals.push(goal);
            }
        }
        let normal = self.jumps_to(t).clone();
        let returns = !normal.is_empty();
        let old = self.d.insts[t].results.len();
        // Without a normal way out there is one way less to tell apart.
        let ways = goals.len() + returns as usize;
        let mut slots: List<P::Ty> = List::new();
        let numbered = ways > 1;
        if numbered {
            slots.push(if ways == 2 { bool_ } else { uint });
        }
        // Values of the same type share a result, unless one jump needs both.
        let mut places: List<List<usize>> = List::new();
        for &(op, data) in &goals {
            let tys = self.goal_types(op, InstId(data));
            let mut taken: List<usize> = List::new();
            for ty in tys {
                let free = (numbered as usize..slots.len())
                    .find(|k| slots[*k] == ty && !taken.contains(k))
                    .unwrap_or_else(|| {
                        slots.push(ty);
                        slots.len() - 1
                    });
                taken.push(free);
            }
            places.push(taken);
        }
        let number = |s: &mut Self, way: usize| {
            if ways == 2 {
                let mut n = s.facts.uint(way as u32);
                n = s
                    .facts
                    .fold(Op::Cast, 0, &[n], bool_)
                    .expect("a constant can be converted");
                n
            } else {
                s.facts.uint(way as u32)
            }
        };
        let undefined: List<Val> = slots.iter().map(|t| self.facts.undef(*t)).collect();
        for &j in &normal {
            let mut extra = undefined.clone();
            if numbered {
                extra[0] = number(self, 0);
            }
            self.d.insts[j].args.append(&mut extra);
        }
        for &j in jumps {
            let goal = (self.op(j), self.d.insts[j].data);
            let g = goals.iter().position(|x| *x == goal).expect("a goal");
            let mut args = List::new();
            for k in 0..old {
                let ty = self.d.values[self.d.insts[t].results[k]];
                args.push(self.facts.undef(ty));
            }
            let mut extra = undefined.clone();
            if numbered {
                extra[0] = number(self, g + returns as usize);
            }
            for (k, &a) in places[g].iter().zip(&self.d.insts[j].args) {
                extra[*k] = a;
            }
            args.append(&mut extra);
            self.d.insts[j].op = Op::Break;
            self.d.insts[j].data = t.0;
            self.d.insts[j].args = args;
            self.breaks[t].push(j);
        }
        let mut results: List<Val> = List::new();
        for &ty in &slots {
            let v = self.d.value(ty);
            self.d.insts[t].results.push(v);
            results.push(Val::value(v));
        }
        // The tests.
        let home = self.d.insts[t].home;
        let mut at = self.d.position(t) + 1;
        if !returns {
            let rest = self.d.cut(home, at);
            self.forget(rest);
        }
        let mut made = List::new();
        for (g, &(op, data)) in goals.iter().enumerate() {
            let args: List<Val> = places[g].iter().map(|k| results[*k]).collect();
            let jump = self.inst(op, data, &args, t);
            if op == Op::Break {
                self.breaks[InstId(data)].push(jump);
            }
            made.push(jump);
            if !returns && g + 1 == goals.len() {
                self.d.append(home, jump);
                break;
            }
            let way = g + returns as usize;
            // The number of the first way is false if there are two.
            let (test, on_true) = if ways == 2 {
                (results[0], way == 1)
            } else {
                let n = number(self, way);
                let test = self.inst(Op::Eq, 0, &[results[0], n], t);
                let v = self.d.value(bool_);
                self.d.insts[test].results.push(v);
                self.d.insert(home, at, test);
                at += 1;
                (Val::value(v), true)
            };
            let choice = self.inst(Op::If, 0, &[test], t);
            self.d.insert(home, at, choice);
            at += 1;
            for k in 0..2 {
                let r = self.d.region(Some(choice));
                self.d.insts[choice].regions.push(r);
                if (k == 0) == on_true {
                    self.d.append(r, jump);
                } else {
                    let end = self.inst(Op::Break, choice.0, &[], t);
                    self.d.append(r, end);
                    self.breaks[choice].push(end);
                }
            }
        }
        made
    }

    fn goal_types(&self, op: Op, t: InstId) -> List<P::Ty> {
        let to = &self.d.insts[t];
        let values = match op {
            Op::Continue => &self.d.regions[to.regions[1]].params,
            _ => &to.results,
        };
        values.iter().map(|v| self.d.values[*v]).collect()
    }
}
