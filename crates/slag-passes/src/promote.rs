//! Turns variables into values.
//!
//! A variable whose address is only used to load and store becomes a value that changes along the way.
//! Where ways join, the value is a result of the construct or a parameter of the loop.
//!
//! Structs and short arrays that are used part by part become one variable for each part first.
//! What stays in memory is an array whose index is not known, and everything whose address goes elsewhere.

mod watch;

use crate::facts::{Facts, Shape};
use crate::reduce;
use slag_base::{List, Name, Range, Table, id};
use slag_ir::*;
use watch::Watched;

id!(NodeId, SlotId);

/// The longest array that is taken apart. Longer ones would make too many values.
const LONGEST: u32 = 16;

/// A variable or a part of one.
struct Node<T> {
    ty: T,
    shape: Shape<T>,
    kids: Range<NodeId>,
    /// The node that this is a part of, and which part.
    around: Option<(NodeId, u32)>,
    /// The address is needed, so this and everything in it stays in memory.
    pinned: bool,
    /// An element is read whose number is not known.
    indexed: bool,
    /// A part of a node that is not taken apart after all.
    dropped: bool,
    slot: Option<SlotId>,
}

impl<T> Node<T> {
    fn stays(&self) -> bool {
        self.pinned || self.dropped
    }
}

/// One step from a value to a part of it.
#[derive(Clone, Copy)]
enum Step {
    Field(u32),
    Index(Val),
}

/// What a pointer points to.
#[derive(Clone)]
enum Place {
    Node(NodeId),
    /// A part of a node that is not taken apart. The steps use operands of the old body.
    Inside(NodeId, List<Step>),
}

struct Analysis<T> {
    /// Never take arrays of resources apart.
    ///
    /// They cannot be in memory, so if one element is read by an unknown number, all have to be parts of one value.
    whole: bool,
    nodes: Table<NodeId, Node<T>>,
    /// The node of a pointer, or the innermost one that contains what it points to.
    place: Table<ValueId, Option<Place>>,
    slots: Table<SlotId, NodeId>,
    /// The parts that each construct may change and that exist outside it.
    changed: Table<InstId, List<SlotId>>,
    /// Some variable is shown by a debugger.
    is_shown: bool,
}

/// Promotes what it can. Returns whether anything changed.
pub fn promote<P: Phase, F: Facts<P>>(body: &mut Body<P>, facts: &mut F) -> bool {
    if !body.insts.as_slice().iter().any(|i| i.op == Op::Var) {
        return false;
    }
    let order = body.walk();
    let mut a = Analysis::new(body, facts, &order, false);
    if a.nodes
        .iter()
        .any(|(_, n)| n.indexed && !n.pinned && !n.kids.is_empty())
    {
        a = Analysis::new(body, facts, &order, true);
    }
    a.decide();
    if a.slots.is_empty() {
        return false;
    }
    a.find_changes(body, &order);
    let mut now = Table::new();
    now.resize(a.slots.len(), None);
    let mut names = Table::new();
    names.resize(a.slots.len(), Name::NONE);
    let new = Copier::run(
        body,
        &mut Promote {
            facts,
            a: &a,
            now,
            names,
            memory: {
                let mut t = Table::new();
                t.resize(a.nodes.len(), None);
                t
            },
            watched: Watched::new(if a.is_shown { a.nodes.len() } else { 0 }),
        },
    );
    *body = new;
    true
}

