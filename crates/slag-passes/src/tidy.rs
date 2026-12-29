//! Removes what has no effect and simplifies what remains.
//!
//! [`tidy`] looks at a body once to find out what is needed, and copies only that.
//! It repeats this while the copy still finds something to simplify.

use crate::facts::Facts;
use crate::reduce;
use slag_base::{Id, List, Set, Table};
use slag_ir::*;

/// Rounds after which the rest is left as it is. Each round costs a copy of the body.
const ROUNDS: usize = 8;

/// Simplifies a body. With `structured`, jumps have already got their final form and keep it.
/// A loop that runs once then stays, because it is there for something that breaks out of its middle.
pub fn tidy<P: Phase, F: Facts<P>>(body: &mut Body<P>, facts: &mut F, structured: bool) {
    for _ in 0..ROUNDS {
        let plan = Plan::new(body, facts);
        let mut edit = Tidy {
            facts,
            plan: &plan,
            structured,
            spliced: Table::new(),
            changes: 0,
        };
        edit.spliced.resize(body.insts.len(), false);
        let new = Copier::run(body, &mut edit);
        let changes = edit.changes;
        *body = new;
        if changes == 0 {
            return;
        }
    }
}

/// Whether running a body changes nothing that is still there afterwards.
/// A loop without an end is a change, because it keeps other code from running.
pub fn is_idle<P: Phase, F: Facts<P>>(body: &Body<P>, facts: &F) -> bool {
    let mut is_own: Table<ValueId, bool> = Table::new();
    is_own.resize(body.values.len(), false);
    let (mut loops, mut left) = (List::new(), Set::default());
    for i in body.walk() {
        let inst = &body.insts[i];
        let first = body.args(i).first().and_then(|a| a.as_value());
        let is_inside = first.is_some_and(|v| is_own[v]);
        match inst.op {
            Op::Var => is_own[inst.results.at(0)] = true,
            Op::FieldPtr | Op::ElemPtr => is_own[inst.results.at(0)] = is_inside,
            Op::Store | Op::StoreSwizzle if is_inside => {}
            op if op.names_function() && facts.is_idle(P::Callee::new(inst.data as usize)) => {}
            Op::Loop => loops.push(i),
            Op::Break => _ = left.insert(InstId(inst.data)),
            op if op.effect() == Effect::Control || op.is_removable() => {}
            _ => return false,
        }
    }
    loops.iter().all(|l| left.contains(l))
}

/// Where a value comes from.
#[derive(Clone, Copy)]
enum Origin {
    /// Result number `.1` of an instruction.
    Result(InstId, u32),
    /// Parameter number `.2` of region `.1` of a loop.
    Param(InstId, u32, u32),
    Root,
}

/// What a body needs.
struct Plan {
    live_insts: Table<InstId, bool>,
    live_values: Table<ValueId, bool>,
    /// Results and loop parameters that always equal another value.
    same: Table<ValueId, Option<Val>>,
    /// Whether anything leaves a construct from a place other than the end of one of its own regions.
    deep: Table<InstId, bool>,
    repeats: Table<InstId, bool>,
}

/// What is known about the values that reach a result or a loop parameter.
#[derive(Clone, Copy, PartialEq)]
enum Known {
    /// Nothing has reached it.
    Nothing,
    Is(Val),
    Differs,
}

/// A region around the instruction that is looked at.
struct Around {
    /// The construct that it belongs to, or `None` for the function.
    owner: Option<InstId>,
    /// Whether its end leads to what stands behind that construct, and nowhere else.
    is_plain: bool,
    /// Whether something with an effect stands between the instruction and the end.
    is_busy: bool,
}

impl Around {
    fn new<P: Phase>(body: &Body<P>, owner: Option<InstId>, end: InstId) -> Around {
        let end = (body.insts[end].op, body.insts[end].data);
        let is_plain = match owner {
            None => end.0 == Op::Return,
            Some(o) => {
                end == (Op::Break, o.0) && !matches!(body.insts[o].op, Op::Loop | Op::Expand)
            }
        };
        Around {
            owner,
            is_plain,
            is_busy: false,
        }
    }
}

