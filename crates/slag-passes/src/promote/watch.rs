//! Tells a debugger which values the variables of the source have after they have lost their memory.
//!
//! Each change of a node is told for the variable that the node belongs to.
//! It is also told for the variables of functions that got the address of the node and now stand in the place of their calls.

use super::{Analysis, NodeId, Place, Promote, Step};
use crate::facts::Facts;
use slag_base::{List, Loc, Map, Span, Table};
use slag_ir::*;

/// The most variables that are followed in one place. Each store there is told once for each of them.
const MOST: usize = 16;

/// The name of a variable and the place of its declaration, which say which one it is.
/// The body of a function can be in the program several times, and its variables with it.
type Known = (u32, Loc);

/// A variable that lies in a node, or a part of one.
#[derive(Clone)]
struct Watch {
    /// The result of `shown` in the new body.
    shown: Val,
    known: Known,
    /// The way from the variable to the part of it that lies here.
    part: List<Val>,
    /// The way from the node to what the variable shows, in operands of the new body.
    steps: List<Step>,
    /// How many regions were open when it was told. What was made in a region is gone behind it.
    depth: u32,
}

pub(super) struct Watched {
    /// Nothing at all when no variable is shown.
    at: Table<NodeId, List<Watch>>,
    /// The nodes with a watch from a region that is still open, in the order of the watches.
    told: List<(NodeId, u32)>,
    depth: u32,
    /// The variables of the old body.
    known: Map<ValueId, Known>,
}

impl Watched {
    pub fn new(nodes: usize) -> Watched {
        let mut at = Table::new();
        at.resize(nodes, List::new());
        Watched {
            at,
            told: List::new(),
            depth: 0,
            known: Map::new(),
        }
    }
    /// Notes which variable a value of the old body stands for.
    pub fn note(&mut self, shown: ValueId, i: &Inst) {
        self.known.insert(shown, (i.data, i.loc));
    }
    pub fn add(&mut self, n: NodeId, shown: Val, known: Known, part: List<Val>, steps: List<Step>) {
        let here = &mut self.at[n];
        // The earlier call of the same function is over.
        let (name, loc) = known;
        let is_it = |(other, at): Known| other == name && Span::from(at).is_same(loc.into());
        here.retain(|w| !is_it(w.known) || w.part != part);
        if here.len() == MOST {
            // The first one is usually the variable to which the memory belongs.
            here.remove(1);
        }
        here.push(Watch {
            shown,
            known,
            part,
            steps,
            depth: self.depth,
        });
        self.told.push((n, self.depth));
    }
    /// Begins a region.
    pub fn enter(&mut self) {
        self.depth += 1;
    }
    /// Ends a region, and forgets the variables that were told in it.
    pub fn leave(&mut self) {
        self.depth -= 1;
        while let Some(&(n, _)) = self.told.last().filter(|(_, depth)| *depth > self.depth) {
            self.told.pop();
            self.at[n].retain(|w| w.depth <= self.depth);
        }
    }
}

/// Says that a variable, or the part of it at the end of a way, has a value or lies at an address.
pub(super) fn emit<P: Phase>(c: &mut Copier<'_, P, P>, shown: Val, v: Val, way: &[Val]) {
    let mut args = List::from([shown, v]);
    args.extend_from_slice(way);
    c.out.emit(Op::Tell, 0, &args, &[]);
}

