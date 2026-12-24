//! Looks for values that can differ between threads where the program promises that all threads have the same one.
//!
//! `dynamic_uniform` is that promise, and `asDynamicUniform` says that somebody knows it better than this check.
//! A value differs if it comes from something that differs, or if threads that took different ways have met since it was set.

use crate::Bodies;
use crate::body::{BORROWED, GenericFunc, callee_of, passes};
use crate::flow::{BlockId, Flow, Way, in_order};
use slag_base::{Diag, List, Loc, Map, Set, Shared, Table, Text, list, text};
use slag_ir::*;
use slag_sema::{Kind, Res, World};
use slag_syntax::Word;

/// How much of a value can differ between threads that run together.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default)]
enum Differs {
    #[default]
    No,
    /// Everything but the members that promise to be the same.
    Most,
    All,
}

/// What a variable has in it at some point.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Content {
    differs: Differs,
    from: Origin,
}

/// Two ways lead to the same value if it has the same origin on both.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Origin {
    Start,
    Constant(TermId),
    Value(ValueId),
    Change(InstId),
    /// Ways with different values have met there.
    Meeting(BlockId),
}

type State = Map<ValueId, Content>;

#[derive(Clone, Copy, Debug)]
enum Root {
    /// A variable of the function, or a parameter that is an address.
    Local(ValueId),
    Static(Sym),
    Other(Differs),
}

#[derive(Clone, Copy, Debug)]
struct Address {
    root: Root,
    /// It leads into a member that promises to be the same for all threads.
    is_promised: bool,
    is_part: bool,
    index: Differs,
}

/// What a caller has to know about a function, for arguments of which it is known whether they differ.
#[derive(Clone, Default, Debug)]
struct Summary {
    result: Differs,
    /// What the function leaves behind each parameter that is an address.
    outs: List<Differs>,
}

/// A function, and which of its arguments differ.
type Key = (Sym, List<Differs>);

struct Check<'a> {
    w: &'a mut World,
    bodies: &'a mut Bodies,
    known: Map<Key, Shared<Summary>>,
    /// The functions that wait for what they call.
    open: List<Sym>,
    /// What has to be known before the function that is looked at now can be finished.
    missing: List<Key>,
    /// The `static` variables that can differ. Which function runs first does not count for them.
    statics: Set<Sym>,
    has_grown: bool,
    /// The messages by their places. `None` as long as something can still grow.
    told: Option<List<(Loc, Diag)>>,
}

/// Warns about the promises that these shaders may break.
pub fn check_uniformity(w: &mut World, bodies: &mut Bodies, entries: &[TermId]) -> Res<()> {
    let mut check = Check {
        w,
        bodies,
        known: Map::new(),
        open: List::new(),
        missing: List::new(),
        statics: Set::new(),
        has_grown: false,
        told: None,
    };
    loop {
        check.has_grown = false;
        check.known = Map::new();
        for &e in entries {
            check.entry(callee_of(check.w, e))?;
        }
        if check.told.is_some() {
            break;
        }
        if !check.has_grown {
            check.told = Some(List::new());
        }
    }
    let mut told = check.told.unwrap_or_default();
    told.sort_by_key(|(at, _)| *at);
    told.into_iter().for_each(|(_, d)| w.diags.push(d));
    Ok(())
}

