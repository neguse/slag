//! A way out that no thread takes, for loops in which all threads do the same.
//!
//! Apple's compiler takes such a loop out of the threads' code and lets the GPU run it once for all of them.
//! There, what a loop hands on, from one round to a later one or to the code behind it, can be what it should be one round later.
//! The compiler does this whichever language the loop came from, and nothing turns it off.
//! It cannot do it when a condition for leaving the loop depends on the thread, so these loops get one that does and is never true.
//!
//! Other loops stay in the threads' code anyway: those that hand on something from round to round that depends on the thread, and those in which each thread has something to do itself, such as reading a texture.
//! A number that only counts the rounds is always right, and so is everything in a short loop that nothing but the number of its rounds ends, because the compiler writes such rounds out.
//!
//! The compiler replaces a loop that does nothing but add up integers by a product, and breaks off when it does not know the number of rounds.
//! It leaves the loop alone when there is such a condition.
//!
//! DXC does the same to such a loop. Its product has 33 bits, which its own check refuses.
//! A shader for Direct3D cannot take one more input without a change of what the stage before it gives, so the condition is made there of a number that decides how often the loop runs.

use crate::differing::{self, Between, Known, Nest};
use crate::facts::{Facts, Tables, split};
use crate::{calls, entry, reduce, systems};
use slag_base::{Diags, List, Map, Name, Names, Set, Table};
use slag_ir::*;

/// The most instructions in all rounds of a loop that the compiler surely writes out. It does so up to about twice as many.
const WRITTEN_OUT: u32 = 256;
/// How many instructions may lie between a number and the one of the next round.
const STEPS: usize = 16;
/// How many values are looked at to find out how the next round gets a number.
const FOLLOWED: usize = 1 << 10;

/// Gives a condition to the loops that need one. Jumps have to be in their final form.
pub fn settle(m: &mut Module<Mono>, platform: &Platform, names: &mut Names) {
    // Neither of the two compilers reads these.
    if matches!(platform.lang, Lang::Dxil | Lang::Interp) {
        return;
    }
    let is_d3d = platform.lang == Lang::Hlsl;
    let has_loops = |f: &Func<Mono>| f.body.insts.iter().any(|(_, i)| i.op == Op::Loop);
    if !m.funcs.iter().any(|(_, f)| has_loops(f)) {
        return;
    }
    // Whether functions reach themselves has been looked at before.
    let Some(order) = calls::callees_first(m, names, &mut Diags::new()) else {
        return;
    };
    let mut found: Map<FuncId, List<Found>> = Map::new();
    let (mut t, funcs) = split(m);
    let mut callees: Table<FuncId, Callee> = funcs.ids().map(|_| Callee::default()).collect();
    for &f in &order {
        let mut look = Look::new(&funcs[f].body, &mut t, &callees, is_d3d);
        let all = look.all();
        let callee = look.callee();
        if !all.is_empty() {
            found.insert(f, all);
        }
        callees[f] = callee;
    }
    if found.is_empty() {
        return;
    }
    let known = differing::find(m, &order, Between::All);
    let roots = m.roots();
    let mut wanted = Wanted {
        exits: m.funcs.ids().map(|_| Map::new()).collect(),
        takes: m.funcs.ids().map(|_| false).collect(),
        changes: List::new(),
    };
    // Functions that nothing starts come last, because they may call the others.
    let unused = m.funcs.ids().filter(|f| !order.contains(f));
    for f in order.iter().copied().chain(unused) {
        if let (Some(all), Some(known)) = (found.get(&f), &known[f]) {
            let exits = all.iter().filter(|l| is_wanted(known, l));
            wanted.exits[f] = exits.map(|l| (l.at, l.exit)).collect();
        }
        let insts = &m.funcs[f].body.insts;
        let mut calls = insts.iter().filter(|(_, i)| i.op == Op::Call);
        if !wanted.exits[f].is_empty() || calls.any(|(_, i)| wanted.takes[FuncId(i.data)]) {
            wanted.changes.push(f);
            wanted.takes[f] = !is_d3d && order.contains(&f) && !roots.contains(&f);
        }
    }
    if !wanted.changes.is_empty() {
        add(m, platform, names, &wanted);
    }
}

/// Where the condition has to go.
struct Wanted {
    /// The `if`s that get it in each function.
    exits: Table<FuncId, Map<InstId, Exit>>,
    /// The functions that get the condition from those that call them.
    takes: Table<FuncId, bool>,
    /// The functions that have such an `if` or call one that takes the condition.
    changes: List<FuncId>,
}

/// How an `if` leaves a loop.
#[derive(Clone, Copy)]
struct Exit {
    /// Whether it does so when its condition is true.
    on_true: bool,
    /// The integer that a condition for Direct3D is made of.
    bound: Option<Val>,
}

/// A loop that hands something on.
struct Found {
    /// The `if` that leaves the loop.
    at: InstId,
    exit: Exit,
    /// What decides about leaving the loop and changes from round to round.
    conditions: List<Val>,
    /// How the loop makes what it hands on from round to round. Mere counters are not among it.
    ways: List<Way>,
    /// Whether small numbers can be mixed up in it.
    is_mixed: bool,
    /// Whether it is a sum that the compiler breaks off at.
    is_sum: bool,
}

/// How a number of the next round is made.
struct Way {
    new: Val,
    /// Whether it can be the one of this round.
    is_passed: bool,
    /// Whether something is calculated with the one of this round.
    is_made: bool,
    /// Whether something else that changes from round to round goes into it.
    takes_more: bool,
    /// What goes into it and is not made in the loop.
    given: List<Val>,
}