impl<T: Copy> Analysis<T> {
    fn new<P: Phase<Ty = T>, F: Facts<P>>(
        body: &Body<P>,
        facts: &mut F,
        order: &[InstId],
        whole: bool,
    ) -> Analysis<T> {
        let mut a = Analysis {
            whole,
            nodes: Table::new(),
            place: Table::new(),
            slots: Table::new(),
            changed: Table::new(),
            is_shown: false,
        };
        a.place.resize(body.values.len(), None);
        for &id in order {
            let i = &body.insts[id];
            let args = body.args(id);
            let result = i.results.first();
            let of = |a: &Self, v: Val| v.as_value().and_then(|v| a.place[v].clone());
            for (k, &v) in args.iter().enumerate() {
                let address = k == 0
                    && matches!(
                        i.op,
                        Op::Load | Op::Store | Op::StoreSwizzle | Op::FieldPtr | Op::ElemPtr
                    )
                    // Showing a variable must not decide where it is.
                    || i.op == Op::Tell;
                if !address && let Some(Place::Node(n) | Place::Inside(n, _)) = of(&a, v) {
                    a.nodes[n].pinned = true;
                    // A pointer to an element can go on to those beside it, so they have to stay beside it.
                    if matches!(i.op, Op::PtrCast | Op::PtrOffset)
                        && let Some((array, _)) = a.nodes[n].around
                        && matches!(a.nodes[array].shape, Shape::Array(..))
                    {
                        a.nodes[array].pinned = true;
                    }
                }
            }
            match i.op {
                Op::Var => {
                    let result = result.expect("a variable has an address");
                    let ty = facts.pointee(body.values[result]);
                    let n = a.node(facts, ty);
                    a.place[result] = Some(Place::Node(n));
                    if facts.has_place(ty) {
                        a.take_apart(facts, n);
                    }
                    a.is_shown |= i.flags & flags::SHOWN != 0;
                }
                Op::Tell => a.is_shown = true,
                Op::FieldPtr | Op::ElemPtr => {
                    let Some(from) = of(&a, args[0]) else {
                        continue;
                    };
                    let step = match i.op {
                        Op::FieldPtr => Step::Field(i.data),
                        _ => Step::Index(args[1]),
                    };
                    let place = a.step(facts, from, step);
                    a.place[result.expect("an address")] = Some(place);
                }
                Op::Store | Op::StoreSwizzle => {
                    // Writing one of several elements needs memory when nobody knows which.
                    if let Some(Place::Inside(n, steps)) = of(&a, args[0])
                        && a.nodes[n].indexed
                        && !steps.is_empty()
                    {
                        a.nodes[n].pinned = true;
                    }
                }
                _ => {}
            }
        }
        a
    }

    /// Makes all parts of a node that have a pointer to follow, so that it is a value of its own.
    fn take_apart<P: Phase<Ty = T>, F: Facts<P>>(&mut self, facts: &mut F, n: NodeId) {
        let mut open = List::from([n]);
        while let Some(n) = open.pop() {
            let node = &self.nodes[n];
            let is_short = !matches!(node.shape, Shape::Array(_, len) if len > LONGEST);
            if is_short && facts.has_place(node.ty) {
                open.extend(self.kids(facts, n).iter());
            }
        }
    }

    fn node<P: Phase<Ty = T>, F: Facts<P>>(&mut self, facts: &mut F, ty: T) -> NodeId {
        let shape = facts.shape(ty);
        self.nodes.push(Node {
            ty,
            shape,
            kids: Range::EMPTY,
            around: None,
            pinned: false,
            indexed: false,
            dropped: false,
            slot: None,
        })
    }

    /// The nodes for the parts of a node.
    fn kids<P: Phase<Ty = T>, F: Facts<P>>(&mut self, facts: &mut F, n: NodeId) -> Range<NodeId> {
        if !self.nodes[n].kids.is_empty() {
            return self.nodes[n].kids;
        }
        let tys: List<T> = match &self.nodes[n].shape {
            Shape::Struct(fields) => fields.clone(),
            Shape::Array(t, len) => (0..*len).map(|_| *t).collect(),
            _ => List::new(),
        };
        let start = self.nodes.len() as u32;
        for (k, &t) in tys.iter().enumerate() {
            let kid = self.node(facts, t);
            self.nodes[kid].around = Some((n, k as u32));
        }
        let kids = Range::new(start, start + tys.len() as u32);
        self.nodes[n].kids = kids;
        kids
    }