/// Whether a jump at the end of the last of these regions leads where going on behind its construct leads too, without anything that has an effect on the way.
fn leads_to(around: &[Around], target: Option<InstId>) -> bool {
    for a in around.iter().rev().skip(1) {
        if a.is_busy || !a.is_plain {
            return false;
        }
        if a.owner == target {
            return true;
        }
    }
    false
}

struct Survey<'a, P: Phase> {
    body: &'a Body<P>,
    order: List<InstId>,
    /// Position in `order`.
    at: Table<InstId, u32>,
    parent: Table<InstId, Option<InstId>>,
    origin: Table<ValueId, Origin>,
    /// The jumps to each construct, as linked lists.
    first_jump: Table<InstId, Option<InstId>>,
    next_jump: Table<InstId, Option<InstId>>,
}

impl<'a, P: Phase> Survey<'a, P> {
    fn new(body: &'a Body<P>) -> Self {
        let n = body.insts.len();
        let mut s = Survey {
            body,
            order: body.walk(),
            at: Table::new(),
            parent: Table::new(),
            origin: Table::new(),
            first_jump: Table::new(),
            next_jump: Table::new(),
        };
        s.at.resize(n, u32::MAX);
        s.parent.resize(n, None);
        s.origin.resize(body.values.len(), Origin::Root);
        s.first_jump.resize(n, None);
        s.next_jump.resize(n, None);
        for (k, &i) in s.order.iter().enumerate() {
            let inst = &body.insts[i];
            s.at[i] = k as u32;
            for (k, v) in inst.results.iter().enumerate() {
                s.origin[v] = Origin::Result(i, k as u32);
            }
            for (n, r) in inst.regions.iter().enumerate() {
                for (k, v) in body.regions[r].params.iter().enumerate() {
                    s.origin[v] = Origin::Param(i, n as u32, k as u32);
                }
                for &c in body.insts_of(r) {
                    s.parent[c] = Some(i);
                }
            }
        }
        // Backwards, so that the lists are in the order of the code.
        for &i in s.order.iter().rev() {
            if matches!(body.insts[i].op, Op::Break | Op::Continue | Op::Next) {
                let t = InstId(body.insts[i].data);
                s.next_jump[i] = s.first_jump[t].replace(i);
            }
        }
        s
    }
    fn jumps(&self, to: InstId, op: Op) -> impl Iterator<Item = InstId> {
        core::iter::successors(self.first_jump[to], |j| self.next_jump[*j])
            .filter(move |j| self.body.insts[*j].op == op)
    }
    /// Visits every result and loop parameter with each operand that is passed to it.
    /// The last argument is the position before which another value has to be made to be visible there.
    fn passed(&self, mut visit: impl FnMut(ValueId, Val, u32)) {
        let body = self.body;
        for &i in &self.order {
            let inst = &body.insts[i];
            let target = InstId(inst.data);
            let (to, limit) = match inst.op {
                Op::Loop => (body.regions[inst.regions.at(0)].params, self.at[i]),
                Op::Next => (
                    body.regions[body.insts[target].regions.at(0)].params,
                    self.at[target],
                ),
                // The second region sees the parameters of the first.
                Op::Continue => (
                    body.regions[body.insts[target].regions.at(1)].params,
                    self.at[target] + 1,
                ),
                Op::Break => (body.insts[target].results, self.at[target]),
                _ => continue,
            };
            for (v, &a) in to.iter().zip(body.args(i)) {
                visit(v, a, limit);
            }
        }
    }
    /// The value that an operand always equals, or nothing if none has reached it yet.
    fn resolve(&self, known: &Table<ValueId, Known>, arg: Val) -> Option<Val> {
        let Some(a) = arg.as_value() else {
            return Some(arg);
        };
        match (known[a], self.origin[a]) {
            (Known::Is(x), _) => Some(x),
            (Known::Differs, _) | (_, Origin::Root) => Some(arg),
            (_, Origin::Result(i, _)) if !self.body.insts[i].op.has_regions() => Some(arg),
            _ => None,
        }
    }
    fn join<F: Facts<P>>(
        &self,
        facts: &F,
        known: Known,
        arg: Option<Val>,
        v: ValueId,
        limit: u32,
    ) -> Known {
        let Some(arg) = arg.filter(|a| *a != Val::value(v) && !facts.is_undef(*a)) else {
            return known;
        };
        let visible = self.position(arg).is_none_or(|p| p < limit);
        match known {
            Known::Nothing if visible => Known::Is(arg),
            Known::Is(x) if x == arg => known,
            _ => Known::Differs,
        }
    }
    fn position(&self, v: Val) -> Option<u32> {
        match self.origin[v.as_value()?] {
            Origin::Result(i, _) | Origin::Param(i, ..) => Some(self.at[i]),
            Origin::Root => None,
        }
    }
}