/// What a call takes and leaves.
#[derive(Clone, Default)]
struct Callee {
    /// How many instructions run, or the largest number if that is not known.
    size: u32,
    /// Whether it reads memory that others can change, and whether it writes there.
    reads: bool,
    writes: bool,
    /// Whether each thread has to call it itself.
    is_own: bool,
    /// Whether it does nothing but add up integers.
    adds: bool,
    /// The parameters that hold the addresses of places to which it writes.
    through: List<usize>,
}

/// Whether a loop gets the condition. That is so when no thread does anything else in it than the others, as far as the compiler can tell.
///
/// A way out under a condition that stays the same does not count, because the compiler can ask for it before the loop.
/// A number of the thread that is only passed on, or replaced by what all threads have, does not count either, because the compiler can choose between the two behind the loop.
fn is_wanted(k: &Known, l: &Found) -> bool {
    let differs = |v: &Val| k.differs(*v);
    let is_own =
        |w: &Way| differs(&w.new) && (w.is_made || w.is_passed && w.given.iter().any(differs));
    let is_split = l.conditions.iter().any(differs);
    l.is_sum || !is_split && (l.is_mixed || !l.ways.iter().any(is_own))
}

/// Looks for the loops of a function that hand something on.
struct Look<'a, 't> {
    b: &'a Body<Mono>,
    t: &'a mut Tables<'t>,
    n: Nest,
    defs: Table<ValueId, Option<InstId>>,
    /// The construct, the region and the place of each parameter of a region.
    owners: Map<ValueId, (InstId, usize, usize)>,
    /// What changes from round to round of the loop that is looked at.
    changing: Table<ValueId, differing::Parts>,
    uses: Table<ValueId, u32>,
    /// What is known about the functions that this one calls.
    callees: &'a Table<FuncId, Callee>,
    /// What all rounds of a loop take, for those whose rounds are known.
    costs: Map<InstId, u32>,
    /// Whether only the loops matter that DXC refuses.
    is_d3d: bool,
}

impl<'a, 't> Look<'a, 't> {
    fn new(
        b: &'a Body<Mono>,
        t: &'a mut Tables<'t>,
        callees: &'a Table<FuncId, Callee>,
        is_d3d: bool,
    ) -> Self {
        let n = Nest::new(b);
        let mut owners = Map::new();
        for &i in &n.walk {
            for (r, region) in b.insts[i].regions.iter().enumerate() {
                for (k, v) in b.regions[region].params.iter().enumerate() {
                    owners.insert(v, (i, r, k));
                }
            }
        }
        let mut changing = Table::new();
        changing.resize(b.values.len(), 0);
        Look {
            b,
            t,
            n,
            owners,
            changing,
            defs: b.definitions(),
            uses: b.use_counts(),
            callees,
            costs: Map::new(),
            is_d3d,
        }
    }
    fn all(&mut self) -> List<Found> {
        let mut out = List::new();
        // Inner loops first, because what they take counts for the outer ones.
        for k in (0..self.n.walk.len()).rev() {
            let id = self.n.walk[k];
            if self.b.insts[id].op == Op::Loop
                && let Some(l) = self.one(id)
            {
                out.push(l);
            }
        }
        out
    }

    fn one(&mut self, l: InstId) -> Option<Found> {
        let b = self.b;
        let continues = self.n.jumps_of(b, l, Op::Continue);
        if continues.is_empty() {
            return None;
        }
        let [body, step] = [0, 1].map(|k| b.insts[l].regions.at(k));
        let params = b.regions[body].params;
        let next = b.terminator(step).filter(|&n| b.insts[n].op == Op::Next)?;
        // What `continue` always brings can be looked at in its place.
        let resolved = |v: Val| {
            let own = b.regions[step].params;
            let Some(k) = v.as_value().and_then(|v| own.iter().position(|p| p == v)) else {
                return v;
            };
            let first = b.args(continues[0])[k];
            match continues.iter().all(|&c| b.args(c)[k] == first) {
                true => first,
                false => v,
            }
        };
        let news: List<(ValueId, Val)> = params
            .iter()
            .zip(b.args(next))
            .map(|(p, &v)| (p, resolved(v)))
            .collect();

        let exit = self.exit(l)?;
        self.find_changing(l);
        let is_late = {
            let mut now = starts(&news, b.args(l));
            self.known(l, b.args(exit.0)[0], &mut now, STEPS).is_none()
        };
        let is_same = |v: Val| self.is_same(l, v);
        // A number that is made only from the one before it takes no other value along.
        let (mut counts, mut ways) = (Set::new(), List::new());
        for &(p, new) in &news {
            let way = self.way(l, new, p);
            if way.takes_more {
                ways.push(way);
            } else {
                counts.insert(Val::value(p));
                counts.insert(self.uncast(new));
            }
        }
        let is_count = |v: Val| counts.contains(&self.uncast(v));
        let breaks = self.n.jumps_of(b, l, Op::Break);
        let is_kept = |&v: &Val| !is_same(v) && !is_count(v);
        let mut has_more = !ways.is_empty();
        has_more |= breaks.iter().any(|&j| b.args(j).iter().any(is_kept));
        for &i in self.n.within(l) {
            let args = b.args(i);
            if b.insts[i].op == Op::Call {
                let callee = &self.callees[FuncId(b.insts[i].data)];
                // A variable of the loop is a new one in each round.
                let stays = |&k: &usize| !self.n.makes(l, self.root(args[k]));
                has_more |= callee.writes || callee.through.iter().any(stays);
            } else if let Some((place, what)) = stored(b, i) {
                // The last thing written to one place is handed on as well.
                has_more |= place.iter().all(|&v| is_same(v)) && !is_same(what);
            }
        }
        let is_work = |&i: &InstId| match b.insts[i].op.effect() {
            Effect::Pure | Effect::Control => false,
            Effect::Reads => !b.insts[i].results.iter().all(|v| is_same(Val::value(v))),
            _ => true,
        };
        let within = self.n.within(l);
        let has_work = within.iter().any(is_work);
        // When the compiler knows how many rounds there are, it can put some of them together, and then the places are the same in all that are left.
        let is_own = |&i: &InstId| self.is_own(i) || is_late && self.stores_along(l, i);
        let is_own = self.n.within(l).iter().any(is_own);
        let returns = self.n.returns.iter().filter(|r| self.n.contains(l, **r));
        let leaving: List<InstId> = breaks.iter().chain(returns).copied().collect();
        let conditions = leaving.iter();
        let conditions = conditions.flat_map(|&j| self.n.conditions(b, j, Some(l)));
        let conditions: List<Val> = conditions.filter(|&v| !is_same(v)).collect();
        let is_sum = |&(p, new): &(ValueId, Val)| self.adds_up(l, new, p);
        let adds_up = match has_work {
            false => news.iter().all(is_sum),
            true => within.iter().all(|&i| self.adds(i)),
        };
        // Of two integers with less than 32 bits for different ways out, the compiler now and then takes the wrong one, whatever else is in the loop.
        let is_small = |ty: TypeId| {
            let s = self.t.types.get(ty).scalar();
            s.is_some_and(|s| s.is_int() && s.bits() < 32)
        };
        let mut handed = b.insts[l]
            .results
            .iter()
            .chain(news.iter().map(|&(p, _)| p));
        let is_mixed = leaving.len() > 1 && handed.any(|v| is_small(b.values[v]));
        if self.is_written_out(l, exit, &news) || !has_more || is_own && !is_mixed {
            return None;
        }
        let is_sum = adds_up && is_late;
        let bound = match self.is_d3d {
            true => Some(self.bound(l, exit.0).filter(|_| is_sum)?),
            false => None,
        };
        let (at, on_true) = exit;
        Some(Found {
            at,
            exit: Exit { on_true, bound },
            conditions,
            ways,
            is_mixed,
            is_sum,
        })
    }