    fn step<P: Phase<Ty = T>, F: Facts<P>>(
        &mut self,
        facts: &mut F,
        from: Place,
        step: Step,
    ) -> Place {
        let n = match from {
            Place::Node(n) => n,
            Place::Inside(n, mut steps) => {
                // Rows of a matrix and elements of a longer value: the first step decided what is possible.
                if let Step::Index(i) = step
                    && facts.number(i).is_none()
                    && matches!(self.nodes[n].shape, Shape::Array(..))
                {
                    self.nodes[n].indexed = true;
                }
                steps.push(step);
                return Place::Inside(n, steps);
            }
        };
        let kid = match (step, &self.nodes[n].shape) {
            (Step::Field(k), _) => Some(k as u64),
            (Step::Index(i), Shape::Array(_, len)) => match facts.number(i) {
                Some(i)
                    if i < *len as u64
                        && *len <= LONGEST
                        && !(self.whole && facts.has_resource(self.nodes[n].ty)) =>
                {
                    Some(i)
                }
                known => {
                    let resource = facts.has_resource(self.nodes[n].ty);
                    let node = &mut self.nodes[n];
                    node.indexed |= known.is_none();
                    node.pinned |= !resource;
                    None
                }
            },
            (Step::Index(i), Shape::Matrix(..) | Shape::Coop(..)) => {
                self.nodes[n].pinned |= facts.number(i).is_none();
                None
            }
            (Step::Index(_), Shape::Vector(..)) => None,
            // Resources are found by the way to them, for which nobody has to know how many there are.
            (Step::Index(_), Shape::Open(_)) if facts.has_resource(self.nodes[n].ty) => {
                self.nodes[n].indexed = true;
                None
            }
            _ => {
                self.nodes[n].pinned = true;
                None
            }
        };
        match kid {
            Some(k) => Place::Node(self.kids(facts, n).at(k as usize)),
            None => Place::Inside(n, List::from([step])),
        }
    }

    /// Settles which nodes are values, which are memory and which are only the sum of their parts.
    fn decide(&mut self) {
        // Parents have smaller numbers than their parts.
        for n in self.nodes.ids() {
            let node = &mut self.nodes[n];
            if node.pinned || node.indexed || node.dropped {
                let dropped = node.pinned || node.dropped;
                for k in core::mem::take(&mut node.kids).iter() {
                    self.nodes[k].dropped = dropped;
                }
            }
            let node = &mut self.nodes[n];
            if node.kids.is_empty() && !node.pinned && !node.dropped {
                node.slot = Some(self.slots.push(n));
            }
        }
    }

    fn find_changes<P: Phase>(&mut self, body: &Body<P>, order: &[InstId]) {
        self.changed.resize(body.insts.len(), List::new());
        // The construct around each instruction, and the one around the variable of each slot.
        let mut parent: Table<InstId, Option<InstId>> = Table::new();
        parent.resize(body.insts.len(), None);
        let mut home: Table<SlotId, Option<InstId>> = Table::new();
        home.resize(self.slots.len(), None);
        // The last construct for which a slot was noted, so that it is noted once.
        for &id in order {
            let i = &body.insts[id];
            for r in i.regions.iter() {
                for &c in body.insts_of(r) {
                    parent[c] = Some(id);
                }
            }
            if i.op == Op::Var
                && let Some(Place::Node(n)) = &self.place[i.results.at(0)]
            {
                for s in self.slots_in(*n) {
                    home[s] = parent[id];
                }
            }
        }
        let mut noted: Table<SlotId, Option<InstId>> = Table::new();
        noted.resize(self.slots.len(), None);
        // Backwards, a construct comes after everything in it.
        // Stores have to be collected per construct first, because the constructs in it come between them.
        for &id in order.iter().rev() {
            let i = &body.insts[id];
            let mut slots = List::new();
            if matches!(i.op, Op::Store | Op::StoreSwizzle)
                && let Some(v) = body.args(id)[0].as_value()
                && let Some(Place::Node(n) | Place::Inside(n, _)) = &self.place[v]
            {
                slots = self.slots_in(*n);
            } else if i.op.has_regions() {
                let own = core::mem::take(&mut self.changed[id]);
                for s in own {
                    if noted[s] != Some(id) {
                        noted[s] = Some(id);
                        slots.push(s);
                    }
                }
                slots.sort_unstable();
                self.changed[id] = slots.clone();
            }
            if let Some(p) = parent[id] {
                for s in slots {
                    if home[s] != Some(p) {
                        self.changed[p].push(s);
                    }
                }
            }
        }
    }

    fn slots_in(&self, n: NodeId) -> List<SlotId> {
        let mut out = List::new();
        let mut open = List::from([n]);
        while let Some(n) = open.pop() {
            out.extend(self.nodes[n].slot);
            open.extend(self.nodes[n].kids.iter());
        }
        out
    }
}

struct Promote<'a, T, F> {
    facts: &'a mut F,
    a: &'a Analysis<T>,
    /// The value of each slot at this point of the copy.
    now: Table<SlotId, Option<Val>>,
    /// The addresses of the nodes that stay in memory.
    memory: Table<NodeId, Option<Val>>,
    /// The name of the variable of each slot.
    names: Table<SlotId, Name>,
    /// The variables that a debugger shows.
    watched: Watched,
}