impl Plan {
    fn new<P: Phase, F: Facts<P>>(body: &Body<P>, facts: &F) -> Plan {
        let s = Survey::new(body);
        let mut plan = Plan {
            live_insts: Table::new(),
            live_values: Table::new(),
            same: Table::new(),
            deep: Table::new(),
            repeats: Table::new(),
        };
        plan.live_insts.resize(body.insts.len(), false);
        plan.live_values.resize(body.values.len(), false);
        plan.same.resize(body.values.len(), None);
        plan.deep.resize(body.insts.len(), false);
        plan.repeats.resize(body.insts.len(), false);
        for &i in &s.order {
            let inst = &body.insts[i];
            match inst.op {
                Op::Break if s.parent[i] != Some(InstId(inst.data)) => {
                    plan.deep[InstId(inst.data)] = true;
                }
                Op::Continue => plan.repeats[InstId(inst.data)] = true,
                _ => {}
            }
        }
        plan.find_same(&s, facts);
        plan.mark(&s, facts);
        plan
    }

    /// Finds results and loop parameters that get the same value on every way.
    fn find_same<P: Phase, F: Facts<P>>(&mut self, s: &Survey<P>, facts: &F) {
        let mut known: Table<ValueId, Known> = Table::new();
        known.resize(s.body.values.len(), Known::Nothing);
        // Values start as "not reached yet" and only ever get worse, so this ends.
        // With many loops inside each other it may take long, and then nothing is known.
        let mut rounds = 0;
        loop {
            let mut changed = false;
            s.passed(|v, arg, limit| {
                let new = s.join(facts, known[v], s.resolve(&known, arg), v, limit);
                changed |= new != known[v];
                known[v] = new;
            });
            if !changed {
                break;
            }
            rounds += 1;
            if rounds == ROUNDS {
                return;
            }
        }
        // A value that first looked constant has misled the ones that depend on it. They may still all get that value.
        for _ in 0..ROUNDS {
            let mut fresh: Table<ValueId, Known> = Table::new();
            fresh.resize(s.body.values.len(), Known::Nothing);
            s.passed(|v, arg, limit| {
                fresh[v] = s.join(facts, fresh[v], s.resolve(&known, arg), v, limit);
            });
            let mut better = false;
            for (v, f) in fresh.iter() {
                if known[v] == Known::Differs && matches!(f, Known::Is(_)) {
                    known[v] = *f;
                    better = true;
                }
            }
            if !better {
                break;
            }
        }
        for (v, k) in known.iter() {
            if let Known::Is(x) = k {
                self.same[v] = Some(*x);
            }
        }
    }

