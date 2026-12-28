//! Arguments that have to be constants, because the parameter is `constexpr`.
//!
//! Most such parameters become part of an instruction, where no target takes a value that the program calculates.
//! So this goes back from the argument to what it is calculated from, until only constants are left or something is found that is none.
//! Only the ways through this one function count. What its callers pass is said by `constexpr` in front of its own parameters.

use crate::body::GenericFunc;
use crate::flow::{BlockId, Flow, in_order};
use crate::references::Outline;
use slag_base::{Diag, List, Loc, Map, Name, Set, Span, Table, text};
use slag_ir::*;
use slag_sema::{Kind, Res, World};

/// Following variables costs time for each block and each variable. Beyond this product, the later stages have to find the mistake.
const MOST_STATES: usize = 1 << 18;
/// Every round follows a variable through one more loop inside the others.
const MOST_ROUNDS: usize = 16;

/// An argument that has to be a constant.
#[derive(Clone, Copy, Debug)]
pub struct Demand {
    pub value: Val,
    /// The place of the argument.
    pub given: Span,
    /// The place of the call.
    pub call: Loc,
    pub callee: Sym,
    pub param: Name,
}

/// The parameters of a function that take constants only, as positions among its arguments, with their names.
pub(crate) fn constants_of(w: &mut World, callee: Sym) -> Res<List<(usize, Name)>> {
    // The library uses these names for functions that are instructions, which say themselves what they need.
    if callee.is_none() || w.sym_name(callee).starts_with("__") {
        return Ok(List::new());
    }
    // The value of an assertion can come out later than that of other constants.
    let is_assertion = |&m| w.name(m) == "static_assert";
    if w.magic.get(&callee).is_some_and(is_assertion) {
        return Ok(List::new());
    }
    let sig = w.sig(callee)?;
    let sig = &w.sig_table[sig];
    let first = sig.this.is_some() as usize;
    let wanted = (first..).zip(&sig.params).filter(|(_, p)| p.is_constant);
    Ok(wanted.map(|(k, p)| (k, p.name)).collect())
}

/// Why a value is no constant.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Cause {
    /// The host or another calculation of the program gives it.
    Read,
    /// It is a parameter that takes any value.
    Param(usize),
    /// Which value it is depends on the way to it, through this instruction.
    Ways(InstId),
    /// It changes in a loop that runs as often as this condition says.
    Loop(InstId),
}

/// Where the value of a variable comes from at some point.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Source {
    /// No way that has been followed so far leads there, or nothing has set it.
    Nothing,
    Store(InstId),
    /// Several ways that bring different values meet at the start of this block.
    Meet(BlockId),
}

/// Reports the arguments that cannot be constants. Gives the loops that have to be unrolled for the others.
pub(crate) fn check(
    w: &mut World,
    s: Sym,
    f: &GenericFunc,
    outline: &Outline,
) -> Res<List<InstId>> {
    let demands = &outline.told.demands;
    if demands.iter().all(|d| d.value.is_const()) {
        return Ok(List::new());
    }
    let is_entry = w.is_entry(s);
    let is_constant = {
        let sig = w.sig(s)?;
        let sig = &w.sig_table[sig];
        let own = sig.this.map(|_| false).into_iter();
        own.chain(sig.params.iter().map(|p| p.is_constant))
            .collect()
    };
    let mut search = Search {
        w,
        f,
        body: &f.body,
        defs: f.body.definitions(),
        params: f
            .body
            .params()
            .iter()
            .enumerate()
            .map(|(k, v)| (v, k))
            .collect(),
        is_constant,
        flow: Flow::new(&f.body, |_, _| None),
        whole: None,
        sources: Map::new(),
        is_entry,
        unrolled: List::new(),
    };
    let mut told = Set::new();
    for d in demands {
        search.follow(d, &mut told);
    }
    Ok(search.unrolled)
}