impl Check<'_> {
    fn entry(&mut self, s: Sym) -> Res<()> {
        let sig = self.w.sig(s)?;
        let params = self.w.sig_table[sig].params.clone();
        let ast = self.w.ast_of(s);
        let mut given = List::new();
        for p in &params {
            let is_uniform = p.decl.is_some_and(|d| ast.has(d, Word::Uniform));
            // What the host binds is the same for all threads.
            let is_same = is_uniform || self.w.is_opaque(p.ty);
            given.push(match is_same || p.pass == Pass::Out {
                true => Differs::No,
                false => Differs::Most,
            });
        }
        self.functions((s, given))
    }
    /// Finds out everything about a function and all that it calls.
    ///
    /// The list keeps the use of the stack the same, however long the chain of calls is.
    fn functions(&mut self, first: Key) -> Res<()> {
        let mut todo = list![first];
        while let Some(key) = todo.last().cloned() {
            let is_open = self.open.last() == Some(&key.0);
            if !is_open && self.known.contains_key(&key) {
                todo.pop();
                continue;
            }
            let Some(f) = self.bodies.get(self.w, key.0)? else {
                todo.pop();
                continue;
            };
            if !is_open {
                self.open.push(key.0);
            }
            let summary = Look::new(self, &f, &key.1).run()?;
            let missing = core::mem::take(&mut self.missing);
            if missing.is_empty() {
                self.known.insert(key, Shared::new(summary));
                self.open.pop();
                todo.pop();
            }
            todo.extend(missing);
        }
        Ok(())
    }
    /// What is known about a function until now. `None` for a function of which nothing can be known.
    fn summary(&mut self, s: Sym, given: List<Differs>) -> Res<Option<Shared<Summary>>> {
        // How often a function calls itself does not matter for what comes out of it.
        if self.open.contains(&s) || self.w.kind(s) == Kind::Global {
            return Ok(None);
        }
        let key = (s, given);
        if let Some(known) = self.known.get(&key) {
            return Ok(Some(known.clone()));
        }
        if self.bodies.get(self.w, s)?.is_none() {
            return Ok(None);
        }
        // Until it is known nothing differs, so that the arguments of other calls are not worse than they will be.
        let outs = key.1.iter().map(|_| Differs::No).collect();
        let result = Differs::No;
        if !self.missing.contains(&key) {
            self.missing.push(key);
        }
        Ok(Some(Shared::new(Summary { result, outs })))
    }
    fn tell(&mut self, code: u32, at: Loc, what: Text) {
        let at = self.w.sources.token(at);
        if let Some(told) = &mut self.told
            && !told.iter().any(|(old, _)| *old == at.start)
        {
            let help = "write 'asDynamicUniform(…)' around the value if you know that all threads have the same";
            told.push((at.start, Diag::warning(code, at, what).help(help)));
        }
    }
}

/// One function for certain arguments.
struct Look<'a, 'b, 'f> {
    c: &'a mut Check<'b>,
    f: &'f GenericFunc,
    flow: Flow,
    values: Table<ValueId, Differs>,
    addresses: Map<ValueId, Address>,
    /// The variables that functions change through their address. When that happens does not count for them.
    lent: Map<ValueId, Differs>,
    starts: Table<BlockId, Option<State>>,
    ends: Table<BlockId, Option<State>>,
    /// What each jump gives, by the value that receives it.
    gifts: Map<ValueId, List<(Val, BlockId)>>,
    out: Summary,
    has_changed: bool,
    tells: bool,
}