impl<P: Phase, F: Facts<P>> Edit<P, P> for Promote<'_, P::Ty, F> {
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
        if i.op.has_regions() {
            if self.a.changed[id].is_empty() && !self.a.is_shown {
                return false;
            }
            self.construct(c, id);
            return true;
        }
        match i.op {
            Op::Break | Op::Continue | Op::Next => {
                let to = InstId(i.data);
                let changed = &self.a.changed[to];
                if changed.is_empty() {
                    return false;
                }
                let mut args = c.vals(c.src.args(id), self);
                args.extend(changed.iter().map(|s| self.current(*s)));
                let to = c.target(to);
                c.out.jump(i.op, to, &args);
                true
            }
            Op::Var => {
                let v = i.results.at(0);
                let Some(Place::Node(n)) = self.a.place[v] else {
                    return false;
                };
                self.declare(c, n, id);
                true
            }
            Op::Shown => {
                self.watched.note(i.results.at(0), &i);
                false
            }
            Op::Tell => self.follow(c, id),
            Op::FieldPtr | Op::ElemPtr => {
                let v = i.results.at(0);
                match &self.a.place[v] {
                    Some(Place::Node(n)) => {
                        if let Some(address) = self.memory[*n] {
                            c.map(v, address);
                        }
                        // Parts of memory nodes are reached by the instruction itself.
                        !self.in_memory(c, id)
                    }
                    Some(Place::Inside(n, _)) => !self.a.nodes[*n].stays(),
                    None => false,
                }
            }
            Op::Load => {
                let Some((n, steps)) = self.promoted(c, id) else {
                    return false;
                };
                let whole = self.gather(c, n);
                let new = self.read(c, whole, &steps);
                c.map(i.results.at(0), new);
                true
            }
            Op::Store => {
                let Some((n, steps)) = self.promoted(c, id) else {
                    return false;
                };
                let mut v = c.val(c.src.args(id)[1], self);
                if !steps.is_empty() {
                    let whole = self.gather(c, n);
                    v = self.write(c, whole, &steps, |_, _, _| v);
                }
                self.scatter(c, n, v);
                self.tell(c, n, v);
                true
            }
            Op::StoreSwizzle => {
                let Some((n, steps)) = self.promoted(c, id) else {
                    return false;
                };
                let v = c.val(c.src.args(id)[1], self);
                let whole = self.gather(c, n);
                let new = self.write(c, whole, &steps, |this, c, old| {
                    let ty = this.facts.ty_of(&c.out, old);
                    reduce::val(
                        this.facts,
                        &mut c.out,
                        Op::WithSwizzle,
                        i.data,
                        &[old, v],
                        ty,
                    )
                });
                self.scatter(c, n, new);
                self.tell(c, n, new);
                true
            }
            _ => false,
        }
    }
}

