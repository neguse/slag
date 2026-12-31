//! Barriers that not all threads of a group reach.
//!
//! A barrier waits for every thread of the group.
//! When one goes another way, the others may wait for ever, or go on before the memory is in order, and each device does something else.
//! No compiler for Vulkan or Metal says a word about it, so this does.
//! Browsers refuse a shader for which they cannot tell that every thread arrives, and this tells where that is.

use crate::differing::{self, Between, Known};
use slag_base::{Code, Diag, Diags, List, Loc, Set, Severity, Span, Table, text};
use slag_ir::*;

const MISSED: Code = Code::own(515);

/// What waits for the other threads.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Wait {
    Barrier,
    /// A barrier that only orders the accesses to buffers. In WGSL it waits as well.
    Order,
    /// WGSL's way to read what is the same for a group.
    Load,
}

/// Warns about barriers in the shaders whose threads run in groups. `order` has callees first.
pub fn check(m: &mut Module<Mono>, order: &[FuncId], platform: &Platform, diags: &mut Diags) {
    let is_wgsl = platform.lang == Lang::Wgsl;
    let waits = |i: &Inst| match i.op {
        Op::Barrier => match Barrier::from_bits(i.data) {
            b if b.wave => None,
            b if b.sync => Some(Wait::Barrier),
            _ => is_wgsl.then_some(Wait::Order),
        },
        Op::UniformLoad => is_wgsl.then_some(Wait::Load),
        _ => None,
    };
    // What waits first in each function and in those that it calls, and where that is written.
    let mut first: Table<FuncId, Option<(Wait, Loc)>> = m.funcs.iter().map(|_| None).collect();
    for &f in order {
        let b = &m.funcs[f].body;
        let found = b.walk().into_iter().find_map(|id| match &b.insts[id] {
            i if i.op == Op::Call => first[FuncId(i.data)],
            i => waits(i).map(|w| (w, i.loc)),
        });
        first[f] = found;
    }
    let entries = m.entries.iter().filter(|(_, e)| e.stage.has_groups());
    let starts: List<FuncId> = entries.map(|(_, e)| e.func).collect();
    if starts.iter().all(|&f| first[f].is_none()) {
        return;
    }
    let (reached, _) = m.reached(starts.iter().copied());
    let known = differing::find(m, order, Between::Group);
    let doubtful = is_wgsl.then(|| differing::find(m, order, Between::Doubtful));
    // One decision can keep threads from several barriers.
    let mut told: Set<(FuncId, InstId)> = Set::new();
    for &f in order.iter().filter(|f| reached.contains(f)) {
        let b = &m.funcs[f].body;
        if first[f].is_none() {
            continue;
        }
        let sure = known[f].as_ref().map(|k| Ways::new(b, k, false));
        let doubtful = doubtful.as_ref().and_then(|all| all[f].as_ref());
        let doubtful = doubtful.map(|k| Ways::new(b, k, true));
        for id in b.walk() {
            let i = &b.insts[id];
            let (wait, inner) = match i.op {
                Op::Call => match first[FuncId(i.data)] {
                    Some((wait, at)) => (wait, Some(at)),
                    None => continue,
                },
                _ => match waits(i) {
                    Some(wait) => (wait, None),
                    None => continue,
                },
            };
            let is_sure = sure.as_ref().and_then(|w| w.part(id));
            let maybe = || doubtful.as_ref()?.part(id);
            if let Some(by) = is_sure.or_else(maybe).filter(|by| told.insert((f, *by))) {
                let at = |loc: Loc| match loc.is_unknown() {
                    true => m.funcs[f].span,
                    false => Span::at(loc, 1),
                };
                let place = (at(i.loc), at(b.insts[by].loc));
                diags.push(warning(wait, inner, place, is_sure.is_some()));
            }
        }
    }
}

/// What to say about something that waits at a place, or in the function that is called there, and about the decision that keeps threads from it.
fn warning(wait: Wait, inner: Option<Loc>, (at, by): (Span, Span), is_sure: bool) -> Diag {
    let name = match wait {
        Wait::Barrier | Wait::Order => "barrier",
        Wait::Load => "'workgroupUniformLoad'",
    };
    // A user of HLSL does not expect that such a barrier waits.
    let and = match wait {
        Wait::Order => "and in WGSL the others wait",
        _ => "and the others wait",
    };
    let what = match (inner, is_sure) {
        (None, true) => text!("not all threads of a group reach this {name}, {and} for them"),
        (Some(_), true) => {
            text!("not all threads of a group reach this call, {and} for them in it")
        }
        (None, false) => text!(
            "browsers refuse this {name}, because they cannot tell that all threads of a group reach it"
        ),
        (Some(_), false) => text!(
            "browsers refuse the {name} in this call, because they cannot tell that all threads of a group reach it"
        ),
    };
    let (part, help) = match is_sure {
        true => (
            "here the threads of a group go different ways",
            "move the barrier to a place that all of them reach, or decide with a value that the whole group has",
        ),
        false => (
            "by the rules of WGSL, the threads of a group can go different ways here",
            "decide with a value that all of them have, such as one that 'workgroupUniformLoad' reads from a 'groupshared' variable",
        ),
    };
    let mut d = Diag::new(Severity::Warning, MISSED, at, what).label(by, part);
    if let Some(inner) = inner.filter(|at| !at.is_unknown()) {
        d = d.note(Span::at(inner, 1), "this is what waits");
    }
    d.help(help)
}