struct Search<'a> {
    w: &'a mut World,
    f: &'a GenericFunc,
    body: &'a Body<Generic>,
    defs: Table<ValueId, Option<InstId>>,
    params: Map<ValueId, usize>,
    /// The parameters of this function that are `constexpr`.
    is_constant: List<bool>,
    flow: Flow,
    /// The variables that are only read and set as a whole.
    whole: Option<Set<ValueId>>,
    /// Where each variable has its value from at the start of each block. `None` when that takes too long to find out.
    sources: Map<ValueId, Option<Table<BlockId, Source>>>,
    is_entry: bool,
    unrolled: List<InstId>,
}

/// Something that is a constant or not.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Thing {
    Value(ValueId),
    /// What a variable has where several ways meet.
    Meet(ValueId, BlockId),
}

/// What a thing means for whoever needs it to be a constant.
enum Part {
    /// Nothing speaks against it here.
    Fine,
    /// It is a constant if these are.
    Needs(List<Need>),
    /// The same, but it changes in this loop, which has to be unrolled then.
    Changes(InstId, List<Need>),
    Wrong(Cause),
}

/// Something that has to be a constant, and the instruction that uses it if it is another one than the present one.
type Need = (Thing, Option<InstId>);

fn thing(v: Val) -> Option<Thing> {
    v.as_value().map(Thing::Value)
}

fn need(v: Val) -> Option<Need> {
    thing(v).map(|t| (t, None))
}

/// What an address leads to.
enum Root {
    Variable(ValueId),
    Global(Sym),
    /// Memory of the host or of other threads.
    Shared,
    /// Something that is not followed here.
    Other,
}