    /// An integer that decides how often a loop runs, and is known before it.
    fn bound(&self, l: InstId, exit: InstId) -> Option<Val> {
        let b = self.b;
        let mut seen: Set<ValueId> = Set::new();
        let mut open: List<Val> = List::from([b.args(exit)[0]]);
        while let Some(v) = open.pop() {
            let Some(value) = v.as_value().filter(|&v| seen.insert(v)) else {
                continue;
            };
            if seen.len() > FOLLOWED {
                break;
            }
            if !self.n.makes(l, v) {
                let ty = self.t.types.get(b.values[value]);
                if matches!(ty, Type::Scalar(s) | Type::Vector(s, _) if s.is_int()) {
                    return Some(v);
                }
                continue;
            }
            match (self.owners.get(&value), self.defs[value]) {
                // What the first round begins with.
                (Some(&(i, 0, k)), _) if i == l => open.push(b.args(l)[k]),
                (_, Some(d)) if !b.insts[d].op.has_regions() => {
                    open.extend_from_slice(b.args(d));
                }
                _ => {}
            }
        }
        None
    }

    /// An `if` that leaves a loop, with whether it does so when its condition is true. One that every round comes to is better.
    fn exit(&self, l: InstId) -> Option<(InstId, bool)> {
        let b = self.b;
        let leaves = |r: RegionId| {
            b.terminator(r).is_some_and(|i| match b.insts[i].op {
                Op::Break => InstId(b.insts[i].data) == l,
                op => op == Op::Return,
            })
        };
        let mut found = None;
        for &i in self.n.within(l) {
            if b.insts[i].op == Op::If
                && let Some(k) = b.insts[i].regions.iter().position(leaves)
            {
                if self.n.parent[i] == Some(l) {
                    return Some((i, k == 0));
                }
                found = found.or(Some((i, k == 0)));
            }
        }
        found
    }

    /// Whether a value is the same one in every round of the loop that is looked at.
    fn is_same(&self, l: InstId, v: Val) -> bool {
        !self.n.makes(l, v) || v.as_value().is_none_or(|v| self.changing[v] == 0)
    }

    /// Finds what changes from round to round of a loop.
    fn find_changing(&mut self, l: InstId) {
        let b = self.b;
        let mut changing = core::mem::take(&mut self.changing);
        let mut written: List<Val> = List::new();
        let mut is_unknown = false;
        for &i in self.n.within(l) {
            match b.insts[i].op {
                Op::Call => {
                    let callee = &self.callees[FuncId(b.insts[i].data)];
                    is_unknown |= callee.writes;
                    written.extend(callee.through.iter().map(|&k| self.root(b.args(i)[k])));
                }
                op if op.effect() == Effect::Writes => match b.args(i).first() {
                    Some(&to) => written.push(self.root(to)),
                    None => is_unknown = true,
                },
                _ => {}
            }
        }
        let is_new = |i: InstId| {
            let (inst, args) = (&b.insts[i], b.args(i));
            match (inst.op.effect(), args.first()) {
                (Effect::Pure, _) => false,
                (_, _) if inst.op == Op::Call => {
                    let callee = &self.callees[FuncId(inst.data)];
                    callee.writes || callee.reads && (is_unknown || !written.is_empty())
                }
                // What stands for a buffer stays the same when something is written into it.
                (Effect::Reads, Some(&from)) => {
                    !inst.results.iter().any(|v| self.is_handle(Val::value(v)))
                        && (is_unknown || written.contains(&self.root(from)))
                }
                _ => true,
            }
        };
        differing::find_changing(b, self.t, &self.n, l, &is_new, &mut changing);
        self.changing = changing;
    }

