//! Finds `static` resources that an entry point uses before anything has set them.
//!
//! No target has such variables, so what the program would read is not even some old value.
//! Every run of an entry point starts with its own ones, and therefore the way from there is all that has to be known.
//! That needs the whole program. What a module alone can tell about its variables has been checked before.

use crate::Expansion;
use slag_base::{Diag, List, Loc, Map, Set, Span, Table, Text, list, text};
use slag_ir::*;
use slag_lower::flow::{BlockId, Flow, in_order};
use slag_sema::{Kind, World};

/// Something that a function can set for others.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
enum Place {
    Global(GlobalId),
    /// What a parameter points to, by its number.
    Param(u32),
}

/// What a function does with a place that it does not own.
#[derive(Clone, Copy, Default, Debug)]
struct Use {
    /// Where it can read what was there before the function began.
    read: Option<Loc>,
    /// What needs the value that is read.
    needs: Loc,
    can_set: bool,
    always_sets: bool,
}

/// Which contents a place can have at some point.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
struct State {
    unset: bool,
    set: bool,
}

#[derive(Clone, Copy, Debug)]
struct Event {
    by: InstId,
    does: Use,
}

/// A read of a place that nothing may have set.
struct Read {
    by: InstId,
    /// Where the place is named, which can be in another function.
    at: Loc,
    needs: Loc,
    /// There are also ways on which something has set it.
    can_be_set: bool,
}

type Uses = Map<Place, Use>;

impl Expansion {
    /// Warns about each place in an entry point where such a variable is read or a function that reads it is called.
    pub(crate) fn check_unset(&mut self, w: &mut World) {
        let is_static = |g: &Global| g.kind == GlobalKind::Static && g.init.is_none();
        let m = &self.module;
        // One inside of a function gets its value when execution arrives there for the first time.
        // Those that nothing ever sets have been reported.
        let owned = self.globals.iter().filter(|(t, _)| match w.terms.get(**t) {
            Term::Ref { sym, .. } => {
                w.never_set.contains(&sym) || w.enclosing(sym, |k| k == Kind::Func).is_some()
            }
            _ => true,
        });
        let owned: Set<GlobalId> = owned.map(|(_, &g)| g).collect();
        let all = m.globals.iter();
        let meant = all.filter(|(id, g)| is_static(g) && !owned.contains(id));
        let meant: Set<GlobalId> = meant
            .filter(|(_, g)| m.has_resource(g.ty))
            .map(|(id, _)| id)
            .collect();
        if meant.is_empty() {
            return;
        }
        let mut told: Set<(Loc, GlobalId)> = Set::new();
        for root in m.roots() {
            let mut known: Map<FuncId, Uses> = Map::new();
            for f in self.callees_first(root) {
                let body = &m.funcs[f].body;
                let flow = Flow::new(body, |_, _| None);
                let mut uses = Uses::new();
                for (&place, events) in events_of(m, body, &meant, &known).iter() {
                    let (does, reads) = follow(body, &flow, events);
                    uses.insert(place, does);
                    let Place::Global(g) = place else { continue };
                    for r in reads.iter().filter(|_| f == root) {
                        let by = body.insts[r.by].loc;
                        if told.insert((by, g)) {
                            let name = Text::from(w.names.get(m.globals[g].name));
                            w.diags.push(message(&name, m.globals[g].span, by, r));
                        }
                    }
                }
                known.insert(f, uses);
            }
        }
    }
    /// The functions that one reaches, each after those that it calls.
    fn callees_first(&self, root: FuncId) -> List<FuncId> {
        let callees = |f: FuncId| -> List<FuncId> {
            let insts = self.module.funcs[f].body.insts.iter();
            let calls = insts.filter(|(_, i)| i.op.names_function());
            calls.map(|(_, i)| FuncId(i.data)).collect()
        };
        let mut seen = Set::from_iter([root]);
        let mut open = list![(root, callees(root))];
        let mut out = List::new();
        while let Some((f, left)) = open.last_mut() {
            match left.pop() {
                Some(next) if seen.insert(next) => open.push((next, callees(next))),
                Some(_) => {}
                None => {
                    out.push(*f);
                    open.pop();
                }
            }
        }
        out
    }
}