    fn mark<P: Phase, F: Facts<P>>(&mut self, s: &Survey<P>, facts: &F) {
        let body = s.body;
        // Variables that nobody reads need no stores.
        let mut variable: Table<ValueId, Option<ValueId>> = Table::new();
        variable.resize(body.values.len(), None);
        let mut read: Table<ValueId, bool> = Table::new();
        read.resize(body.values.len(), false);
        let var_of = |variable: &Table<ValueId, Option<ValueId>>, v: Val| {
            v.as_value().and_then(|v| variable[v])
        };
        for &i in &s.order {
            let inst = &body.insts[i];
            let args = body.args(i);
            if inst.op == Op::Var {
                let v = inst.results.at(0);
                variable[v] = Some(v);
                // A debugger reads it.
                read[v] = inst.flags & flags::SHOWN != 0;
            }
            for (k, &a) in args.iter().enumerate() {
                let Some(root) = var_of(&variable, a) else {
                    continue;
                };
                match inst.op {
                    Op::FieldPtr | Op::ElemPtr if k == 0 => {
                        variable[inst.results.at(0)] = Some(root);
                    }
                    Op::Store | Op::StoreSwizzle if k == 0 => {}
                    _ => read[root] = true,
                }
            }
        }
        let needed = |i: InstId| {
            let inst = &body.insts[i];
            match inst.op {
                Op::Store | Op::StoreSwizzle => {
                    var_of(&variable, body.args(i)[0]).is_none_or(|v| read[v])
                }
                Op::Return => true,
                op if op.names_function() => !facts.is_idle(P::Callee::new(inst.data as usize)),
                op if op.has_regions() || op.is_terminator() => false,
                op => !op.is_removable(),
            }
        };
        // Whether a construct has an effect, and how far out its jumps go. Children come before their parents.
        let mut effect: Table<InstId, bool> = Table::new();
        effect.resize(body.insts.len(), false);
        let mut reach: Table<InstId, u32> = Table::new();
        reach.resize(body.insts.len(), u32::MAX);
        let mut anchored: Table<InstId, bool> = Table::new();
        anchored.resize(body.insts.len(), false);
        let mut around: List<Around> = List::new();
        for &i in s.order.iter().rev() {
            let inst = &body.insts[i];
            let is_end = inst.op.is_terminator();
            let left = if is_end { s.parent[i] } else { Some(i) };
            if around.last().is_some_and(|a| a.owner == left) {
                around.pop();
            }
            if is_end {
                around.push(Around::new(body, left, i));
            }
            // Jumping over code without an effect is the same as running it.
            let target = match inst.op {
                Op::Return => None,
                _ => Some(InstId(inst.data)),
            };
            let passes_nothing = match inst.op {
                Op::Return => body.args(i).is_empty(),
                Op::Break => body.insts[InstId(inst.data)].results.is_empty(),
                _ => false,
            } && leads_to(&around, target);
            let mut has_effect = effect[i] || needed(i) && !passes_nothing;
            let mut out = reach[i];
            match inst.op {
                Op::Break if passes_nothing => {}
                Op::Break | Op::Continue | Op::Next => out = s.at[InstId(inst.data)],
                // A loop that nothing ends keeps the code after it from running.
                Op::Loop => has_effect |= s.jumps(i, Op::Break).next().is_none(),
                _ => {}
            }
            anchored[i] = has_effect || out < s.at[i];
            if let Some(a) = around.last_mut().filter(|_| !is_end) {
                a.is_busy |= anchored[i];
            }
            if let Some(p) = s.parent[i] {
                effect[p] |= has_effect;
                reach[p] = reach[p].min(out);
            }
        }
        let mut insts: List<InstId> = List::new();
        let mut values: List<ValueId> = List::new();
        for &i in &s.order {
            let top = s.parent[i].is_none() && body.insts[i].op.has_regions() && anchored[i];
            if needed(i) || top {
                insts.push(i);
            }
        }
        loop {
            if let Some(i) = insts.pop() {
                if self.live_insts[i] {
                    continue;
                }
                self.live_insts[i] = true;
                let inst = &body.insts[i];
                if inst.op != Op::Loop {
                    values.extend(body.args(i).iter().filter_map(|a| a.as_value()));
                }
                if inst.op == Op::Switch {
                    for c in body.cases_of(i) {
                        let vs = body.args.slice(c.values);
                        values.extend(vs.iter().filter_map(|a| a.as_value()));
                    }
                }
                for r in inst.regions.iter() {
                    for &c in body.insts_of(r) {
                        if body.insts[c].op.has_regions() && anchored[c] {
                            insts.push(c);
                        }
                    }
                }
                continue;
            }
            let Some(v) = values.pop() else { break };
            if self.live_values[v] {
                continue;
            }
            self.live_values[v] = true;
            if let Some(x) = self.same[v] {
                values.extend(x.as_value());
                // The construct has to stay when it can be left in other ways, and that is decided by `anchored`.
                continue;
            }
            let mut from = |jumps: InstId, op: Op, k: u32| {
                for j in s.jumps(jumps, op) {
                    values.extend(body.args(j)[k as usize].as_value());
                }
            };
            match s.origin[v] {
                Origin::Result(i, k) => {
                    insts.push(i);
                    if body.insts[i].op.has_regions() {
                        from(i, Op::Break, k);
                    }
                }
                Origin::Param(i, region, k) => {
                    insts.push(i);
                    if region == 1 {
                        from(i, Op::Continue, k);
                    } else {
                        from(i, Op::Next, k);
                        values.extend(body.args(i)[k as usize].as_value());
                    }
                }
                Origin::Root => {}
            }
        }
    }