    /// Follows what the next round gets in the place of `old` back to where it comes from.
    fn way(&self, l: InstId, new: Val, old: ValueId) -> Way {
        let b = self.b;
        let mut out = Way {
            new,
            is_passed: false,
            is_made: false,
            takes_more: false,
            given: List::new(),
        };
        // Each value comes with whether something is calculated with it on the way.
        let mut seen: Set<(Val, bool)> = Set::new();
        let mut open: List<(Val, bool)> = List::from([(new, false)]);
        while let Some((v, is_made)) = open.pop() {
            let Some(value) = v.as_value() else { continue };
            if value == old {
                out.is_passed = true;
                out.is_made |= is_made;
                continue;
            }
            if !seen.insert((v, is_made)) {
                continue;
            }
            if seen.len() > FOLLOWED {
                // The loop gets the condition, because nothing is known.
                (out.is_passed, out.is_made, out.takes_more) = (false, false, true);
                break;
            }
            if !self.n.makes(l, v) {
                out.given.push(v);
                continue;
            }
            if let Some(&(i, region, k)) = self.owners.get(&value) {
                out.takes_more |= i == l && region == 0;
                let op = if region == 0 { Op::Next } else { Op::Continue };
                self.brought(i, op, k, is_made, &mut open);
                if region == 0 && i != l {
                    open.push((b.args(i)[k], is_made));
                }
                continue;
            }
            let Some(d) = self.defs[value] else { continue };
            let (inst, args) = (&b.insts[d], b.args(d));
            if inst.op.has_regions() {
                let k = inst.results.iter().position(|r| r == value);
                self.brought(d, Op::Break, k.unwrap_or(0), is_made, &mut open);
                continue;
            }
            // What changes although its operands do not is something else as well.
            let is_same = |&a: &Val| self.is_same(l, a);
            out.takes_more |= self.changing[value] != 0 && args.iter().all(is_same);
            if args.iter().all(|a| a.is_const()) {
                out.given.push(v);
            }
            for (k, &a) in args.iter().enumerate() {
                let is_moved = match inst.op {
                    Op::Select => k > 0,
                    Op::Make | Op::Splat | Op::Swizzle | Op::Elem | Op::Field => true,
                    Op::WithElem | Op::WithField | Op::WithSwizzle => true,
                    Op::Cast | Op::BitCast => true,
                    _ => false,
                };
                open.push((a, is_made || !is_moved));
            }
        }
        out
    }

    /// What the jumps of one kind bring to a construct, and what decides which of them is taken.
    fn brought(&self, of: InstId, op: Op, k: usize, is_made: bool, open: &mut List<(Val, bool)>) {
        let from = self.n.jumps_of(self.b, of, op);
        let is_exit = op == Op::Break && self.b.insts[of].op == Op::Loop;
        for &j in &from {
            let given = self.b.args(j)[k];
            match given.as_value().and_then(|v| self.owners.get(&v)) {
                // The compiler may know that the loop runs at least once, and then this is what its last round has made.
                Some(&(i, 0, k)) if is_exit && i == of => {
                    self.brought(of, Op::Next, k, is_made, open);
                }
                _ => open.push((given, is_made)),
            }
            if is_exit || from.len() > 1 {
                let conditions = self.n.conditions(self.b, j, Some(of));
                open.extend(conditions.map(|v| (v, true)));
            }
        }
    }

    /// Whether each thread has to run an instruction itself. The compiler leaves all loops around it alone.
    fn is_own(&self, i: InstId) -> bool {
        let inst = &self.b.insts[i];
        match inst.op {
            Op::Atomic | Op::TexAtomic | Op::Barrier | Op::MemoryBarrier => true,
            // Without a use the compiler leaves them out.
            Op::TexSample | Op::TexGather | Op::TexLoad | Op::Wave => {
                inst.results.iter().any(|v| self.uses[v] > 0)
            }
            Op::Call => self.callees[FuncId(inst.data)].is_own,
            _ => false,
        }
    }

    /// Whether an instruction writes to another place in each round of a loop, which the compiler leaves alone then.
    ///
    /// It does not when the instruction is in a loop of its own inside of this one.
    fn stores_along(&self, l: InstId, i: InstId) -> bool {
        let Some((place, _)) = stored(self.b, i) else {
            return false;
        };
        let to = place[0].as_value().map(|v| self.b.values[v]);
        let is_seen = match to.map(|ty| self.t.types.get(ty)) {
            // Nobody may ever read what goes to the memory of a group.
            Some(Type::Ptr { space, .. }) => matches!(space, Space::Storage | Space::Device),
            _ => true,
        };
        let mut around = self.n.parent[i];
        while let Some(at) = around.filter(|&at| self.b.insts[at].op != Op::Loop) {
            around = self.n.parent[at];
        }
        is_seen && around == Some(l) && !place.iter().all(|&v| self.is_same(l, v))
    }