impl<T: Copy, F> Promote<'_, T, F> {
    fn current(&self, s: SlotId) -> Val {
        self.now[s].expect("a variable is declared before it is used")
    }

    /// Gives a value the name of the variable that holds it.
    fn name<P: Phase<Ty = T>>(&self, c: &mut Copier<'_, P, P>, s: SlotId, v: Val) {
        if v.as_value()
            .is_some_and(|v| !c.out.body().names.contains_key(&v))
        {
            c.out.name(v, self.names[s]);
        }
    }

    /// Whether the base of a pointer instruction is an address in the new body.
    fn in_memory<P: Phase<Ty = T>>(&self, c: &Copier<'_, P, P>, id: InstId) -> bool {
        let base = c.src.args(id)[0].as_value().expect("an address");
        match &self.a.place[base] {
            Some(Place::Node(n) | Place::Inside(n, _)) => self.a.nodes[*n].stays(),
            None => true,
        }
    }

    /// The node that a load or store concerns, when it is a value.
    fn promoted<P: Phase<Ty = T>>(
        &self,
        c: &Copier<'_, P, P>,
        id: InstId,
    ) -> Option<(NodeId, List<Step>)> {
        let ptr = c.src.args(id)[0].as_value()?;
        let (n, steps) = match self.a.place[ptr].clone()? {
            Place::Node(n) => (n, List::new()),
            Place::Inside(n, steps) => (n, steps),
        };
        (!self.a.nodes[n].stays()).then_some((n, steps))
    }

    /// Makes the variables that remain, and starts the values as undefined.
    fn declare<P: Phase<Ty = T>>(&mut self, c: &mut Copier<'_, P, P>, n: NodeId, id: InstId)
    where
        F: Facts<P>,
    {
        let old = c.src.insts[id];
        let name = old.data;
        // One that is memory as a whole is shown where it is.
        let is_apart = old.flags & flags::SHOWN != 0 && !self.a.nodes[n].pinned;
        let shown = is_apart.then(|| {
            let ty = self.a.nodes[n].ty;
            let shown = c.out.val(Op::Shown, name, &[], ty);
            self.watched
                .add(n, shown, (name, old.loc), List::new(), List::new());
            shown
        });
        let mut open = List::from([n]);
        while let Some(k) = open.pop() {
            let node = &self.a.nodes[k];
            if node.pinned {
                let ty = self.facts.local(node.ty);
                let var = c.out.emit(Op::Var, name, &[], &[ty]);
                let address = c.out.result(var, 0);
                self.memory[k] = Some(address);
                if k == n {
                    c.out.set_flags(var, old.flags);
                    c.map(old.results.at(0), address);
                } else if let Some(shown) = shown {
                    let way = self.way(n, k);
                    watch::emit(c, shown, address, &way);
                }
            } else if let Some(s) = node.slot {
                self.now[s] = Some(self.facts.undef(node.ty));
                self.names[s] = Name(name);
            }
            open.extend(node.kids.iter().rev());
        }
    }

    /// The value of a node, put together from its parts.
    fn gather<P: Phase<Ty = T>>(&mut self, c: &mut Copier<'_, P, P>, n: NodeId) -> Val
    where
        F: Facts<P>,
    {
        let node = &self.a.nodes[n];
        if let Some(s) = node.slot {
            return self.current(s);
        }
        if let Some(address) = self.memory[n] {
            return c.out.val(Op::Load, 0, &[address], node.ty);
        }
        let parts: List<Val> = node.kids.iter().map(|k| self.gather(c, k)).collect();
        if parts.iter().all(|p| self.facts.is_undef(*p)) {
            return self.facts.undef(node.ty);
        }
        reduce::val(self.facts, &mut c.out, Op::Make, 0, &parts, node.ty)
    }

    fn scatter<P: Phase<Ty = T>>(&mut self, c: &mut Copier<'_, P, P>, n: NodeId, v: Val)
    where
        F: Facts<P>,
    {
        let node = &self.a.nodes[n];
        if let Some(s) = node.slot {
            self.now[s] = Some(v);
            self.name(c, s, v);
            return;
        }
        if let Some(address) = self.memory[n] {
            c.out.emit(Op::Store, 0, &[address, v], &[]);
            return;
        }
        for (k, kid) in node.kids.iter().enumerate() {
            let step = match node.shape {
                Shape::Struct(_) => Step::Field(k as u32),
                _ => Step::Index(self.facts.uint(k as u32)),
            };
            let part = self.part(c, v, step);
            self.scatter(c, kid, part);
        }
    }

    /// Takes one step. The index is an operand of the new body.
    fn part<P: Phase<Ty = T>>(&mut self, c: &mut Copier<'_, P, P>, v: Val, step: Step) -> Val
    where
        F: Facts<P>,
    {
        let ty = self.facts.ty_of(&c.out, v);
        let shape = self.facts.shape(ty);
        let (op, data, args, ty) = match (step, shape) {
            (Step::Field(k), Shape::Struct(fields)) => {
                (Op::Field, k, List::from([v]), fields[k as usize])
            }
            (
                Step::Index(i),
                Shape::Array(t, _)
                | Shape::Open(t)
                | Shape::Vector(t, _)
                | Shape::Matrix(t, _)
                | Shape::Coop(t, _),
            ) => (Op::Elem, 0, List::from([v, i]), t),
            _ => unreachable!("the verifier has checked the steps of a pointer"),
        };
        reduce::val(self.facts, &mut c.out, op, data, &args, ty)
    }

    fn new_step<P: Phase<Ty = T>>(&mut self, c: &Copier<'_, P, P>, step: Step) -> Step
    where
        F: Facts<P>,
    {
        match step {
            Step::Index(i) => Step::Index(c.val(i, self)),
            s => s,
        }
    }

    fn read<P: Phase<Ty = T>>(
        &mut self,
        c: &mut Copier<'_, P, P>,
        mut v: Val,
        steps: &[Step],
    ) -> Val
    where
        F: Facts<P>,
    {
        for &s in steps {
            let s = self.new_step(c, s);
            v = self.part(c, v, s);
        }
        v
    }

    /// The value `whole` with the part at the end of the steps replaced.
    fn write<P: Phase<Ty = T>>(
        &mut self,
        c: &mut Copier<'_, P, P>,
        whole: Val,
        steps: &[Step],
        new: impl FnOnce(&mut Self, &mut Copier<'_, P, P>, Val) -> Val,
    ) -> Val
    where
        F: Facts<P>,
    {
        let mut levels: List<(Val, Step)> = List::new();
        let mut v = whole;
        for &s in steps {
            let s = self.new_step(c, s);
            levels.push((v, s));
            v = self.part(c, v, s);
        }
        let mut v = new(self, c, v);
        while let Some((outer, step)) = levels.pop() {
            let ty = self.facts.ty_of(&c.out, outer);
            v = match step {
                Step::Field(k) => {
                    let args = [outer, v];
                    reduce::val(self.facts, &mut c.out, Op::WithField, k, &args, ty)
                }
                Step::Index(i) => {
                    let args = [outer, i, v];
                    reduce::val(self.facts, &mut c.out, Op::WithElem, 0, &args, ty)
                }
            };
        }
        v
    }

    /// Copies a construct that changes slots: their values become results and loop parameters.
    fn construct<P: Phase<Ty = T>>(&mut self, c: &mut Copier<'_, P, P>, id: InstId)
    where
        F: Facts<P>,
    {
        let src = c.src;
        let i = src.insts[id];
        let changed = &self.a.changed[id];
        let extra: List<T> = changed
            .iter()
            .map(|s| {
                let v = self.current(*s);
                self.facts.ty_of(&c.out, v)
            })
            .collect();
        let before: List<Val> = changed.iter().map(|s| self.current(*s)).collect();
        let mut results: List<T> = i.results.iter().map(|v| src.values[v]).collect();
        results.extend_from_slice(&extra);
        let mut args = c.vals(src.args(id), self);
        let new = match i.op {
            Op::Switch => {
                let cases: List<(List<Val>, bool)> = src
                    .cases_of(id)
                    .iter()
                    .map(|k| (c.vals(src.args.slice(k.values), self), k.default))
                    .collect();
                let refs: List<(&[Val], bool)> = cases.iter().map(|(v, d)| (&v[..], *d)).collect();
                c.out.begin_switch(args[0], &refs, &results)
            }
            op => {
                if op == Op::Loop {
                    args.extend_from_slice(&before);
                }
                c.out.begin(op, i.data, &args, i.regions.len(), &results)
            }
        };
        c.out.set_flags(new, i.flags);
        c.map_target(id, new);
        for (k, r) in i.regions.iter().enumerate() {
            let params = src.regions[r].params;
            let mut tys: List<T> = params.iter().map(|v| src.values[v]).collect();
            if i.op == Op::Loop {
                tys.extend_from_slice(&extra);
            }
            let opened = c.out.open(new, k, &tys);
            self.watched.enter();
            for (o, n) in params.iter().zip(opened.iter()) {
                c.map(o, Val::value(n));
            }
            for (n, s) in changed.iter().enumerate() {
                let v = match i.op {
                    Op::Loop => Val::value(opened.at(params.len() + n)),
                    _ => before[n],
                };
                self.now[*s] = Some(v);
                self.name(c, *s, v);
                // A debugger may read a branch right after the other one, whose values hold no longer.
                if i.op == Op::Loop || k > 0 {
                    self.tell_again(c, self.a.slots[*s], v);
                }
            }
            c.region_insts(r, self);
            c.out.close();
            self.watched.leave();
        }
        let made = c.out.results(new);
        for (o, n) in i.results.iter().zip(made.iter()) {
            c.map(o, Val::value(n));
        }
        for (n, s) in changed.iter().enumerate() {
            let v = Val::value(made.at(i.results.len() + n));
            self.now[*s] = Some(v);
            self.name(c, *s, v);
            self.tell_again(c, self.a.slots[*s], v);
        }
    }
}