impl<T: Copy, F> Promote<'_, T, F> {
    /// The way from a node to one inside of it.
    pub(super) fn way<P: Phase<Ty = T>>(&mut self, from: NodeId, to: NodeId) -> List<Val>
    where
        F: Facts<P>,
    {
        let mut way: List<Val> = List::new();
        let mut at = to;
        while at != from
            && let Some((around, k)) = self.a.nodes[at].around
        {
            way.push(self.facts.uint(k));
            at = around;
        }
        way.reverse();
        way
    }

    /// Tells what a node holds from now on.
    pub(super) fn tell<P: Phase<Ty = T>>(&mut self, c: &mut Copier<'_, P, P>, n: NodeId, v: Val)
    where
        F: Facts<P>,
    {
        if !self.a.is_shown {
            return;
        }
        if !self.a.is_value(n) {
            // What lies in memory has been told once and for all.
            for s in self.a.slots_in(n) {
                let v = self.current(s);
                self.tell(c, self.a.slots[s], v);
            }
            return;
        }
        if self.facts.is_undef(v) {
            return;
        }
        // The variables that this node is a part of.
        let mut around = Some(n);
        while let Some(at) = around {
            for w in self.watched.at[at].clone() {
                let v = self.read(c, v, &w.steps);
                let mut way = w.part;
                way.append(&mut self.way(at, n));
                emit(c, w.shown, v, &way);
            }
            around = self.a.nodes[at].around.map(|(n, _)| n);
        }
        // The variables that are a part of this node.
        let mut open: List<(NodeId, Val)> = List::from([(n, v)]);
        while let Some((at, v)) = open.pop() {
            if at != n {
                for w in self.watched.at[at].clone() {
                    let v = self.read(c, v, &w.steps);
                    emit(c, w.shown, v, &w.part);
                }
            }
            for (k, kid) in self.a.nodes[at].kids.iter().enumerate() {
                if self.is_watched_inside(kid) {
                    let step = self.step_to(at, k as u32);
                    let part = self.part(c, v, step);
                    open.push((kid, part));
                }
            }
        }
    }

    /// Tells it again where ways part or meet. That is no step of the program, so a debugger must not stop there.
    pub(super) fn tell_again<P: Phase<Ty = T>>(
        &mut self,
        c: &mut Copier<'_, P, P>,
        n: NodeId,
        v: Val,
    ) where
        F: Facts<P>,
    {
        let here = core::mem::replace(&mut c.out.loc, Loc::NONE);
        self.tell(c, n, v);
        c.out.loc = here;
    }

    /// Follows a variable whose place has become values. `false` when it still is memory.
    pub(super) fn follow<P: Phase<Ty = T>>(&mut self, c: &mut Copier<'_, P, P>, id: InstId) -> bool
    where
        F: Facts<P>,
    {
        let args = c.src.args(id);
        let place = args[1].as_value().and_then(|v| self.a.place[v].clone());
        let (n, steps) = match place {
            None => return false,
            Some(Place::Node(n)) => (n, List::new()),
            Some(Place::Inside(n, steps)) => (n, steps),
        };
        if self.a.nodes[n].stays() {
            return false;
        }
        let known = args[0].as_value().and_then(|v| self.watched.known.get(&v));
        let known = known.copied().unwrap_or_default();
        let shown = c.val(args[0], self);
        let part = c.vals(&args[2..], self);
        let steps: List<Step> = steps.iter().map(|&s| self.new_step(c, s)).collect();
        // What it is now, part by part, because some may be memory and others may have no value yet.
        let mut open = List::from([n]);
        while let Some(at) = open.pop() {
            let node = &self.a.nodes[at];
            open.extend(node.kids.iter().rev());
            let now = match node.slot {
                Some(s) => self.now[s].filter(|v| !self.facts.is_undef(*v)),
                None => self.memory[at],
            };
            if let Some(mut v) = now {
                v = self.read(c, v, &steps);
                let mut way = part.clone();
                way.append(&mut self.way(n, at));
                emit(c, shown, v, &way);
            }
        }
        self.watched.add(n, shown, known, part, steps);
        true
    }

    fn step_to<P: Phase<Ty = T>>(&mut self, n: NodeId, k: u32) -> Step
    where
        F: Facts<P>,
    {
        match self.a.nodes[n].shape {
            crate::facts::Shape::Struct(_) => Step::Field(k),
            _ => Step::Index(self.facts.uint(k)),
        }
    }

    /// Whether a variable is only this node or a part of it.
    fn is_watched_inside(&self, n: NodeId) -> bool {
        let mut open = List::from([n]);
        while let Some(n) = open.pop() {
            if !self.watched.at[n].is_empty() {
                return true;
            }
            open.extend(self.a.nodes[n].kids.iter());
        }
        false
    }
}

impl<T: Copy> Analysis<T> {
    /// Whether nothing of a node lies in memory.
    fn is_value(&self, n: NodeId) -> bool {
        let mut open = List::from([n]);
        while let Some(n) = open.pop() {
            if self.nodes[n].stays() {
                return false;
            }
            open.extend(self.nodes[n].kids.iter());
        }
        true
    }
}