    /// Whether the integer of the next round is the one of this round and a sum of products of others.
    fn adds_up(&self, l: InstId, new: Val, old: ValueId) -> bool {
        // DXC takes vectors apart before, and does the same with small integers.
        let is_whole = |v: ValueId| match self.t.types.get(self.b.values[v]) {
            Type::Scalar(s) => s.is_int() && (self.is_d3d || s.bits() >= 32),
            Type::Vector(s, _) => s.is_int() && self.is_d3d,
            _ => false,
        };
        // Each value comes with whether it is a factor.
        let mut open: List<(Val, bool)> = List::from([(new, false)]);
        for _ in 0..STEPS {
            let Some((v, is_factor)) = open.pop() else {
                return is_whole(old);
            };
            if v.as_value() == Some(old) && is_factor {
                return false;
            }
            // What another round hands on is a sum as well, or that one says no.
            let made = v.as_value().filter(|_| !self.is_same(l, v));
            let Some(d) = made.and_then(|v| self.defs[v]) else {
                continue;
            };
            if !made.is_some_and(is_whole) {
                return false;
            }
            for (k, &a) in self.b.args(d).iter().enumerate() {
                let is_factor = match self.b.insts[d].op {
                    Op::Add | Op::Sub | Op::Neg | Op::Cast => is_factor,
                    Op::Mad if k == 2 => is_factor,
                    Op::Mul | Op::Mad => true,
                    Op::Shl if self.is_d3d => true,
                    Op::Make | Op::Splat | Op::Swizzle if self.is_d3d => is_factor,
                    _ => return false,
                };
                open.push((a, is_factor));
            }
        }
        false
    }

    /// Whether an instruction only adds up, multiplies or moves integers where no other thread can reach them.
    ///
    /// The compilers put variables and functions out of the way first. Here nobody follows what a variable holds, so a loop of such instructions counts as a sum.
    fn adds(&self, i: InstId) -> bool {
        let inst = &self.b.insts[i];
        let is_fine = match inst.op {
            Op::Load | Op::Store | Op::StoreSwizzle => self.is_in_thread(self.b.args(i)[0]),
            Op::Call => self.callees[FuncId(inst.data)].adds,
            Op::Add | Op::Sub | Op::Neg | Op::Mul | Op::Mad | Op::Shl | Op::Cast => true,
            Op::Make | Op::Splat | Op::Swizzle | Op::Elem | Op::Field => true,
            Op::Eq | Op::Ne | Op::Lt | Op::Le | Op::Gt | Op::Ge => true,
            Op::Not | Op::And | Op::Or | Op::Var | Op::ElemPtr | Op::FieldPtr => true,
            op => op.effect() == Effect::Control,
        };
        let is_float = |v: ValueId| {
            let s = self.t.types.get(self.b.values[v]).scalar();
            s.is_some_and(|s| s.is_float())
        };
        is_fine && !inst.results.iter().any(is_float)
    }
    /// Whether an address leads to a variable that each thread has for itself.
    fn is_in_thread(&self, to: Val) -> bool {
        let space = match to.operand::<ConstId>() {
            Operand::Value(v) => match self.t.types.get(self.b.values[v]) {
                Type::Ptr { space, .. } => space,
                _ => return false,
            },
            Operand::Const(c) => match self.t.consts.get(c) {
                Const::Global(g) => self.t.globals[*g].space,
                _ => return false,
            },
        };
        matches!(space, Space::Local | Space::Private)
    }

    /// The integer that was given another sign.
    fn uncast(&self, v: Val) -> Val {
        let def = v.as_value().and_then(|v| self.defs[v]);
        let Some(d) = def.filter(|&d| self.b.insts[d].op == Op::Cast) else {
            return v;
        };
        let from = self.b.args(d)[0];
        let bits = |v: Val| {
            let s = self.t.types.get(self.b.values[v.as_value()?]).scalar()?;
            s.is_int().then(|| s.bits())
        };
        match bits(v).is_some() && bits(v) == bits(from) {
            true => from,
            false => v,
        }
    }