    fn keeps(&self, v: ValueId) -> bool {
        self.live_values[v] && self.same[v].is_none()
    }
}

struct Tidy<'a, F> {
    facts: &'a mut F,
    plan: &'a Plan,
    structured: bool,
    /// Constructs whose content has been put in their place.
    spliced: Table<InstId, bool>,
    changes: usize,
}

impl<P: Phase, F: Facts<P>> Edit<P, P> for Tidy<'_, F> {
    fn ty(&mut self, ty: P::Ty) -> P::Ty {
        ty
    }
    fn constant(&mut self, c: P::Const) -> Val {
        Val::constant(c)
    }
    fn callee(&mut self, f: P::Callee) -> P::Callee {
        f
    }
    fn inst(&mut self, c: &mut Copier<'_, P, P>, id: InstId) -> bool {
        let i = c.src.insts[id];
        if i.op.is_terminator() {
            return self.jump(c, id);
        }
        if !self.plan.live_insts[id] {
            self.changes += 1;
            // Only values that turned out to be others can still be used.
            for v in i.results.iter() {
                self.same(c, v);
            }
            return true;
        }
        if i.op.has_regions() {
            self.construct(c, id);
            return true;
        }
        if i.results.len() != 1 {
            return false;
        }
        let old = i.results.at(0);
        let args = c.vals(c.src.args(id), self);
        let ty = c.src.values[old];
        c.out.flags = i.flags;
        let new = reduce::reduce(self.facts, &mut c.out, i.op, i.data, &args, ty);
        c.out.flags = 0;
        if let Some(new) = new {
            self.changes += 1;
            c.map(old, new);
        }
        new.is_some()
    }
}