fn message(name: &str, declared: Span, by: Loc, r: &Read) -> Diag {
    let at = Span::at(by, 1);
    let d = match r.can_be_set {
        false => Diag::warning(
            41016,
            at,
            text!("'{name}' is used here before anything has set it"),
        ),
        true => Diag::warning(
            41035,
            at,
            text!("'{name}' may not have been set on every way that leads here"),
        ),
    };
    let d = match r.at == by {
        true if r.needs.is_unknown() => d,
        true => d.token(Span::at(r.needs, 1)),
        false => d.label(Span::at(r.at, 1), text!("this call needs '{name}' here")),
    };
    d.label(declared, "it is declared without a value")
        .help(text!(
            "set '{name}' before this place in every entry point that comes here"
        ))
}

/// What happens to each place in a function, in the order of the text.
fn events_of(
    m: &Module<Mono>,
    body: &Body<Mono>,
    meant: &Set<GlobalId>,
    known: &Map<FuncId, Uses>,
) -> Map<Place, List<Event>> {
    let look = Look {
        m,
        body,
        made_by: body.definitions(),
        meant,
    };
    let (copies, copying) = look.copies();
    let place_of = |v: Val| match look.root(v)? {
        Root::Place(p) => Some(p),
        Root::Var(v) => copies.get(&v).copied(),
    };
    let mut out: Map<Place, List<Event>> = Map::new();
    for &by in body.order.as_slice() {
        let i = &body.insts[by];
        let mut note = |place: Place, does: Use| {
            out.get_or_insert_with(place, List::new)
                .push(Event { by, does });
        };
        let args = body.args(by);
        let sets = Use {
            can_set: true,
            always_sets: true,
            ..Use::default()
        };
        let reads = Use {
            read: Some(i.loc),
            ..Use::default()
        };
        match i.op {
            // Only a step on the way to a place.
            Op::FieldPtr | Op::ElemPtr => {}
            _ if copying.contains(&by) => {}
            Op::Load => {
                if let Some(place) = place_of(args[0]) {
                    let v = body.result(by).map(Val::value);
                    let all = body.order.as_slice().iter();
                    let user = v.and_then(|v| all.clone().find(|&&i| body.args(i).contains(&v)));
                    let needs = user.map_or(i.loc, |&u| body.insts[u].loc);
                    note(place, Use { needs, ..reads });
                }
            }
            Op::Store | Op::StoreSwizzle => {
                if let Some(place) = place_of(args[0]) {
                    note(place, sets);
                }
            }
            Op::Call if known.contains_key(&FuncId(i.data)) => {
                let does = &known[&FuncId(i.data)];
                // The callee reads all arguments before it changes one.
                for (k, &v) in args.iter().enumerate() {
                    if let Some(place) = place_of(v) {
                        let does = does.get(&Place::Param(k as u32));
                        let does = does.copied().unwrap_or_default();
                        // `inout` takes the value along, whether the function needs it or not.
                        let read = match does.always_sets && does.read.is_none() {
                            true => None,
                            false => Some(i.loc),
                        };
                        note(place, Use { read, ..does });
                    }
                }
                for (&place, &does) in does.iter() {
                    if let Place::Global(_) = place {
                        note(place, does);
                    }
                }
            }
            // Whoever else gets the address can do anything with it.
            _ => {
                for &v in args {
                    if let Some(place) = place_of(v) {
                        note(place, sets);
                    }
                }
            }
        }
    }
    out
}

/// What an address leads into.
enum Root {
    Place(Place),
    /// A variable of the function.
    Var(ValueId),
}

struct Look<'a> {
    m: &'a Module<Mono>,
    body: &'a Body<Mono>,
    made_by: Table<ValueId, Option<InstId>>,
    meant: &'a Set<GlobalId>,
}