impl Search<'_> {
    fn follow(&mut self, d: &Demand, told: &mut Set<InstId>) {
        // Each thing has the instruction that uses it. The argument itself is used by the call.
        let mut open: List<(Thing, Option<InstId>)> = List::new();
        open.extend(thing(d.value).map(|t| (t, None)));
        let mut seen = Set::new();
        while let Some((t, user)) = open.pop() {
            if !seen.insert((t, user)) {
                continue;
            }
            let part = match self.part(t) {
                Part::Changes(l, parts) => match self.varying_condition(l) {
                    Some(c) => Part::Wrong(Cause::Loop(c)),
                    None => {
                        self.unrolled.push(l);
                        Part::Needs(parts)
                    }
                },
                p => p,
            };
            match part {
                Part::Needs(parts) => {
                    let user = match t {
                        Thing::Value(v) => match self.defs[v] {
                            Some(i) => match self.body.insts[i].op {
                                // Whoever reads a variable uses the value that has been put into it.
                                Op::Load => user,
                                // The conversion of an operand belongs to what uses the result.
                                Op::Cast if user.is_some() => user,
                                _ => Some(i),
                            },
                            None => None,
                        },
                        Thing::Meet(..) => user,
                    };
                    open.extend(parts.into_iter().rev().map(|(t, by)| (t, by.or(user))));
                }
                Part::Wrong(cause) => {
                    if user.is_none_or(|u| told.insert(u)) {
                        self.report(d, user, t, cause);
                    }
                    // The other operands would give another message for the same place.
                    open.retain(|(_, u)| *u != user);
                }
                _ => {}
            }
        }
    }
    fn part(&mut self, t: Thing) -> Part {
        self.w.meter.work(1);
        let v = match t {
            Thing::Value(v) => v,
            Thing::Meet(v, b) => return self.met(v, b),
        };
        if let Some(&k) = self.params.get(&v) {
            return match self.is_constant.get(k) {
                Some(true) => Part::Fine,
                _ => Part::Wrong(Cause::Param(k)),
            };
        }
        // What `?:` and the like bring to the end of a region is left to the later stages.
        let Some(id) = self.defs[v] else {
            return Part::Fine;
        };
        let (op, args) = (self.body.insts[id].op, self.body.args(id));
        if op != Op::Load {
            return match op.effect() {
                Effect::Pure => Part::Needs(args.iter().copied().filter_map(need).collect()),
                _ => Part::Fine,
            };
        }
        // Which element of a table it is has to be known as well.
        let mut needs = List::new();
        let variable = match self.root(args[0], &mut needs) {
            Root::Variable(v) => v,
            // The number of a specialization constant is known as early as an instruction needs it.
            Root::Global(s) if self.w.is_constant(s) || self.w.is_specialized(s) => {
                return Part::Needs(needs);
            }
            Root::Global(_) | Root::Shared => return Part::Wrong(Cause::Read),
            Root::Other => return Part::Needs(needs),
        };
        let at = self.flow.block_of(id);
        let source = self.source_at(variable, at, Some(self.flow.place(id)));
        needs.extend(self.brought_by(variable, source).map(|t| (t, None)));
        Part::Needs(needs)
    }
    fn brought_by(&self, v: ValueId, source: Option<Source>) -> Option<Thing> {
        match source? {
            Source::Nothing => None,
            Source::Store(s) => thing(self.body.args(s)[1]),
            Source::Meet(b) => Some(Thing::Meet(v, b)),
        }
    }
    fn met(&mut self, v: ValueId, b: BlockId) -> Part {
        let Some(l) = self.loop_at(b) else {
            let by = self.flow.ways_to(b).map(|w| w.by).min();
            return by.map_or(Part::Fine, |by| Part::Wrong(Cause::Ways(self.left_by(by))));
        };
        let ways: List<BlockId> = self.flow.ways_to(b).map(|w| w.from).collect();
        let mut parts = List::new();
        for from in ways {
            let source = self.source_at(v, from, None);
            parts.extend(self.brought_by(v, source).map(|t| (t, None)));
        }
        Part::Changes(l, parts)
    }
    /// The first `if` that ends a loop by something that is no constant.
    fn varying_condition(&mut self, l: InstId) -> Option<InstId> {
        let body = self.body;
        let is_end = |id: &InstId| body.insts[*id].op == Op::Break && body.insts[*id].data == l.0;
        for end in body.walk().into_iter().filter(is_end) {
            let sides = self.flow.sides_of(self.flow.block_of(end));
            let inside: List<InstId> = sides.map(|(i, _)| i).take_while(|&i| i != l).collect();
            for i in inside.into_iter().rev() {
                let decides = matches!(body.insts[i].op, Op::If | Op::Switch);
                if decides && !self.is_fixed(body.args(i)[0]) {
                    return Some(i);
                }
            }
        }
        None
    }
    fn is_fixed(&mut self, v: Val) -> bool {
        let mut open: List<Thing> = thing(v).into_iter().collect();
        let mut seen = Set::new();
        while let Some(t) = open.pop() {
            if !seen.insert(t) {
                continue;
            }
            match self.part(t) {
                Part::Fine => {}
                Part::Needs(parts) | Part::Changes(_, parts) => {
                    open.extend(parts.into_iter().map(|(t, _)| t));
                }
                Part::Wrong(_) => return false,
            }
        }
        true
    }
    /// What an address leads to. `indexes` gets the numbers of the elements that it goes through.
    fn root(&mut self, address: Val, indexes: &mut List<Need>) -> Root {
        let mut address = address;
        // A member of a struct can be a constant while others are not, and this does not follow members.
        let mut has_all = true;
        loop {
            let v = match address.operand::<TermId>() {
                Operand::Value(v) => v,
                Operand::Const(t) => match self.w.terms.get(t) {
                    Term::Ref { sym, .. } if self.w.kind(sym) == Kind::Global => {
                        return Root::Global(sym);
                    }
                    _ => return Root::Other,
                },
            };
            let Some(id) = self.defs[v] else {
                return Root::Other;
            };
            match self.body.insts[id].op {
                Op::Var if has_all && self.is_whole(v) => return Root::Variable(v),
                op @ (Op::FieldPtr | Op::ElemPtr) => {
                    let args = self.body.args(id);
                    let own = args[1..].iter().copied().filter_map(thing);
                    indexes.extend(own.map(|t| (t, Some(id))));
                    address = args[0];
                    has_all &= op == Op::ElemPtr && self.is_vector(address);
                }
                Op::ConstPtr | Op::BufPtr | Op::BytePtr => return Root::Shared,
                _ => return Root::Other,
            }
        }
    }
    fn is_vector(&self, address: Val) -> bool {
        let ty = address.as_value().map(|v| self.body.values[v]);
        ty.is_some_and(|t| match self.w.terms.get(t) {
            Term::Mode { ty, .. } => self.w.as_vector(ty).is_some(),
            _ => self.w.as_vector(t).is_some(),
        })
    }
    /// Whether nothing sets a part of a variable, and no call gets its address.
    fn is_whole(&mut self, v: ValueId) -> bool {
        let body = self.body;
        let whole = self.whole.get_or_insert_with(|| {
            let (mut all, mut lent) = (List::new(), Set::new());
            let mut parts: Map<ValueId, ValueId> = Map::new();
            for id in body.walk() {
                let i = &body.insts[id];
                let args = body.args(id);
                let first = args.first().and_then(|a| a.as_value());
                let of = first.map(|v| parts.get(&v).copied().unwrap_or(v));
                let is_part = first.is_some_and(|v| parts.contains_key(&v));
                let fits = match i.op {
                    Op::Var => {
                        all.extend(body.result(id));
                        true
                    }
                    Op::Load => true,
                    Op::Store => !is_part,
                    Op::FieldPtr | Op::ElemPtr => {
                        if let (Some(r), Some(of)) = (body.result(id), of) {
                            parts.insert(r, of);
                        }
                        true
                    }
                    _ => false,
                };
                // The first operand of these is an address, and all the others give it away.
                for a in args.iter().skip(fits as usize) {
                    if let Some(v) = a.as_value() {
                        lent.insert(parts.get(&v).copied().unwrap_or(v));
                    }
                }
            }
            all.into_iter().filter(|v| !lent.contains(v)).collect()
        });
        whole.contains(&v)
    }
    /// Where a variable has its value from in a block, in front of an instruction or at the end.
    fn source_at(&mut self, v: ValueId, b: BlockId, before: Option<OrderId>) -> Option<Source> {
        if let Some(s) = self.stored_in(v, b, before) {
            return Some(Source::Store(s));
        }
        if !self.sources.contains_key(&v) {
            let found = self.follow_variable(v);
            self.sources.insert(v, found);
        }
        self.sources[&v].as_ref().map(|t| t[b])
    }
    /// The last instruction of a block that sets a variable.
    fn stored_in(&self, v: ValueId, b: BlockId, before: Option<OrderId>) -> Option<InstId> {
        let all = self.flow.blocks[b].iter();
        let all = all.take_while(|&o| before.is_none_or(|end| o < end));
        let ids = all.map(|o| self.body.order[o]);
        let sets = |id: &InstId| {
            let to = self.body.args(*id).first().and_then(|a| a.as_value());
            self.body.insts[*id].op == Op::Store && to == Some(v)
        };
        ids.filter(sets).last()
    }
    fn follow_variable(&mut self, v: ValueId) -> Option<Table<BlockId, Source>> {
        let blocks = self.flow.blocks.len();
        self.w.meter.work(blocks);
        if blocks.saturating_mul(self.sources.len() + 1) > MOST_STATES {
            return None;
        }
        let stores: Table<BlockId, Option<InstId>> = self
            .flow
            .blocks
            .ids()
            .map(|b| self.stored_in(v, b, None))
            .collect();
        let mut starts: Table<BlockId, Source> = Table::new();
        starts.resize(blocks, Source::Nothing);
        let order = in_order(&self.flow);
        for _ in 0..MOST_ROUNDS {
            let mut changed = false;
            for &b in &order {
                let mut all = Source::Nothing;
                for w in self.flow.ways_to(b) {
                    let from = stores[w.from].map_or(starts[w.from], Source::Store);
                    all = match (all, from) {
                        // A way that leads back brings what was there before.
                        (_, Source::Nothing) => all,
                        (_, from) if from == Source::Meet(b) => all,
                        (Source::Nothing, from) => from,
                        (all, from) if all == from => all,
                        _ => Source::Meet(b),
                    };
                    if all == Source::Meet(b) {
                        break;
                    }
                }
                changed |= starts[b] != all;
                starts[b] = all;
            }
            if !changed {
                return Some(starts);
            }
        }
        None
    }
    /// The loop that starts with a block.
    fn loop_at(&self, b: BlockId) -> Option<InstId> {
        let (l, region) = self.flow.sides_of(b).next()?;
        let is_loop = self.body.insts[l].op == Op::Loop && region == 0;
        (is_loop && self.flow.entry(l, 0) == Some(b)).then_some(l)
    }
    /// The construct that a jump leaves.
    fn left_by(&self, jump: InstId) -> InstId {
        match self.body.insts[jump].op {
            Op::Break | Op::Continue | Op::Next => InstId(self.body.insts[jump].data),
            _ => jump,
        }
    }
    /// The place of the condition of an `if`, or of the `if` itself.
    fn condition_of(&self, id: InstId) -> Loc {
        let def = self.body.args(id)[0].as_value().and_then(|v| self.defs[v]);
        self.body.insts[def.unwrap_or(id)].loc
    }
    fn report(&mut self, d: &Demand, user: Option<InstId>, t: Thing, cause: Cause) {
        let loc = |id: InstId| self.body.insts[id].loc;
        let param = text!("{}", self.w.name(d.param));
        let callee = text!("{}", self.w.sym_name(d.callee));
        let which = text!("'{param}' of '{callee}'");
        let must = "has to be known when the program is compiled";
        let token = |at: Loc| self.w.sources.token(at);
        let mut out = match user {
            None => Diag::error(40013, token(d.call), text!("{which} {must}")),
            Some(u) => {
                let at = token(loc(u));
                let what = text!("this decides {which}, which {must}");
                let out = Diag::error(40012, at, what);
                match d.given.start <= at.start && at.end <= d.given.end {
                    true => out,
                    false => out.label(d.given, text!("this is given for '{param}'")),
                }
            }
        };
        let (place, why, help) = match cause {
            Cause::Read => (
                match t {
                    Thing::Value(v) => self.defs[v].map(loc),
                    Thing::Meet(..) => None,
                },
                text!("only the running program can read this"),
                text!("write a constant"),
            ),
            Cause::Param(k) => {
                let name = text!("{}", self.w.name(self.f.params[k].name));
                let constant = text!("write a constant");
                let (why, help) = match &*name {
                    "" | "this" => (text!("the value in front of the dot can be any"), constant),
                    name if self.is_entry => {
                        let why = text!("every run of the entry point gets its own '{name}'");
                        (why, constant)
                    }
                    name => (
                        text!("the callers can give any value for '{name}'"),
                        text!(
                            "write 'constexpr' in front of the parameter '{name}', and give constants for it"
                        ),
                    ),
                };
                (None, why, help)
            }
            Cause::Ways(i) => (
                Some(loc(i)),
                text!("which value it is depends on this"),
                text!("call '{callee}' in each branch, with the constant for that branch"),
            ),
            Cause::Loop(i) => (
                Some(self.condition_of(i)),
                text!("this decides how often the loop runs, and is not known"),
                text!(
                    "let the loop run a number of times that is known, so that it can be unrolled"
                ),
            ),
        };
        out = match place.map(token) {
            Some(at) if at != out.span() => out.label(at, why),
            _ => out.here(why),
        };
        self.w.diags.push(out.help(help));
    }
}