    /// Whether the compiler writes out all rounds of a loop, which has this `if`. Then no loop is left.
    ///
    /// The `if` has to be the only way out, and nothing but its condition may come before it. Other loops are wrong now and then, however short they are.
    fn is_written_out(&mut self, l: InstId, exit: (InstId, bool), news: &[(ValueId, Val)]) -> bool {
        let b = self.b;
        let returns = self.n.returns.iter().filter(|r| self.n.contains(l, **r));
        let ways = self.n.jumps_of(b, l, Op::Break).len() + returns.count();
        if ways != 1 || self.n.parent[exit.0] != Some(l) {
            return false;
        }
        let all = self.n.within(l);
        let (first, rest) = all.split_at(all.iter().position(|&i| i == exit.0).unwrap_or(0));
        let mut made: Set<ValueId> = Set::new();
        for &i in first {
            if b.insts[i].op.effect() != Effect::Pure {
                return false;
            }
            for v in b.insts[i].results.iter() {
                made.insert(v);
            }
        }
        let is_made = |v: &Val| v.as_value().is_some_and(|v| made.contains(&v));
        if rest[1..].iter().any(|&i| b.args(i).iter().any(is_made)) {
            return false;
        }
        let size = self.size(self.n.within(l), Some(l));
        let rounds = self.rounds(l, exit, news, WRITTEN_OUT / size.max(1));
        if let Some(n) = rounds {
            self.costs.insert(l, size.saturating_mul(n));
        }
        rounds.is_some()
    }
    /// How many instructions run when these do, which are all in a loop or in the function.
    fn size(&self, all: &[InstId], l: Option<InstId>) -> u32 {
        let mut size = 0u32;
        let mut inner = 0;
        for &i in all {
            // What is in a loop counts with the loop, which comes before it.
            if inner > 0 {
                inner -= 1;
                continue;
            }
            let inst = &self.b.insts[i];
            size = size.saturating_add(match inst.op {
                Op::Loop if Some(i) != l => {
                    inner = self.n.within(i).len();
                    self.costs.get(&i).copied().unwrap_or(u32::MAX)
                }
                Op::Call => self.callees[FuncId(inst.data)].size,
                op => {
                    let given = self.b.args(i).iter().filter_map(|a| a.as_value());
                    let (mut most, mut is_float) = (1, false);
                    for v in given.chain(inst.results.iter()) {
                        let ty = self.b.values[v];
                        most = most.max(numbers(self.t, ty));
                        let s = self.t.types.get(ty).scalar();
                        is_float |= s.is_some_and(|s| s.is_float());
                    }
                    most.saturating_mul(cost(op, is_float))
                }
            });
        }
        size
    }
    /// What the callers have to know about this function. All loops have been looked at.
    fn callee(&self) -> Callee {
        let b = self.b;
        let mut out = Callee {
            size: self.size(&self.n.walk, None),
            is_own: self.n.walk.iter().any(|&i| self.is_own(i)),
            adds: self.n.walk.iter().all(|&i| self.adds(i)),
            ..Callee::default()
        };
        let write = |out: &mut Callee, to: Val| {
            let root = self.root(to);
            match b.params().iter().position(|p| Val::value(p) == root) {
                Some(k) if !out.through.contains(&k) => out.through.push(k),
                Some(_) => {}
                None => {
                    let def = root.as_value().and_then(|v| self.defs[v]);
                    out.writes |= !def.is_some_and(|d| b.insts[d].op == Op::Var);
                }
            }
        };
        for &i in &self.n.walk {
            let args = b.args(i);
            out.reads |= b.insts[i].op.effect() == Effect::Reads;
            match b.insts[i].op {
                Op::Store | Op::StoreSwizzle | Op::ByteStore => write(&mut out, args[0]),
                Op::Call => {
                    let callee = &self.callees[FuncId(b.insts[i].data)];
                    out.reads |= callee.reads;
                    out.writes |= callee.writes;
                    for &k in &callee.through {
                        write(&mut out, args[k]);
                    }
                }
                _ => {}
            }
        }
        out
    }
    /// The address that others lead away from, or that of the buffer or the texture.
    fn root(&self, mut v: Val) -> Val {
        while let Some(d) = v.as_value().and_then(|v| self.defs[v]) {
            let from = self.b.args(d).first().copied();
            match (self.b.insts[d].op, from) {
                (Op::ElemPtr | Op::FieldPtr | Op::BufPtr, Some(from)) => v = from,
                (Op::Load, Some(from)) if self.is_handle(v) => v = from,
                _ => break,
            }
        }
        v
    }
    /// Whether a value is a buffer or a texture itself.
    fn is_handle(&self, v: Val) -> bool {
        let ty = v.as_value().map(|v| self.t.types.get(self.b.values[v]));
        ty.is_some_and(|t| t.is_resource())
    }

    /// How many rounds a loop has when only this `if` ends it, unless there are more than `most`.
    fn rounds(
        &mut self,
        l: InstId,
        (exit, on_true): (InstId, bool),
        news: &[(ValueId, Val)],
        most: u32,
    ) -> Option<u32> {
        let condition = self.b.args(exit)[0];
        let mut now = starts(news, self.b.args(l));
        for round in 0..=most {
            let is_true = self.known(l, condition, &mut now, STEPS)?;
            if (Facts::<Mono>::number(self.t, is_true)? != 0) == on_true {
                return Some(round + 1);
            }
            let mut next = Map::new();
            for &(p, v) in news {
                if let Some(v) = self.known(l, v, &mut now, STEPS) {
                    next.insert(p, v);
                }
            }
            now = next;
        }
        None
    }
    /// What a value is in the round in which these are known. Notes what it finds out, so that nothing is asked for twice.
    fn known(
        &mut self,
        l: InstId,
        v: Val,
        now: &mut Map<ValueId, Val>,
        left: usize,
    ) -> Option<Val> {
        let Some(value) = v.as_value() else {
            return Some(v);
        };
        if let Some(&v) = now.get(&value) {
            return Some(v);
        }
        let d = self.defs[value].filter(|_| self.n.makes(l, v) && left > 0)?;
        let i = &self.b.insts[d];
        if i.op.effect() != Effect::Pure {
            return None;
        }
        let mut args = List::new();
        for &a in self.b.args(d) {
            args.push(self.known(l, a, now, left - 1)?);
        }
        let v = Facts::<Mono>::fold(self.t, i.op, i.data, &args, self.b.values[value])?;
        now.insert(value, v);
        Some(v)
    }
}

/// The place to which an instruction writes, and what it writes there.
fn stored(b: &Body<Mono>, i: InstId) -> Option<(&[Val], Val)> {
    let args = b.args(i);
    let count = match b.insts[i].op {
        Op::Store | Op::StoreSwizzle => 1,
        Op::ByteStore => 2,
        Op::TexStore => args.len() - 1,
        _ => return None,
    };
    Some((&args[..count], args[count]))
}

/// How many numbers a value consists of.
fn numbers(t: &Tables<'_>, ty: TypeId) -> u32 {
    match t.types.get(ty) {
        Type::Vector(_, n) => n as u32,
        Type::Matrix { rows, cols, .. } => rows as u32 * cols as u32,
        Type::Array { elem, len, .. } => numbers(t, elem).saturating_mul(len),
        Type::Struct(s) => {
            let all = t.structs[s].fields.iter().map(|f| numbers(t, f.ty));
            all.fold(1, u32::saturating_add)
        }
        _ => 1,
    }
}