/// The ways of the threads of a group through a function.
struct Ways<'a> {
    b: &'a Body<Mono>,
    known: &'a Known,
    /// Whether the rules of WGSL count, and not what really happens.
    is_wgsl: bool,
    /// The jumps that only some threads take, each with the decision that makes the difference.
    parting: List<(InstId, InstId)>,
}

impl<'a> Ways<'a> {
    fn new(b: &'a Body<Mono>, known: &'a Known, is_wgsl: bool) -> Self {
        let mut w = Ways {
            b,
            known,
            is_wgsl,
            parting: List::new(),
        };
        let n = &known.nest;
        for &j in n.walk.iter() {
            if matches!(b.insts[j].op, Op::Break | Op::Continue | Op::Return)
                && let Some(by) = n.around(j).find(|&by| w.decides(by) && !w.agree(by, j))
            {
                w.parting.push((j, by));
            }
        }
        w
    }

    fn decides(&self, id: InstId) -> bool {
        let i = &self.b.insts[id];
        matches!(i.op, Op::If | Op::Switch) && self.known.differs(self.b.args(id)[0])
    }

    /// Whether every way through a decision ends with the same jump, so that it makes no difference.
    ///
    /// WGSL has no such rule.
    fn agree(&self, by: InstId, jump: InstId) -> bool {
        let to = |j: InstId| (self.b.insts[j].op, self.b.insts[j].data);
        let n = &self.known.nest;
        let mut ends = n.within(by).iter().filter(|&&j| match self.b.insts[j].op {
            Op::Return => true,
            Op::Break | Op::Continue | Op::Next => {
                let target = InstId(self.b.insts[j].data);
                !n.contains(by, target)
            }
            _ => false,
        });
        !self.is_wgsl && ends.all(|&j| to(j) == to(jump))
    }

    /// What parts the threads of a group so that not all of them reach an instruction whenever one does, if there is such a thing.
    fn part(&self, at: InstId) -> Option<InstId> {
        let around = self.known.nest.around(at).find(|&by| self.decides(by));
        let parting = || self.parting.iter().find(|(j, _)| self.skips(*j, at));
        around.or_else(|| parting().map(|&(_, by)| by))
    }

    /// Whether a thread that takes a jump misses an instruction that it would have reached, now or in a later round of a loop.
    fn skips(&self, jump: InstId, at: InstId) -> bool {
        let (b, n) = (self.b, &self.known.nest);
        let i = &b.insts[jump];
        let target = (i.op != Op::Return).then_some(InstId(i.data));
        if target.is_some_and(|t| !n.contains(t, at)) {
            return false;
        }
        let is_loop = |id: InstId| b.insts[id].op == Op::Loop;
        let mut left = n.around(at).take_while(|&id| Some(id) != target);
        if left.any(|id| is_loop(id) && n.contains(id, jump)) {
            return true;
        }
        match (i.op, target) {
            (Op::Break, Some(t)) if is_loop(t) => true,
            // By the rules of WGSL, the ways of the threads part for the whole loop.
            (Op::Continue, _) if self.is_wgsl => true,
            // All of them come to the step.
            (Op::Continue, Some(t)) if n.region(b, t, at) == 1 => false,
            _ => self.comes_after(at, jump),
        }
    }

    /// Whether an instruction follows a jump, for a thread that does not take it.
    fn comes_after(&self, at: InstId, jump: InstId) -> bool {
        let (b, n) = (self.b, &self.known.nest);
        if !n.is_before(jump, at) {
            return false;
        }
        // The innermost construct that has both.
        let Some(both) = n.around(at).find(|&id| n.contains(id, jump)) else {
            return true;
        };
        let [from, to] = [jump, at].map(|id| n.region(b, both, id));
        let falls = |k: usize| {
            let r = b.insts[both].regions.at(k);
            b.insts_of(r).last().map(|&i| b.insts[i].op) == Some(Op::Fallthrough)
        };
        match b.insts[both].op {
            Op::Switch => (from..to).all(falls),
            Op::If => from == to,
            _ => true,
        }
    }
}