impl Look<'_> {
    fn root(&self, mut v: Val) -> Option<Root> {
        loop {
            if let Some(c) = v.as_const() {
                return match self.m.consts.get(c) {
                    Const::Global(g) if self.meant.contains(g) => {
                        Some(Root::Place(Place::Global(*g)))
                    }
                    _ => None,
                };
            }
            let id = v.as_value()?;
            if let Some(k) = self.body.params().iter().position(|p| p == id) {
                let is_address = matches!(self.m.types.get(self.body.values[id]), Type::Ptr { .. });
                return is_address.then_some(Root::Place(Place::Param(k as u32)));
            }
            let by = self.made_by[id]?;
            match self.body.insts[by].op {
                Op::FieldPtr | Op::ElemPtr => v = self.body.args(by)[0],
                Op::Var => return Some(Root::Var(id)),
                _ => return None,
            }
        }
    }
    /// Where a `store` puts something and where the `load` of that takes it from, with this `load`.
    fn moved(&self, store: InstId) -> Option<(Val, Val, InstId)> {
        if self.body.insts[store].op != Op::Store {
            return None;
        }
        let args = self.body.args(store);
        let load = self.made_by[args[1].as_value()?]?;
        let is_load = self.body.insts[load].op == Op::Load;
        is_load.then(|| (args[0], self.body.args(load)[0], load))
    }
    /// The variables that stand for a place during a call with `inout`, and the instructions that copy there and back.
    fn copies(&self) -> (Map<ValueId, Place>, Set<InstId>) {
        let mut there: List<(ValueId, Place, [InstId; 2])> = List::new();
        let mut copies = Map::new();
        let mut copying = Set::new();
        for &store in self.body.order.as_slice() {
            let Some((to, from, load)) = self.moved(store) else {
                continue;
            };
            match (self.root(to), self.root(from)) {
                (Some(Root::Var(v)), Some(Root::Place(p))) => there.push((v, p, [load, store])),
                (Some(Root::Place(p)), Some(Root::Var(v))) => {
                    if let Some((.., before)) = there.iter().rev().find(|t| (t.0, t.1) == (v, p)) {
                        copies.insert(v, p);
                        for &i in before.iter().chain(&[load, store]) {
                            copying.insert(i);
                        }
                    }
                }
                _ => {}
            }
        }
        (copies, copying)
    }
}

/// What a function does with one place, and its reads of a value that may not be there.
fn follow(body: &Body<Mono>, flow: &Flow, events: &[Event]) -> (Use, List<Read>) {
    let mut inside: Map<BlockId, List<Event>> = Map::new();
    for e in events {
        inside
            .get_or_insert_with(flow.block_of(e.by), List::new)
            .push(*e);
    }
    let pass = |b: BlockId, mut s: State, reads: &mut Option<List<Read>>| {
        for e in inside.get(&b).map_or(&[][..], |l| l) {
            if let (Some(at), true, Some(reads)) = (e.does.read, s.unset, reads.as_mut()) {
                reads.push(Read {
                    by: e.by,
                    at,
                    needs: e.does.needs,
                    can_be_set: s.set,
                });
            }
            s.set |= e.does.can_set;
            s.unset &= !e.does.always_sets;
        }
        s
    };
    let blocks = in_order(flow);
    let mut before: Map<BlockId, State> = Map::new();
    let start = State {
        unset: true,
        set: false,
    };
    before.insert(BlockId(0), start);
    // Each block can gain two facts at most, so this ends.
    let mut open: List<BlockId> = list![BlockId(0)];
    while let Some(b) = open.pop() {
        let after = pass(b, before[&b], &mut None);
        for way in flow.ways_from(b) {
            let old = before.get(&way.to).copied();
            let s = old.unwrap_or_default();
            let new = State {
                unset: s.unset || after.unset,
                set: s.set || after.set,
            };
            if old != Some(new) {
                before.insert(way.to, new);
                open.push(way.to);
            }
        }
    }
    let mut reads = Some(List::new());
    let mut does = Use {
        always_sets: true,
        ..Use::default()
    };
    for &b in blocks.iter() {
        let Some(&s) = before.get(&b) else { continue };
        let after = pass(b, s, &mut reads);
        does.can_set |= after.set;
        let last = flow.blocks[b]
            .iter()
            .last()
            .map(|o| body.insts[body.order[o]].op);
        let leaves = last == Some(Op::Return)
            || flow.ways_from(b).next().is_none() && last != Some(Op::Unreachable);
        if leaves {
            does.always_sets &= !after.unset;
        }
    }
    let reads = reads.unwrap_or_default();
    does.read = reads.first().map(|r| r.at);
    (does, reads)
}