/// What the compiler counts for an instruction on one number when it decides whether to write a loop out, or more.
fn cost(op: Op, is_float: bool) -> u32 {
    match op {
        Op::Neg | Op::Add | Op::Sub | Op::Mul | Op::Mad | Op::Fma | Op::Dot | Op::Abs => 1,
        Op::BitNot | Op::BitAnd | Op::BitOr | Op::BitXor | Op::Shl | Op::Shr => 1,
        Op::Not | Op::And | Op::Or | Op::Any | Op::All | Op::Select | Op::Min | Op::Max => 1,
        Op::Eq | Op::Ne | Op::Lt | Op::Le | Op::Gt | Op::Ge | Op::Cast | Op::BitCast => 1,
        Op::Make | Op::Splat | Op::Field | Op::Elem | Op::Swizzle => 1,
        Op::WithField | Op::WithElem | Op::WithSwizzle | Op::Transpose => 1,
        Op::Floor | Op::Ceil | Op::Round | Op::Trunc | Op::Sqrt | Op::RSqrt => 1,
        Op::FieldPtr | Op::ElemPtr | Op::BufPtr | Op::Var => 1,
        op if op.effect() == Effect::Control => 1,
        Op::Rem if is_float => 64,
        Op::Div | Op::Rem | Op::Rcp | Op::Lerp | Op::Clamp | Op::Saturate | Op::MatMul => 4,
        _ => 20,
    }
}

/// What is known in the first round about what a loop hands on.
fn starts(news: &[(ValueId, Val)], given: &[Val]) -> Map<ValueId, Val> {
    let all = news.iter().zip(given).filter(|(_, v)| v.is_const());
    all.map(|(&(p, _), &v)| (p, v)).collect()
}

/// Where a function finds a number that is another one for each thread.
#[derive(Clone, Copy)]
enum Place {
    Param(usize),
    Field(usize, u32),
    Global(GlobalId),
}

/// What is another one for each thread of a stage that Metal has, on every device.
fn number_of(stage: Stage) -> Option<System> {
    match stage {
        Stage::Compute | Stage::Mesh | Stage::Amplification => Some(System::DispatchThreadId),
        Stage::Vertex => Some(System::VulkanVertexId),
        Stage::Fragment => Some(System::Position),
        Stage::Hull | Stage::Domain => Some(System::PrimitiveId),
        _ => None,
    }
}

/// Puts the conditions into the loops, and hands them to the functions that need one.
fn add(m: &mut Module<Mono>, platform: &Platform, names: &mut Names, wanted: &Wanted) {
    let mut starts: List<(EntryId, FuncId, System)> = List::new();
    let takes_number = platform.lang != Lang::Hlsl;
    for (id, e) in m.entries.iter().filter(|_| takes_number) {
        for f in [Some(e.func), e.setup.patch].into_iter().flatten() {
            starts.extend(number_of(e.stage).map(|s| (id, f, s)));
        }
    }
    let mut places: Map<FuncId, Place> = Map::new();
    for (id, f, s) in starts {
        if wanted.changes.contains(&f) {
            places.insert(f, place_of(m, platform, names, id, f, s));
        }
    }
    let never = names.add("never");
    let (mut t, funcs) = split(m);
    for &f in &wanted.changes {
        let count = funcs[f].body.params().len();
        let mut added = None;
        if let Some(p) = funcs[f].params.get(count) {
            let s = p.io.and_then(|io| io.system);
            added = Some(type_of(t.types, platform, s));
        } else if wanted.takes[f] {
            added = Some(t.types.scalar(Scalar::Bool));
            funcs[f].params.push(Param {
                name: never,
                ..Param::default()
            });
        }
        let old = &funcs[f].body;
        let mut types: List<TypeId> = old.params().iter().map(|v| old.values[v]).collect();
        types.extend(added);
        let mut c = Copier::new(old, Builder::new(&types));
        for (k, v) in old.params().iter().enumerate() {
            let new = c.out.param(k);
            c.map(v, new);
        }
        let condition = match places.get(&f) {
            Some(&place) => {
                let v = number(&mut t, &mut c, place);
                Some(condition(&mut t, &mut c, v, never))
            }
            None => wanted.takes[f].then(|| c.out.param(count)),
        };
        let mut edit = Add {
            t: &mut t,
            condition,
            exits: &wanted.exits[f],
            takes: &wanted.takes,
            name: never,
        };
        c.region_insts(old.root, &mut edit);
        let new = c.out.finish();
        funcs[f].body = new;
    }
}

fn type_of(types: &mut Types, platform: &Platform, s: Option<System>) -> TypeId {
    let ty = s.and_then(|s| systems::system_type(platform, s));
    types.add(ty.unwrap_or(Type::Scalar(Scalar::U32)))
}

/// Finds the number of the thread among what an entry point takes, or has it take the number as well.
fn place_of(
    m: &mut Module<Mono>,
    platform: &Platform,
    names: &mut Names,
    id: EntryId,
    f: FuncId,
    s: System,
) -> Place {
    let is_it = |io: &Option<Io>| io.is_some_and(|io| io.system == Some(s));
    let io = entry::system_io(names, s);
    if platform.lang.is_khronos() {
        let is_own = |g: &Global| g.entry.is_none_or(|e| e == id);
        let is_it = |g: &Global| g.kind == GlobalKind::Input && is_it(&g.io) && is_own(g);
        if let Some((g, _)) = m.globals.iter().find(|(_, g)| is_it(g)) {
            return Place::Global(g);
        }
        let ty = type_of(&mut m.types, platform, Some(s));
        let g = entry::variable(names.add(s.name()), ty, GlobalKind::Input, Some(io));
        return Place::Global(m.globals.push(Global {
            entry: Some(id),
            ..g
        }));
    }
    let func = &m.funcs[f];
    for (k, (p, v)) in func
        .params
        .iter()
        .zip(func.body.params().iter())
        .enumerate()
    {
        if is_it(&p.io) {
            return Place::Param(k);
        }
        if let Type::Struct(d) = m.types.get(func.body.values[v])
            && let Some(field) = m.structs[d].fields.iter().position(|x| is_it(&x.io))
        {
            return Place::Field(k, field as u32);
        }
    }
    let k = func.params.len();
    m.funcs[f].params.push(Param {
        name: names.add(s.name()),
        io: Some(io),
        ..Param::default()
    });
    Place::Param(k)
}