impl<'a, 'b, 'f> Look<'a, 'b, 'f> {
    fn new(c: &'a mut Check<'b>, f: &'f GenericFunc, given: &[Differs]) -> Look<'a, 'b, 'f> {
        let terms = &c.w.terms;
        let flow = Flow::new(&f.body, |_, v| terms.as_int(v.as_const()?));
        let mut values = Table::new();
        values.resize(f.body.values.len(), Differs::No);
        let (mut addresses, mut start) = (Map::new(), State::new());
        for ((v, p), &differs) in f.body.params().iter().zip(&f.params).zip(given) {
            if p.pass == Pass::In {
                values[v] = differs;
                continue;
            }
            addresses.insert(v, Address::whole(Root::Local(v)));
            let from = Origin::Start;
            start.insert(v, Content { differs, from });
        }
        let blocks = flow.blocks.len();
        let (mut starts, mut ends) = (Table::new(), Table::new());
        starts.resize(blocks, None);
        ends.resize(blocks, None);
        starts[BlockId(0)] = Some(start);
        Look {
            c,
            f,
            flow,
            values,
            addresses,
            lent: Map::new(),
            starts,
            ends,
            gifts: Map::new(),
            out: Summary {
                result: Differs::No,
                outs: f.params.iter().map(|_| Differs::No).collect(),
            },
            has_changed: true,
            tells: false,
        }
    }
    fn run(mut self) -> Res<Summary> {
        let order = in_order(&self.flow);
        while self.has_changed {
            self.has_changed = false;
            self.blocks(&order)?;
        }
        if self.c.missing.is_empty() {
            self.tells = true;
            self.blocks(&order)?;
        }
        Ok(self.out)
    }
    fn blocks(&mut self, order: &[BlockId]) -> Res<()> {
        for &b in order {
            self.c.w.meter.work(1);
            let mut state = self.met(b);
            let whole = self.flow.blocks[b];
            for o in whole.iter() {
                self.inst(self.f.body.order[o], b, &mut state)?;
            }
            let is_known = self.ends[b].as_ref().is_some_and(|old| {
                old.len() == state.len() && old.iter().all(|(v, c)| state.get(v) == Some(c))
            });
            self.has_changed |= !is_known;
            self.ends[b] = Some(state);
        }
        Ok(())
    }

    // Ways that meet.

    /// Whether threads that ran together can reach the end of a way at different times, or some of them never.
    fn parts(&self, way: &Way) -> bool {
        let around: Set<(InstId, usize)> = self.flow.sides_of(way.to).collect();
        self.flow.sides_of(way.from).any(|side| {
            let i = &self.f.body.insts[side.0];
            matches!(i.op, Op::If | Op::Switch)
                && !around.contains(&side)
                && self.value(self.f.body.args(side.0)[0]) != Differs::No
        })
    }
    /// The loop that a way leaves.
    fn left_loop(&self, way: &Way) -> Option<InstId> {
        let i = &self.f.body.insts[way.by];
        let to = InstId(i.data);
        (i.op == Op::Break && self.f.body.insts[to].op == Op::Loop).then_some(to)
    }
    /// What the variables have where a block starts.
    fn met(&mut self, b: BlockId) -> State {
        let old = self.starts[b].take().unwrap_or_default();
        if b == BlockId(0) {
            self.starts[b] = Some(old.clone());
            return old;
        }
        let ways: List<Way> = self.flow.ways_to(b).copied().collect();
        let mut new = State::new();
        let parts = ways.iter().any(|w| self.parts(w));
        let left = ways
            .iter()
            .find_map(|w| self.left_loop(w))
            .filter(|_| parts);
        let repeated = left.and_then(|l| self.flow.entry(l, 0));
        for way in &ways {
            let Some(end) = &self.ends[way.from] else {
                continue;
            };
            for (&v, &c) in end.iter() {
                let into = new.get_or_insert_with(v, || c);
                into.differs = into.differs.max(c.differs);
                if into.from != c.from {
                    into.from = Origin::Meeting(b);
                }
                let changes = repeated.is_some_and(|r| c.from == Origin::Meeting(r));
                if parts && (into.from == Origin::Meeting(b) || changes) {
                    into.differs = Differs::All;
                }
            }
        }
        // Nothing gets better in later rounds, so that they come to an end.
        for (v, c) in new.iter_mut() {
            let Some(before) = old.get(v) else {
                continue;
            };
            c.differs = c.differs.max(before.differs);
            if before.from == Origin::Meeting(b) {
                c.from = before.from;
            }
        }
        self.starts[b] = Some(new.clone());
        new
    }
    /// Follows the arguments of a jump to the values that they become.
    fn give(&mut self, id: InstId, from: BlockId, to: InstId, region: Option<usize>) {
        let f = self.f;
        let body = &f.body;
        let values: List<ValueId> = match region.and_then(|k| body.insts[to].regions.iter().nth(k))
        {
            Some(r) => body.regions[r].params.iter().collect(),
            None => body.insts[to].results.iter().collect(),
        };
        let block = match region {
            Some(k) => self.flow.entry(to, k),
            None => self.flow.after(to),
        };
        let Some(block) = block else {
            return;
        };
        let way = Way {
            from,
            to: block,
            by: id,
        };
        let parts = self.parts(&way);
        let is_left = parts && self.left_loop(&way).is_some();
        for (v, &a) in values.into_iter().zip(body.args(id)) {
            let gifts = self.gifts.get_or_insert_with(v, List::new);
            if !gifts.contains(&(a, from)) {
                gifts.push((a, from));
            }
            let is_one = gifts.iter().all(|&(other, _)| other == a);
            let differs = match is_left || parts && !is_one {
                true => Differs::All,
                false => self.value(a),
            };
            self.raise(v, differs);
        }
    }

    // Values and places.

    fn value(&self, v: Val) -> Differs {
        v.as_value().map_or(Differs::No, |v| self.values[v])
    }
    fn raise(&mut self, v: ValueId, differs: Differs) {
        if self.values[v] < differs {
            self.values[v] = differs;
            self.has_changed = true;
        }
    }
    fn address(&mut self, v: Val) -> Option<Address> {
        if let Some(v) = v.as_value() {
            return self.addresses.get(&v).copied();
        }
        let t = v.as_const()?;
        let Term::Ref { sym, .. } = self.c.w.terms.get(t) else {
            return None;
        };
        if self.c.w.kind(sym) != Kind::Global {
            return None;
        }
        let ast = self.c.w.ast_of(sym);
        let decl = self.c.w.syms[sym].decl;
        let is_received = ast.has(decl, Word::In) || ast.has(decl, Word::HitAttribute);
        Some(Address::whole(match () {
            _ if is_received => Root::Other(Differs::Most),
            _ if ast.has(decl, Word::Static) => Root::Static(sym),
            _ => Root::Other(Differs::No),
        }))
    }
    fn content(&self, a: Address, state: &State) -> Differs {
        let whole = match a.root {
            Root::Local(v) => match self.lent.get(&v) {
                Some(&d) => d,
                None => state.get(&v).map_or(Differs::No, |c| c.differs),
            },
            Root::Static(s) if self.c.statics.contains(&s) => Differs::Most,
            Root::Static(_) => Differs::No,
            Root::Other(d) => d,
        };
        let kept = match a.is_promised && whole == Differs::Most {
            true => Differs::No,
            false => whole,
        };
        kept.max(a.index)
    }
    fn set(&mut self, a: Address, differs: Differs, from: Origin, state: &mut State) {
        let differs = match a.is_promised && differs != Differs::No {
            true => Differs::All,
            false => differs.max(a.index),
        };
        match a.root {
            Root::Local(v) => {
                if let Some(old) = self.lent.get_mut(&v) {
                    self.has_changed |= *old < differs;
                    *old = differs.max(*old);
                }
                let old = state.get(&v).map_or(Differs::No, |c| c.differs);
                let differs = match a.is_part {
                    true => old.max(differs),
                    false => differs,
                };
                state.insert(v, Content { differs, from });
            }
            Root::Static(s) if differs != Differs::No => {
                self.c.has_grown |= self.c.statics.insert(s);
            }
            _ => {}
        }
    }
    /// Whether a member of a struct promises to be the same for all threads.
    fn is_promised(&mut self, base: Val, n: u32) -> Res<bool> {
        let ty = match base.as_value() {
            Some(v) => self.f.body.values[v],
            None => match base.as_const().map(|t| self.c.w.terms.get(t)) {
                Some(Term::Ref { sym, .. }) => self.c.w.type_of(sym)?,
                _ => return Ok(false),
            },
        };
        let ty = match self.c.w.terms.get(ty) {
            Term::Mode { ty, .. } => ty,
            _ => ty,
        };
        let Some((s, _)) = self.c.w.head(ty) else {
            return Ok(false);
        };
        if !matches!(self.c.w.kind(s), Kind::Struct | Kind::Block) {
            return Ok(false);
        }
        let bases = self.c.w.struct_base(s)?.is_some() as u32;
        let own = self.c.w.fields_of(s)?;
        let field = n.checked_sub(bases).and_then(|n| own.get(n as usize));
        Ok(field.is_some_and(|&f| {
            let decl = self.c.w.syms[f].decl;
            self.c.w.ast_of(f).has(decl, Word::DynamicUniform)
        }))
    }
    fn tell(&mut self, code: u32, at: Loc, what: Text) {
        if self.tells {
            self.c.tell(code, at, what);
        }
    }

    // Instructions.

    fn inst(&mut self, id: InstId, b: BlockId, state: &mut State) -> Res<()> {
        let f = self.f;
        let body = &f.body;
        let i = body.insts[id];
        let args = body.args(id);
        let result = i.results.first();
        match i.op {
            Op::Var => {
                if let Some(v) = result {
                    self.addresses.insert(v, Address::whole(Root::Local(v)));
                    let (differs, from) = (Differs::No, Origin::Start);
                    state.insert(v, Content { differs, from });
                }
            }
            Op::Loop => self.give(id, b, id, Some(0)),
            Op::If | Op::Switch | Op::Block => {}
            Op::Break => self.give(id, b, InstId(i.data), None),
            Op::Continue => self.give(id, b, InstId(i.data), Some(1)),
            Op::Next => self.give(id, b, InstId(i.data), Some(0)),
            Op::Return => {
                let parts = self.flow.sides_of(b).any(|(at, _)| {
                    matches!(body.insts[at].op, Op::If | Op::Switch)
                        && self.value(body.args(at)[0]) != Differs::No
                });
                if let Some(&v) = args.first() {
                    let differs = match parts {
                        true => Differs::All,
                        false => self.value(v),
                    };
                    self.out.result = self.out.result.max(differs);
                }
                for (n, v) in body.params().iter().enumerate() {
                    if self.f.params[n].pass == Pass::In {
                        continue;
                    }
                    let mut differs = self.content(Address::whole(Root::Local(v)), state);
                    if parts && state.get(&v).is_some_and(|c| c.from != Origin::Start) {
                        differs = Differs::All;
                    }
                    self.out.outs[n] = self.out.outs[n].max(differs);
                }
            }
            Op::FieldPtr => {
                if let (Some(a), Some(v)) = (self.address(args[0]), result) {
                    let is_promised = a.is_promised || self.is_promised(args[0], i.data)?;
                    let is_part = true;
                    self.addresses.insert(
                        v,
                        Address {
                            is_promised,
                            is_part,
                            ..a
                        },
                    );
                }
            }
            Op::ElemPtr => {
                if let (Some(a), Some(v)) = (self.address(args[0]), result) {
                    let index = a.index.max(self.value(args[1]));
                    let is_part = true;
                    self.addresses.insert(
                        v,
                        Address {
                            index,
                            is_part,
                            ..a
                        },
                    );
                }
            }
            Op::PtrCast => {
                let a = self.address(args[0]);
                if let (Some(a), Some(v)) = (a, result) {
                    if i.data != BORROWED {
                        self.lend(a);
                    }
                    self.addresses.insert(v, a);
                }
            }
            Op::Load => {
                let Some(a) = self.address(args[0]) else {
                    self.mix(result, args);
                    return Ok(());
                };
                let differs = args[1..]
                    .iter()
                    .fold(self.content(a, state), |d, &v| d.max(self.value(v)));
                if let Some(v) = result {
                    self.raise(v, differs);
                }
            }
            Op::Store | Op::StoreSwizzle => {
                let Some(mut a) = self.address(args[0]) else {
                    return Ok(());
                };
                a.is_part |= i.op == Op::StoreSwizzle || args.len() > 2;
                let mut differs = self.value(args[1]);
                if a.is_promised && differs != Differs::No {
                    let what = "this member promises to be the same for all threads, but the value can differ between them";
                    self.tell(41203, i.loc, text!("{what}"));
                    // Whoever relies on the promise later is not wrong as well.
                    differs = Differs::No;
                }
                let from = match (a.is_part, args[1].as_value(), args[1].as_const()) {
                    (false, Some(v), _) => Origin::Value(v),
                    (false, _, Some(c)) => Origin::Constant(c),
                    _ => Origin::Change(id),
                };
                self.set(a, differs, from, state);
            }
            Op::Field => {
                let mut differs = self.value(args[0]);
                if differs == Differs::Most && self.is_promised(args[0], i.data)? {
                    differs = Differs::No;
                }
                if let Some(v) = result {
                    self.raise(v, differs);
                }
            }
            Op::Call => self.call(id, state)?,
            _ => self.mix(result, args),
        }
        Ok(())
    }
    /// The result of everything else differs if one of the arguments does.
    fn mix(&mut self, result: Option<ValueId>, args: &[Val]) {
        let differs = args.iter().map(|&a| self.value(a)).max();
        if let (Some(v), Some(d)) = (result, differs) {
            self.raise(v, d);
            // An address that is calculated leads to memory that all threads see.
            let whole = || Address::whole(Root::Other(d));
            let a = self.addresses.get_or_insert_with(v, whole);
            if let Root::Other(old) = a.root {
                a.root = Root::Other(old.max(d));
            }
        }
    }
    /// Lets the content of a variable count at every place, because a function can change it.
    fn lend(&mut self, a: Address) {
        if let Root::Local(v) = a.root
            && !self.lent.contains_key(&v)
        {
            self.lent.insert(v, Differs::No);
            self.has_changed = true;
        }
    }
    fn call(&mut self, id: InstId, state: &mut State) -> Res<()> {
        let f = self.f;
        let i = f.body.insts[id];
        let args = f.body.args(id);
        let callee = callee_of(self.c.w, TermId(i.data));
        let result = i.results.first();
        let is_known = !callee.is_none();
        if is_known && self.c.w.sym_name(callee) == "asDynamicUniform" {
            return Ok(());
        }
        let passes = passes(self.c.w, callee, args.len())?;
        let promises = self.promises(callee, args.len())?;
        let mut given = List::new();
        let mut places = List::new();
        for (n, (&v, pass)) in args.iter().zip(&passes).enumerate() {
            let place = match pass {
                Pass::In => None,
                _ => self.address(v),
            };
            let mut differs = match place {
                Some(_) if *pass == Pass::Out => Differs::No,
                Some(a) => self.content(a, state),
                None => self.value(v),
            };
            if let Some(name) = promises.get(n).and_then(|p| p.as_ref())
                && differs != Differs::No
            {
                let what = text!(
                    "'{name}' promises to be the same for all threads, but this argument can differ between them"
                );
                self.tell(41201, i.loc, what);
                differs = Differs::No;
            }
            given.push(differs);
            places.push(place.filter(|_| *pass != Pass::ConstRef));
        }
        let all = given.iter().copied().max().unwrap_or_default();
        let known = match is_known {
            true => self.c.summary(callee, given)?,
            false => None,
        };
        let says_so = is_known && {
            let decl = self.c.w.syms[callee].decl;
            let name = self.c.w.names.add("NonUniformReturn");
            self.c.w.ast_of(callee).attr(decl, name).is_some()
        };
        let differs = match &known {
            _ if says_so => Differs::All,
            Some(s) => s.result,
            None => all,
        };
        if let Some(v) = result {
            self.raise(v, differs);
        }
        for (n, a) in places.into_iter().enumerate() {
            let Some(mut a) = a else {
                continue;
            };
            let differs = known.as_ref().map_or(all, |s| s.outs[n]);
            // The function can leave the variable as it was, so nothing is known about where its value comes from.
            a.is_part = true;
            self.lend(a);
            self.set(a, differs, Origin::Change(id), state);
        }
        Ok(())
    }
    /// The names of the parameters that promise to be the same for all threads, each in its place.
    fn promises(&mut self, callee: Sym, args: usize) -> Res<List<Option<Text>>> {
        let mut out = list![];
        if callee.is_none() {
            return Ok(out);
        }
        let sig = self.c.w.sig(callee)?;
        let sig = self.c.w.sig_table[sig].clone();
        let ast = self.c.w.ast_of(callee);
        out.extend(sig.this.map(|_| None));
        out.extend(sig.params.iter().map(|p| {
            p.decl
                .filter(|&d| ast.has(d, Word::DynamicUniform))
                .map(|_| Text::from(self.c.w.name(p.name)))
        }));
        out.resize(args.max(out.len()), None);
        Ok(out)
    }
}

impl Address {
    fn whole(root: Root) -> Address {
        Address {
            root,
            is_promised: false,
            is_part: false,
            index: Differs::No,
        }
    }
}