impl<F> Tidy<'_, F> {
    /// Uses the other value for one that always equals it.
    fn same<P: Phase>(&mut self, c: &mut Copier<'_, P, P>, v: ValueId) -> bool
    where
        F: Facts<P>,
    {
        let Some(x) = self.plan.same[v].filter(|_| self.plan.live_values[v]) else {
            return false;
        };
        let x = c.val(x, self);
        c.map(v, x);
        true
    }

    fn jump<P: Phase>(&mut self, c: &mut Copier<'_, P, P>, id: InstId) -> bool
    where
        F: Facts<P>,
    {
        let src = c.src;
        let i = src.insts[id];
        let target = InstId(i.data);
        let to = match i.op {
            Op::Break => src.insts[target].results,
            Op::Next => src.regions[src.insts[target].regions.at(0)].params,
            Op::Continue => src.regions[src.insts[target].regions.at(1)].params,
            _ => return false,
        };
        let mut args = List::new();
        for (v, &a) in to.iter().zip(src.args(id)) {
            if !self.plan.keeps(v) {
                continue;
            }
            let a = c.val(a, self);
            if self.spliced[target] {
                c.map(v, a);
            }
            args.push(a);
        }
        if !self.spliced[target] {
            c.out.loc = i.loc;
            let target = c.target(target);
            c.out.jump(i.op, target, &args);
        }
        true
    }

    /// Puts the content of a region in the place of its construct.
    fn splice<P: Phase>(&mut self, c: &mut Copier<'_, P, P>, id: InstId, region: RegionId)
    where
        F: Facts<P>,
    {
        self.changes += 1;
        self.spliced[id] = true;
        c.region_insts(region, self);
        for v in c.src.insts[id].results.iter() {
            self.same(c, v);
        }
    }

    fn construct<P: Phase>(&mut self, c: &mut Copier<'_, P, P>, id: InstId)
    where
        F: Facts<P>,
    {
        let src = c.src;
        let i = src.insts[id];
        let args: List<Val> = match i.op {
            Op::Loop => List::new(),
            _ => c.vals(src.args(id), self),
        };
        // The only region that runs, if that is known.
        let mut only = match i.op {
            Op::Block => Some(0),
            Op::If => self.facts.number(args[0]).map(|n| (n == 0) as usize),
            // It runs for every number, and the compiler for HLSL before shader model 6.0 loses what is in it.
            Op::Switch if i.regions.len() == 1 => Some(0),
            Op::Switch => self.facts.number(args[0]).and_then(|n| {
                let cases = src.cases_of(id);
                let mut hit = None;
                for (k, case) in cases.iter().enumerate() {
                    for &v in src.args.slice(case.values) {
                        let v = c.val(v, self);
                        let same = self.facts.number(v)? == n;
                        if same && hit.is_none() {
                            hit = Some(k);
                        }
                    }
                }
                hit.or_else(|| cases.iter().position(|c| c.default))
            }),
            Op::Loop if !self.plan.repeats[id] => Some(0),
            _ => None,
        };
        if let Some(k) = only
            && i.op == Op::Switch
            && has_fallthrough(src, i.regions.at(k))
        {
            only = None;
        }
        if let Some(k) = only {
            let once = i.op == Op::Loop;
            let region = i.regions.at(k);
            // Jumps from deep inside a `block` have no counterpart in structured languages.
            if !(self.structured && self.plan.deep[id]) {
                if once {
                    for (v, &a) in src.regions[region].params.iter().zip(src.args(id)) {
                        if self.plan.keeps(v) {
                            let a = c.val(a, self);
                            c.map(v, a);
                        } else {
                            self.same(c, v);
                        }
                    }
                }
                if !self.plan.deep[id] {
                    return self.splice(c, id, region);
                }
                self.changes += (i.op != Op::Block) as usize;
                let results = self.kept_types(src, i.results);
                let new = c.out.begin(Op::Block, 0, &[], 1, &results);
                c.map_target(id, new);
                c.out.open(new, 0, &[]);
                c.region_insts(region, self);
                c.out.close();
                return self.results(c, id, new);
            }
        }
        if i.op == Op::If && self.choose(c, id, args[0]) {
            return;
        }
        let results = self.kept_types(src, i.results);
        let dropped = i.results.len() - results.len();
        self.changes += dropped;
        // Some languages have no way to write a region of a `switch` that no value selects.
        let entered: List<usize> = (0..i.regions.len())
            .filter(|&k| {
                i.op != Op::Switch
                    || src.cases_of(id)[k].default
                    || !src.cases_of(id)[k].values.is_empty()
                    || k > 0 && has_fallthrough(src, i.regions.at(k - 1))
            })
            .collect();
        self.changes += i.regions.len() - entered.len();
        let new = match i.op {
            Op::Switch => {
                let cases: List<(List<Val>, bool)> = entered
                    .iter()
                    .map(|&k| src.cases_of(id)[k])
                    .map(|case| (c.vals(src.args.slice(case.values), self), case.default))
                    .collect();
                let refs: List<(&[Val], bool)> = cases.iter().map(|(v, d)| (&v[..], *d)).collect();
                c.out.begin_switch(args[0], &refs, &results)
            }
            Op::Loop => {
                let params = src.regions[i.regions.at(0)].params;
                let mut first = List::new();
                for (v, &a) in params.iter().zip(src.args(id)) {
                    if self.plan.keeps(v) {
                        first.push(c.val(a, self));
                    }
                }
                c.out.begin(i.op, i.data, &first, i.regions.len(), &results)
            }
            _ => c.out.begin(i.op, i.data, &args, i.regions.len(), &results),
        };
        c.out.set_flags(new, i.flags);
        c.map_target(id, new);
        for (k, &old) in entered.iter().enumerate() {
            let r = i.regions.at(old);
            let params = src.regions[r].params;
            let tys = self.kept_types(src, params);
            self.changes += params.len() - tys.len();
            let mut opened = c.out.open(new, k, &tys).iter();
            for v in params.iter() {
                if self.plan.keeps(v) {
                    c.map(v, Val::value(opened.next().expect("one for each kept")));
                } else {
                    self.same(c, v);
                }
            }
            if i.op == Op::Loop && k == 1 && !self.plan.repeats[id] {
                // Nothing leads here.
                c.out.emit(Op::Unreachable, 0, &[], &[]);
            } else {
                c.region_insts(r, self);
            }
            c.out.close();
        }
        self.results(c, id, new);
    }

    fn kept_types<P: Phase>(
        &self,
        src: &Body<P>,
        values: slag_base::Range<ValueId>,
    ) -> List<P::Ty> {
        values
            .iter()
            .filter(|v| self.plan.keeps(*v))
            .map(|v| src.values[v])
            .collect()
    }

    fn results<P: Phase>(&mut self, c: &mut Copier<'_, P, P>, old: InstId, new: InstId)
    where
        F: Facts<P>,
    {
        let mut made = c.out.results(new).iter();
        for v in c.src.insts[old].results.iter() {
            if self.plan.keeps(v) {
                c.map(v, Val::value(made.next().expect("one for each kept")));
            } else {
                self.same(c, v);
            }
        }
    }

    /// Turns an `if` that only chooses between values into `select`.
    fn choose<P: Phase>(&mut self, c: &mut Copier<'_, P, P>, id: InstId, cond: Val) -> bool
    where
        F: Facts<P>,
    {
        let src = c.src;
        let i = src.insts[id];
        let mut ends = [None; 2];
        for (end, r) in ends.iter_mut().zip(i.regions.iter()) {
            let last = src.terminator(r).expect("a region ends with a jump");
            let jump = src.insts[last];
            let plain = src
                .insts_of(r)
                .iter()
                .all(|x| *x == last || !self.plan.live_insts[*x]);
            if !plain || jump.op != Op::Break || jump.data != id.0 {
                return false;
            }
            *end = Some(last);
        }
        let [Some(yes), Some(no)] = ends else {
            return false;
        };
        let kept: List<usize> = (0..i.results.len())
            .filter(|k| self.plan.keeps(i.results.at(*k)))
            .collect();
        let selectable = |k: &usize| reduce::selectable(self.facts, src.values[i.results.at(*k)]);
        // `select` evaluates both sides, and `[branch]` asks for a jump.
        let has_to_jump = i.flags & body::flags::BRANCH != 0 && !kept.is_empty();
        if has_to_jump || !kept.iter().all(selectable) {
            return false;
        }
        self.changes += 1;
        for k in 0..i.results.len() {
            let v = i.results.at(k);
            if !self.plan.keeps(v) {
                self.same(c, v);
                continue;
            }
            // The regions are not copied, so a value that equals another one has to be looked up here.
            let other = |a: Val| a.as_value().and_then(|v| self.plan.same[v]).unwrap_or(a);
            let (a, b) = (other(src.args(yes)[k]), other(src.args(no)[k]));
            let (a, b) = (c.val(a, self), c.val(b, self));
            let ty = src.values[v];
            let new = reduce::val(self.facts, &mut c.out, Op::Select, 0, &[cond, a, b], ty);
            c.map(v, new);
        }
        true
    }
}

fn has_fallthrough<P: Phase>(b: &Body<P>, r: RegionId) -> bool {
    b.terminator(r)
        .is_some_and(|t| b.insts[t].op == Op::Fallthrough)
}