/// The number of the thread, or a vector that begins with it.
fn number(t: &mut Tables, c: &mut Copier<Mono, Mono>, place: Place) -> Val {
    match place {
        Place::Param(k) => c.out.param(k),
        Place::Field(k, field) => {
            let from = c.out.param(k);
            let ty = Facts::<Mono>::ty_of(t, &c.out, from);
            let Type::Struct(d) = t.types.get(ty) else {
                unreachable!("only a struct has fields")
            };
            let ty = t.structs[d].fields[field as usize].ty;
            reduce::val(t, &mut c.out, Op::Field, field, &[from], ty)
        }
        Place::Global(g) => {
            let ty = t.globals[g].ty;
            let ptr = Val::constant(t.consts.add(Const::Global(g)));
            c.out.val(Op::Load, 0, &[ptr], ty)
        }
    }
}

/// Whether a number and the next one are both odd. They never are, but neither Apple's compiler nor DXC sees that.
///
/// Apple's would see through a comparison of two numbers of the thread when a group has only one.
fn condition(t: &mut Tables, c: &mut Copier<Mono, Mono>, v: Val, name: Name) -> Val {
    let ty = Facts::<Mono>::ty_of(t, &c.out, v);
    let of = t.types.get(ty);
    let v = match of {
        Type::Vector(s, _) => {
            let one = t.types.scalar(s);
            reduce::val(t, &mut c.out, Op::Swizzle, Swizzle::new(&[0]).0, &[v], one)
        }
        _ => v,
    };
    let (uint, bool) = (t.types.scalar(Scalar::U32), t.types.scalar(Scalar::Bool));
    let v = match of.scalar() {
        Some(Scalar::U32) => v,
        _ => reduce::val(t, &mut c.out, Op::Cast, 0, &[v], uint),
    };
    let [zero, one] = [0, 1].map(|n| Facts::<Mono>::uint(t, n));
    let next = c.out.val(Op::Add, 0, &[v, one], uint);
    let both = c.out.val(Op::Mul, 0, &[v, next], uint);
    let odd = c.out.val(Op::BitAnd, 0, &[both, one], uint);
    let never = c.out.val(Op::Ne, 0, &[odd, zero], bool);
    c.out.name(never, name);
    never
}

struct Add<'a, 't> {
    t: &'a mut Tables<'t>,
    /// It is never true, and depends on the thread. The functions of some stages have none.
    condition: Option<Val>,
    exits: &'a Map<InstId, Exit>,
    /// The functions that take it.
    takes: &'a Table<FuncId, bool>,
    /// What a condition is called.
    name: Name,
}

impl Add<'_, '_> {
    /// What to ask for in addition where a loop is left.
    fn never(&mut self, c: &mut Copier<'_, Mono, Mono>, exit: Exit) -> Option<Val> {
        let Some(bound) = exit.bound else {
            return self.condition;
        };
        let v = c.val(bound, self);
        Some(condition(self.t, c, v, self.name))
    }
}

impl Edit<Mono, Mono> for Add<'_, '_> {
    fn ty(&mut self, ty: TypeId) -> TypeId {
        ty
    }
    fn constant(&mut self, c: ConstId) -> Val {
        Val::constant(c)
    }
    fn callee(&mut self, f: FuncId) -> FuncId {
        f
    }
    fn inst(&mut self, c: &mut Copier<'_, Mono, Mono>, id: InstId) -> bool {
        let i = c.src.insts[id];
        let results: List<TypeId> = i.results.iter().map(|v| c.src.values[v]).collect();
        let bool = self.t.types.scalar(Scalar::Bool);
        let new = if i.op == Op::Call && self.takes[FuncId(i.data)] {
            let mut args = c.vals(c.src.args(id), self);
            let no = || Val::constant(fold::constant(self.t, bool, &[0]));
            args.push(self.condition.unwrap_or_else(no));
            c.out.emit(Op::Call, i.data, &args, &results)
        } else if let Some(&exit) = self.exits.get(&id)
            && let Some(never) = self.never(c, exit)
        {
            let old = c.val(c.src.args(id)[0], self);
            // The side that leaves the loop comes first, so that the condition says when that happens.
            let (leaves, sides) = match exit.on_true {
                true => (old, [0, 1]),
                false => (
                    reduce::val(self.t, &mut c.out, Op::Not, 0, &[old], bool),
                    [1, 0],
                ),
            };
            // In the other order the compiler breaks off for some loops that add up what they count.
            let leaves = c.out.val(Op::Or, 0, &[never, leaves], bool);
            let new = c.out.begin(Op::If, i.data, &[leaves], 2, &results);
            c.map_target(id, new);
            for (k, from) in sides.into_iter().enumerate() {
                c.region_to(id, from, new, k, self);
            }
            c.out.end_unless_left(new);
            new
        } else {
            return false;
        };
        c.out.set_flags(new, i.flags);
        for (k, v) in i.results.iter().enumerate() {
            let new = c.out.result(new, k);
            c.map(v, new);
        }
        true
    }
}
