//! Finds variables that are read before anything has set them.
//!
//! There are two answers, as upstream gives them. Either nothing can set the variable before the read,
//! or something can, but there is also a way to the read on which nothing does.
//! Writing to a part of a variable counts for the whole of it, because it is common to fill a struct field by field.
//!
//! What counts as a read depends on how the variable is used.
//! One that is only set and read as a whole is a name for values, so the value itself is followed, also through other variables.
//! Then a read is where somebody needs the value, and copying it is none.
//! Any other variable is a place in memory, and each `load` from it is a read.

mod ends;
mod globals;

pub use globals::Globals;

use crate::body::{GenericFunc, callee_of, passes};
use crate::flow::{BlockId, Flow, Way};
use crate::references::{Outline, Unset};
use ends::Ends;
use slag_base::{Diag, Id, List, Loc, Map, Range, Set, Span, Table, Text, id, list, text};
use slag_ir::*;
use slag_sema::{Kind, NodeKind, Res, World, flag};

id!(UseId);

/// An operand: the instruction and the number of the operand.
type Use = (InstId, u32);

/// What an instruction does with something that it gets.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Does {
    Nothing,
    Reads,
    /// It may set the thing, now or later. Then nobody can say that the thing is still unset.
    Writes,
}

/// One place that needs the value of a variable.
#[derive(Clone, Copy, Debug)]
struct Read {
    by: InstId,
    /// Where the source names the variable.
    name: Loc,
}

#[derive(Clone, Default, Debug)]
struct Accesses {
    reads: List<Read>,
    writes: List<InstId>,
}

/// Where something can set a variable, and what can run after that.
struct Writes {
    /// The first place in each block.
    first: Map<BlockId, OrderId>,
    /// The blocks that can run after one of these.
    behind: Set<BlockId>,
}

impl Writes {
    fn new(flow: &Flow, all: &[InstId]) -> Writes {
        let mut first: Map<BlockId, OrderId> = Map::new();
        for &id in all {
            let at = flow.place(id);
            let old = first.get_or_insert_with(flow.block_of(id), || at);
            *old = at.min(*old);
        }
        let behind = flow.behind(first.keys().copied());
        Writes { first, behind }
    }
    fn can_come_before(&self, flow: &Flow, id: InstId) -> bool {
        self.behind.contains(&flow.block_of(id)) || self.stands_before(flow, id)
    }
    /// Whether one of the places is in the same block as an instruction, in front of it.
    fn stands_before(&self, flow: &Flow, id: InstId) -> bool {
        let first = self.first.get(&flow.block_of(id));
        first.is_some_and(|&at| at < flow.place(id))
    }
}

/// What a variable that is a name for values has at some point.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Content {
    /// No way leads here.
    Nothing,
    /// The value that a variable has before anything sets it.
    Unset,
    /// The same constant on all ways, apart from those on which nothing has set the variable. Upstream takes it on those as well.
    Same(Val),
    Mixed,
}

#[derive(Clone, Copy, Debug)]
enum Event {
    /// The variable begins.
    Start,
    Load(InstId),
    Store(Val),
}

/// The unset value of a variable, followed to everywhere it gets.
#[derive(Default)]
struct Trail {
    /// The values that can be the unset one, whether they can also be something else, and where the source has read the variable.
    values: Map<ValueId, (bool, Loc)>,
    /// The variables that can hold it. The place is the same.
    holders: Map<ValueId, Loc>,
}

struct Search<'a> {
    w: &'a mut World,
    f: &'a GenericFunc,
    outline: &'a Outline,
    flow: Flow,
    /// The blocks that can run at all.
    alive: Set<BlockId>,
    uses: Table<UseId, Use>,
    uses_of: Table<ValueId, Range<UseId>>,
    made_by: Table<ValueId, Option<InstId>>,
    /// The variables that are only set and read as a whole, each with what happens to it in the order of the body.
    names: Map<ValueId, List<(OrderId, Event)>>,
    /// The values that are calculated from constants alone. A value that is read from a variable leads to the one that was set.
    fixed: Map<ValueId, Val>,
    /// Whether anybody can notice what an instruction does.
    matters: Table<InstId, bool>,
    /// For each loop what follows it and what can run in it.
    loops: List<(BlockId, Set<BlockId>)>,
    /// Which arguments the functions of the library use.
    used: Map<Sym, List<bool>>,
    reported: Set<(u32, Loc, ValueId)>,
}

/// Reports the reads of variables that nothing has set, and notes what a function does with those of its module.
pub fn check_unset(
    w: &mut World,
    s: Sym,
    f: &GenericFunc,
    outline: &Outline,
    globals: &mut Globals,
) -> Res<()> {
    let values = f.body.params();
    let outs = f.params.iter().zip(values.iter());
    let outs: List<(Text, ValueId)> = outs
        .filter(|(p, _)| p.pass == Pass::Out)
        .map(|(p, v)| (text!("{}", w.name(p.name)), v))
        .collect();
    let mut open = List::new();
    for &u in &outline.told.unset {
        let ty = f.body.values[u.variable];
        let ty = match w.terms.get(ty) {
            Term::Mode { ty, .. } => ty,
            _ => ty,
        };
        if !holds_nothing(w, ty)? {
            open.push(u);
        }
    }
    let made = outline.this.filter(|_| outline.makes_struct);
    let of_module = globals.of_module(w, s, outline);
    if outs.is_empty() && open.is_empty() && made.is_none() && of_module.is_empty() {
        return Ok(());
    }
    let mut s = Search::new(w, f, outline)?;
    if !outs.is_empty() {
        let mut ends = s.ends();
        for (name, v) in outs {
            s.check_out(&name, v, &mut ends)?;
        }
        s.report_outs(&ends);
    }
    for u in open {
        s.check_variable(u)?;
    }
    if let Some(this) = made {
        s.check_fields(this)?;
    }
    s.note_globals(&of_module, globals)?;
    Ok(())
}

/// Which arguments the body of a function names, `this` included. Empty when there is no body.
fn arguments_used(w: &mut World, s: Sym) -> Res<List<bool>> {
    let has_this = {
        let sig = w.sig(s)?;
        w.sig_table[sig].this.is_some()
    };
    let Some(checked) = w.check_body(s)? else {
        return Ok(List::new());
    };
    let first = has_this as usize;
    let mut used = List::new();
    used.resize(first + checked.params.len(), false);
    for (_, n) in checked.tree.nodes.iter() {
        match n.kind {
            NodeKind::This if has_this => used[0] = true,
            NodeKind::Local(l) if checked.params.contains(l) => {
                used[first + l.index() - checked.params.start as usize] = true;
            }
            _ => {}
        }
    }
    Ok(used)
}

/// Whether a value of a type has nothing that a program could set, or nothing of which anybody knows it.
///
/// Fields are looked at as they are declared, whatever the arguments of the struct are. Upstream does so too.
fn holds_nothing(w: &mut World, ty: TermId) -> Res<bool> {
    let mut seen = Set::new();
    let mut open = list![ty];
    while let Some(t) = open.pop() {
        if !seen.insert(t) {
            continue;
        }
        if let Some(t) = w.pointee(t) {
            open.push(t);
            continue;
        }
        let (sym, args) = match w.terms.get(t) {
            Term::Void | Term::Param(_) => continue,
            Term::Ref { sym, args } => (sym, args),
            _ => return Ok(false),
        };
        let magic = w.magic.get(&sym).map(|&m| w.name(m));
        if magic == Some("conditional")
            && let Some(&has_value) = w.terms.list(args).last()
            && w.terms.as_int(has_value) == Some(0)
        {
            continue;
        }
        let is_plain = w.kind(sym) == Kind::Struct && magic.is_none();
        if !is_plain || sym == w.known.tuple {
            return Ok(false);
        }
        let base = w.struct_base(sym)?;
        for f in base.into_iter().chain(w.fields_of(sym)?) {
            open.push(w.type_of(f)?);
        }
    }
    Ok(true)
}

impl<'a> Search<'a> {
    fn new(w: &'a mut World, f: &'a GenericFunc, outline: &'a Outline) -> Res<Self> {
        let body = &f.body;
        let flow = {
            let terms = &w.terms;
            Flow::new(body, |id, v| match outline.told.named.contains(&id) {
                true => None,
                false => terms.as_int(v.as_const()?),
            })
        };
        let mut found: List<(ValueId, Use)> = List::new();
        let alive = flow.reached(BlockId(0), &Set::new(), |_, _| true);
        for &id in body.order.as_slice() {
            // What never runs does nothing to a variable.
            if !alive.contains(&flow.block_of(id)) {
                continue;
            }
            for (k, v) in body.args(id).iter().enumerate() {
                if let Some(v) = v.as_value() {
                    found.push((v, (id, k as u32)));
                }
            }
        }
        w.meter.work(body.order.len());
        found.sort_by_key(|u| u.0);
        let mut uses_of = Table::new();
        uses_of.resize(body.values.len(), Range::EMPTY);
        let mut uses: Table<UseId, Use> = Table::new();
        for (v, u) in found {
            let at = uses.push(u).0;
            let start = match uses_of[v].is_empty() {
                true => at,
                false => uses_of[v].start,
            };
            uses_of[v] = Range::new(start, at + 1);
        }
        let mut s = Search {
            w,
            f,
            outline,
            flow,
            alive,
            uses,
            uses_of,
            made_by: body.definitions(),
            names: Map::new(),
            fixed: Map::new(),
            matters: Table::new(),
            loops: List::new(),
            used: Map::new(),
            reported: Set::new(),
        };
        for &id in body.order.as_slice() {
            if body.insts[id].op == Op::Var
                && let Some(v) = body.result(id)
                && s.is_name(v)
            {
                let events = s.events(v);
                s.names.insert(v, events);
            }
        }
        s.find_what_matters()?;
        s.find_fixed();
        Ok(s)
    }

    // How values are used.

    fn uses(&self, v: ValueId) -> &[Use] {
        self.uses.slice(self.uses_of[v])
    }
    fn inst(&self, id: InstId) -> &Inst {
        &self.f.body.insts[id]
    }
    fn result(&self, id: InstId) -> Option<ValueId> {
        self.f.body.result(id)
    }
    /// Everything that uses an address or the address of something inside, with the address that it uses.
    fn uses_of_place(&self, v: ValueId) -> List<(ValueId, Use)> {
        let mut out = List::new();
        let mut open = list![v];
        while let Some(v) = open.pop() {
            for &(id, k) in self.uses(v) {
                match self.leads_on((id, k)) {
                    Some(inside) => open.push(inside),
                    None => out.push((v, (id, k))),
                }
            }
        }
        out
    }
    /// Whether a `load` only serves to write what it gives back.
    fn is_kept(&self, load: InstId) -> bool {
        let kept = &self.outline.told.kept;
        self.result(load).is_some_and(|v| kept.contains(&v))
    }
    /// Whether a `store` puts a handle into a variable that leads to nothing yet.
    fn gives_nothing(&self, store: InstId) -> bool {
        let v = self.f.body.args(store).get(1).and_then(|v| v.as_value());
        v.is_some_and(|v| self.outline.told.empty.contains(&v))
    }
    /// Whether an address was taken with `&`, or for a function that may change what is there.
    fn is_lent(&self, address: ValueId) -> bool {
        let mut v = address;
        while let Some(id) = self.made_by[v] {
            if self.inst(id).op == Op::PtrCast {
                return true;
            }
            match self.f.body.args(id).first().and_then(|v| v.as_value()) {
                Some(of) => v = of,
                None => break,
            }
        }
        false
    }
    /// The address of something inside of the place, or of the same place, when an instruction only gives that.
    fn leads_on(&self, (id, k): Use) -> Option<ValueId> {
        let leads_on = match self.inst(id).op {
            Op::FieldPtr | Op::ElemPtr => k == 0,
            Op::PtrCast => true,
            _ => false,
        };
        self.result(id).filter(|_| leads_on)
    }
    fn is_name(&self, v: ValueId) -> bool {
        self.uses_of_place(v)
            .iter()
            .all(|&(at, (id, k))| match self.inst(id).op {
                Op::Load => !self.is_kept(id) && !self.is_lent(at),
                Op::Store => k == 0 && at == v && !self.gives_nothing(id),
                _ => false,
            })
            && !self.crosses_cases(v)
    }
    /// Whether one case of a `switch` sets the variable for the next one. Upstream keeps it in memory then.
    fn crosses_cases(&self, v: ValueId) -> bool {
        let falls = &self.flow.falls;
        if falls.is_empty() {
            return false;
        }
        let (mut stores, mut loads) = (Set::new(), Set::new());
        for (_, (id, _)) in self.uses_of_place(v) {
            let sides = match self.inst(id).op {
                Op::Store => &mut stores,
                Op::Load => &mut loads,
                _ => continue,
            };
            for side in self.flow.sides_of(self.flow.block_of(id)) {
                sides.insert(side);
            }
        }
        stores.iter().any(|&(switch, from)| {
            let mut next = (from..).take_while(|&k| falls.contains(&(switch, k)));
            next.any(|k| loads.contains(&(switch, k + 1)))
        })
    }
    /// Finds the instructions whose effect or result anybody can notice.
    ///
    /// Reading a variable for a value that nobody uses is no mistake that could show.
    fn find_what_matters(&mut self) -> Res<()> {
        let body = &self.f.body;
        self.matters.resize(body.insts.len(), false);
        let mut open: List<InstId> = List::new();
        for &id in body.order.as_slice() {
            if !self.alive.contains(&self.flow.block_of(id)) {
                continue;
            }
            let i = &body.insts[id];
            let does = match i.op {
                Op::Store => body.args(id)[0]
                    .as_value()
                    .is_none_or(|v| !self.names.contains_key(&v)),
                Op::Call => !self.is_silent(id),
                Op::If | Op::Switch => !self.is_hollow(id),
                Op::Break => false,
                op => !op.is_removable(),
            };
            if does {
                open.push(id);
            }
        }
        let mut wanted = Set::new();
        while let Some(id) = open.pop() {
            if core::mem::replace(&mut self.matters[id], true) {
                continue;
            }
            let i = &body.insts[id];
            for (k, v) in body.args(id).iter().enumerate() {
                if let Some(by) = v.as_value().and_then(|v| self.made_by[v])
                    && self.uses_argument((id, k as u32))?
                {
                    open.push(by);
                }
            }
            if i.op == Op::Load {
                let root = self.root(body.args(id)[0]);
                if let Some(root) = root.filter(|v| self.names.contains_key(v)) {
                    self.stores_for(root, id, &mut wanted, &mut open);
                }
            }
            if i.op.has_regions()
                && !i.results.is_empty()
                && let Some(after) = self.flow.after(id)
            {
                open.extend(self.flow.ways_to(after).map(|w| w.by));
            }
        }
        Ok(())
    }
    /// Finds the values that upstream calculates before it looks for variables without a value.
    fn find_fixed(&mut self) {
        let body = &self.f.body;
        // Values are made before they are used, so one look at each instruction is enough.
        for id in body.insts.ids() {
            let i = &body.insts[id];
            let Some(v) = body
                .result(id)
                .filter(|_| self.alive.contains(&self.flow.block_of(id)))
            else {
                continue;
            };
            let known = |v: Val| match v.as_value() {
                Some(v) => self.fixed.get(&v).copied(),
                None => Some(v),
            };
            let value = match i.op {
                Op::Load => self.set_before(id).and_then(known),
                op if is_arithmetic(op) => {
                    let is_scalar = body.values[v].as_scalar().is_some();
                    let all = body.args(id).iter().all(|&a| known(a).is_some());
                    (is_scalar && all).then(|| Val::value(v))
                }
                _ => None,
            };
            if let Some(value) = value {
                self.fixed.insert(v, value);
            }
        }
    }
    /// The value that a `load` gives when the way to it from where the variable was set is the only one.
    fn set_before(&self, load: InstId) -> Option<Val> {
        let x = self.f.body.args(load)[0].as_value()?;
        let all = self.names.get(&x)?;
        let (mut b, mut end) = (self.flow.block_of(load), self.flow.place(load).0);
        loop {
            match self.change_before(all, b, end) {
                Some((_, Event::Store(v))) => return Some(v),
                Some(_) => return None,
                None => {}
            }
            let mut ways = self.flow.ways_to(b);
            match (ways.next(), ways.next()) {
                // Blocks on the way are older, so this comes to an end. Only a loop leads back.
                (Some(w), None) if w.from < b => (b, end) = (w.from, u32::MAX),
                _ => return None,
            }
        }
    }
    /// Whether an instruction looks at an operand. A function of the library can do without, as `getCount()` of an array does.
    fn uses_argument(&mut self, (id, k): Use) -> Res<bool> {
        let i = *self.inst(id);
        let callee = match i.op {
            Op::Call => callee_of(self.w, TermId(i.data)),
            _ => return Ok(true),
        };
        let v = self.f.body.args(id)[k as usize];
        // Looking at a body takes time, so only what can matter is worth it.
        let is_read = |v: ValueId| self.made_by[v].is_some_and(|id| self.inst(id).op == Op::Load);
        if callee.is_none()
            || !self.w.has(callee, flag::LIBRARY)
            || !v.as_value().is_some_and(is_read)
        {
            return Ok(true);
        }
        if !self.used.contains_key(&callee) {
            let used = arguments_used(self.w, callee)?;
            self.used.insert(callee, used);
        }
        Ok(self.used[&callee].get(k as usize).copied().unwrap_or(true))
    }
    /// Finds the instructions whose values a `load` can give. `wanted` has the blocks at whose ends somebody needs a variable.
    fn stores_for(
        &self,
        x: ValueId,
        load: InstId,
        wanted: &mut Set<(ValueId, BlockId)>,
        out: &mut List<InstId>,
    ) {
        let all = &self.names[&x];
        let mut open = list![(self.flow.block_of(load), self.flow.place(load).0)];
        while let Some((b, end)) = open.pop() {
            if let Some((at, e)) = self.change_before(all, b, end) {
                if matches!(e, Event::Store(_)) {
                    out.push(self.f.body.order[at]);
                }
                continue;
            }
            for w in self.flow.ways_to(b) {
                if wanted.insert((x, w.from)) {
                    open.push((w.from, u32::MAX));
                }
            }
        }
    }
    /// The variable whose part an address belongs to.
    fn root(&self, v: Val) -> Option<ValueId> {
        let mut v = v.as_value()?;
        while let Some(id) = self.made_by[v] {
            let i = self.inst(id);
            if !matches!(i.op, Op::FieldPtr | Op::ElemPtr | Op::PtrCast) {
                break;
            }
            v = self.f.body.args(id)[0].as_value()?;
        }
        Some(v)
    }
    /// Whether only the result of a call counts. That is known of functions of the library, which say how they take arguments.
    fn is_silent(&self, id: InstId) -> bool {
        let callee = callee_of(self.w, TermId(self.inst(id).data));
        let takes_values = |v: &Val| match v.as_value().map(|v| self.f.body.values[v]) {
            Some(ty) => !matches!(self.w.terms.get(ty), Term::Mode { .. }),
            None => true,
        };
        !callee.is_none()
            && self.w.has(callee, flag::LIBRARY)
            && self.result(id).is_some()
            && self.f.body.args(id).iter().all(takes_values)
    }
    /// Whether none of the regions does anything.
    fn is_hollow(&self, id: InstId) -> bool {
        let body = &self.f.body;
        body.insts[id]
            .regions
            .iter()
            .all(|r| match body.insts_of(r) {
                &[only] => body.insts[only].op == Op::Break && body.insts[only].data == id.0,
                _ => false,
            })
    }
    /// What an instruction does with an address, or with what is behind it.
    fn does_with_address(&mut self, (id, k): Use) -> Res<Does> {
        let i = *self.inst(id);
        Ok(match i.op {
            Op::Load if self.is_kept(id) => Does::Nothing,
            Op::Load => Does::Reads,
            Op::Store if k == 0 && self.gives_nothing(id) => Does::Nothing,
            Op::Call => {
                let callee = callee_of(self.w, TermId(i.data));
                let passes = passes(self.w, callee, self.f.body.args(id).len())?;
                match passes.get(k as usize) {
                    _ if self.is_derivative(id) => Does::Writes,
                    // The function gives vertices to what is in the variable, and puts nothing else there.
                    _ if self.leads_to_outlet(self.f.body.args(id)[k as usize]) => Does::Reads,
                    // A function that gets a pointer can set what is there.
                    Some(Pass::In) | None => Does::Writes,
                    Some(p) if p.writes() => Does::Writes,
                    _ => Does::Reads,
                }
            }
            op if op.effect() == Effect::Reads => Does::Reads,
            _ => Does::Writes,
        })
    }
    /// Whether an address is that of a place where a shader puts the vertices or primitives that it makes.
    fn leads_to_outlet(&self, address: Val) -> bool {
        let ty = address.as_value().map(|v| self.f.body.values[v]);
        let Some(Term::Mode { ty, .. }) = ty.map(|t| self.w.terms.get(t)) else {
            return false;
        };
        let magic = match self.w.terms.get(ty) {
            Term::Ref { sym, .. } => self.w.magic.get(&sym),
            _ => None,
        };
        magic.is_some_and(|&m| self.w.name(m).starts_with("outlet "))
    }
    /// What an instruction does with a value.
    fn does_with_value(&self, (id, k): Use) -> Does {
        let i = self.inst(id);
        let gives_address =
            |v| matches!(self.w.terms.get(self.f.body.values[v]), Term::Mode { .. });
        match i.op {
            Op::Break | Op::Continue | Op::Next => Does::Nothing,
            // A value of an interface can be of any type, so nothing is known about what is in it.
            Op::Field | Op::Elem | Op::MakeDyn | Op::ConstPtr => Does::Nothing,
            Op::ElemPtr if self.is_in_name(id) => Does::Nothing,
            Op::Store if k == 1 && self.set_by(id).is_some() => Does::Nothing,
            // How the derivative of a function takes its arguments is only known later.
            Op::Call if self.is_derivative(id) => Does::Writes,
            Op::BufPtr if self.is_read_only(id) => Does::Reads,
            // Nobody gets a vertex that goes to a place without a parameter behind it.
            Op::OutletPtr if k == 0 => Does::Reads,
            // Every step behind a pointer needs the pointer, whether it leads to a read or to a write.
            _ if k == 0 && self.is_step(id) => Does::Reads,
            // Upstream does not follow an address that the value has a part in.
            _ if self.result(id).is_some_and(gives_address) => Does::Writes,
            _ => Does::Reads,
        }
    }
    /// Whether an address leads into a variable that is only a name, or into a constant buffer.
    fn is_in_name(&self, id: InstId) -> bool {
        if self.inst(id).op == Op::ConstPtr {
            return true;
        }
        let root = self.root(self.f.body.args(id)[0]);
        root.is_some_and(|v| self.names.contains_key(&v))
    }
    /// Whether an element belongs to a buffer that nothing can write.
    fn is_read_only(&self, element: InstId) -> bool {
        let buffer = self.f.body.args(element)[0].as_value();
        let ty = buffer.map(|v| self.w.terms.get(self.f.body.values[v]));
        let magic = match ty {
            Some(Term::Ref { sym, .. }) => self.w.magic.get(&sym),
            _ => None,
        };
        magic.is_some_and(|&m| self.w.name(m).ends_with(" ro"))
    }
    /// Whether an instruction gives the address of a part of what is behind an address.
    fn is_step(&self, id: InstId) -> bool {
        matches!(self.inst(id).op, Op::FieldPtr | Op::ElemPtr)
    }
    /// Where a program needs the pointer that these steps start from: where it first loads something behind it, or else at the first step.
    ///
    /// `p->x += 1` takes two steps, but it names the pointer once.
    fn first_need(&self, steps: &[InstId]) -> Option<InstId> {
        let behind = steps.iter().filter_map(|&s| self.result(s));
        let users = behind.flat_map(|v| self.uses_of_place(v)).map(|u| u.1.0);
        let loads = users.filter(|&u| self.inst(u).op == Op::Load);
        let first = loads.min_by_key(|&l| self.flow.place(l));
        first.or(steps.first().copied())
    }
    /// The values that are read from an address.
    fn loads_of(&self, id: InstId) -> List<ValueId> {
        let v = self.result(id);
        let uses = v.map(|v| self.uses_of_place(v)).unwrap_or_default();
        uses.iter().filter_map(|u| self.result(u.1.0)).collect()
    }
    /// Whether a call calculates a derivative, or its function is only known by a parameter.
    fn is_derivative(&self, call: InstId) -> bool {
        let callee = callee_of(self.w, TermId(self.inst(call).data));
        callee.is_none() || self.w.how_derived(callee).is_some()
    }
    /// The variable that a `store` sets, when it is one that is only a name.
    fn set_by(&self, store: InstId) -> Option<ValueId> {
        let v = self.f.body.args(store)[0].as_value()?;
        self.names.contains_key(&v).then_some(v)
    }
    /// The first instruction that needs a result and matters.
    fn needed_by(&self, id: InstId) -> Option<InstId> {
        let v = self.result(id)?;
        let mut users = self.uses(v).iter().map(|u| u.0);
        users.find(|&u| self.matters[u])
    }

    // The value that nothing has set.

    /// The accesses of a variable that is only a name.
    fn follow(&mut self, v: ValueId) -> Res<Accesses> {
        let mut t = Trail::default();
        match self.outline.told.empty.contains(&v) {
            true => t.add(v, false, Loc::NONE),
            false => _ = t.holders.insert(v, Loc::NONE),
        }
        loop {
            let before = (t.holders.len(), t.values.len(), t.mixed());
            for k in 0..t.holders.len() {
                let (&x, &at) = t.holders.entry_at(k);
                self.spread(v, x, at, &mut t);
            }
            let mut k = 0;
            while k < t.values.len() {
                let (&x, &(is_mixed, at)) = t.values.entry_at(k);
                k += 1;
                for &(id, k) in self.uses(x) {
                    let i = self.inst(id);
                    match i.op {
                        Op::Field | Op::Elem => {
                            for r in i.results.iter() {
                                t.add(r, is_mixed, at);
                            }
                        }
                        Op::ElemPtr | Op::ConstPtr if self.is_in_name(id) => {
                            for r in self.loads_of(id) {
                                t.add(r, is_mixed, at);
                            }
                        }
                        Op::Store if k == 1 => {
                            if let Some(x) = self.set_by(id) {
                                t.holders.get_or_insert_with(x, || at);
                            }
                        }
                        Op::Break => {
                            let target = InstId(i.data);
                            let content = self.joined(target, k, &t);
                            let r = self.inst(target).results.iter().nth(k as usize);
                            if let (Some(r), Content::Unset | Content::Mixed) = (r, content) {
                                t.add(r, content == Content::Mixed, at);
                            }
                        }
                        _ => {}
                    }
                }
            }
            if before == (t.holders.len(), t.values.len(), t.mixed()) {
                break;
            }
        }
        self.accesses(v, &t)
    }
    /// The loads and stores of a variable that is only a name, block by block.
    fn events(&self, x: ValueId) -> List<(OrderId, Event)> {
        let mut out = List::new();
        if let Some(id) = self.made_by[x] {
            out.push((self.flow.place(id), Event::Start));
        }
        for (_, (id, _)) in self.uses_of_place(x) {
            let event = match self.inst(id).op {
                Op::Store => Event::Store(self.f.body.args(id)[1]),
                _ => Event::Load(id),
            };
            out.push((self.flow.place(id), event));
        }
        out.sort_by_key(|e| e.0);
        out
    }
    fn events_in<'b>(&self, all: &'b [(OrderId, Event)], b: BlockId) -> &'b [(OrderId, Event)] {
        let whole = self.flow.blocks[b];
        let from = all.partition_point(|e| e.0.0 < whole.start);
        let to = all.partition_point(|e| e.0.0 < whole.end);
        &all[from..to]
    }
    /// The last change of a variable in a block, in front of the place `end`.
    fn change_before(
        &self,
        all: &[(OrderId, Event)],
        b: BlockId,
        end: u32,
    ) -> Option<(OrderId, Event)> {
        let all = self.events_in(all, b);
        let before = &all[..all.partition_point(|e| e.0.0 < end)];
        let mut found = before.iter().rev();
        found.find(|e| !matches!(e.1, Event::Load(_))).copied()
    }
    /// The last change of a variable in a block.
    fn last_change(&self, all: &[(OrderId, Event)], b: BlockId) -> Option<Event> {
        self.change_before(all, b, u32::MAX).map(|e| e.1)
    }
    /// What a variable has after an event that changes it.
    fn content_of(&self, e: Event, t: &Trail) -> Content {
        match e {
            Event::Store(v) => self.content(v, t),
            _ => Content::Unset,
        }
    }
    /// What the variable `x` has at the start of each block.
    fn contents(&self, all: &[(OrderId, Event)], t: &Trail) -> Table<BlockId, Content> {
        let last = |b| self.last_change(all, b).map(|e| self.content_of(e, t));
        self.settle(
            Content::Nothing,
            |_, found| join(&mut found.map(|(_, c)| c)),
            |b, c| last(b).unwrap_or(c),
        )
        .0
    }
    /// Whether the variable `x` can have the unset value of `v` at the start and at the end of each block.
    fn unset_in(
        &self,
        v: ValueId,
        x: ValueId,
        all: &[(OrderId, Event)],
        t: &Trail,
    ) -> (Table<BlockId, bool>, Table<BlockId, bool>) {
        let contents = self.contents(all, t);
        self.settle(
            false,
            |b, found| matches!(contents[b], Content::Unset | Content::Mixed) && is_any(found),
            |b, is| match self.last_change(all, b) {
                Some(Event::Store(v)) => t.has(v),
                Some(_) => x == v,
                None => is,
            },
        )
    }
    /// Adds the values that are read from `x` while it has the unset value of `v`.
    fn spread(&mut self, v: ValueId, x: ValueId, from: Loc, t: &mut Trail) {
        let all = &self.names[&x];
        self.w.meter.work(self.flow.blocks.len());
        let contents = self.contents(all, t);
        let (unset, _) = self.unset_in(v, x, all, t);
        for b in self.flow.blocks.ids() {
            let (mut content, mut is_unset) = (contents[b], unset[b]);
            for &(_, e) in self.events_in(all, b) {
                match e {
                    Event::Load(id) if is_unset => {
                        let at = match x == v {
                            true => self.name_at(id),
                            false => from,
                        };
                        if let Some(r) = self.result(id) {
                            t.add(r, content == Content::Mixed, at);
                        }
                    }
                    Event::Load(_) => {}
                    e => {
                        content = self.content_of(e, t);
                        is_unset = match e {
                            Event::Store(v) => t.has(v),
                            _ => x == v,
                        };
                    }
                }
            }
        }
    }
    /// Repeats a question about each block until no answer changes. Gives the answers at the starts and at the ends.
    ///
    /// The answers must only grow, or this does not end.
    fn settle<T: Copy + PartialEq>(
        &self,
        none: T,
        enter: impl Fn(BlockId, &mut dyn Iterator<Item = (&Way, T)>) -> T,
        leave: impl Fn(BlockId, T) -> T,
    ) -> (Table<BlockId, T>, Table<BlockId, T>) {
        let count = self.flow.blocks.len();
        let (mut starts, mut ends) = (Table::new(), Table::new());
        starts.resize(count, none);
        ends.resize(count, none);
        let mut open: List<BlockId> = self.flow.blocks.ids().rev().collect();
        let mut waits = Table::new();
        waits.resize(count, true);
        while let Some(b) = open.pop() {
            waits[b] = false;
            starts[b] = enter(b, &mut self.flow.ways_to(b).map(|w| (w, ends[w.from])));
            let end = leave(b, starts[b]);
            if ends[b] == end {
                continue;
            }
            ends[b] = end;
            for w in self.flow.ways_from(b) {
                if !core::mem::replace(&mut waits[w.to], true) {
                    open.push(w.to);
                }
            }
        }
        (starts, ends)
    }
    /// What result `k` of an instruction with regions is.
    fn joined(&self, id: InstId, k: u32, t: &Trail) -> Content {
        let ways = self
            .flow
            .after(id)
            .into_iter()
            .flat_map(|b| self.flow.ways_to(b));
        join(ways.map(|w| self.content(self.f.body.args(w.by)[k as usize], t)))
    }
    fn content(&self, v: Val, t: &Trail) -> Content {
        let Some(id) = v.as_value() else {
            return Content::Same(v);
        };
        match (t.values.get(&id), self.fixed.get(&id)) {
            (Some((false, _)), _) => Content::Unset,
            (None, Some(&fixed)) => Content::Same(fixed),
            _ => Content::Mixed,
        }
    }
    /// The accesses of the variable `v`, whose unset value has been followed.
    fn accesses(&mut self, v: ValueId, t: &Trail) -> Res<Accesses> {
        let body = &self.f.body;
        // What is calculated from the unset value does not set anything properly, as in `sum += x`.
        let mut derived: Set<ValueId> = t.values.keys().copied().collect();
        let mut k = 0;
        while k < derived.len() {
            let x = *derived.at(k);
            k += 1;
            for &(id, _) in self.uses(x) {
                if !self.inst(id).op.has_regions() {
                    for r in self.inst(id).results.iter() {
                        derived.insert(r);
                    }
                }
            }
        }
        let is_proper = |v: Val| v.as_value().is_none_or(|v| !derived.contains(&v));
        let mut out = Accesses::default();
        // The variable is set where a way with a value meets one without.
        for &x in t.holders.keys() {
            let all = &self.names[&x];
            let (starts, ends) = self.unset_in(v, x, all, t);
            let (_, set) = self.settle(
                false,
                |_, found| is_any(found),
                |b, is| match self.last_change(all, b) {
                    Some(Event::Store(v)) => is_proper(v),
                    Some(_) => x != v,
                    None => is,
                },
            );
            for (_, w) in self.flow.ways.iter() {
                if starts[w.to] && !ends[w.from] && set[w.from] {
                    out.writes.push(w.by);
                }
            }
        }
        for (&x, &(_, name)) in t.values.iter() {
            if let Some(id) = self.made_by[x].filter(|&id| self.inst(id).op.has_regions())
                && let Some(k) = self.inst(id).results.iter().position(|r| r == x)
                && let Some(after) = self.flow.after(id)
            {
                for w in self.flow.ways_to(after) {
                    let arg = body.args(w.by)[k];
                    if !t.has(arg) && is_proper(arg) {
                        out.writes.push(w.by);
                    }
                }
            }
            let mut steps = List::new();
            for u in List::from(self.uses(x)) {
                if !self.matters[u.0] || !self.uses_argument(u)? {
                    continue;
                }
                match self.does_with_value(u) {
                    Does::Nothing => {}
                    Does::Reads if self.is_step(u.0) => steps.push(u.0),
                    Does::Reads => out.reads.push(Read { by: u.0, name }),
                    Does::Writes => out.writes.push(u.0),
                }
            }
            let needed = self.first_need(&steps);
            out.reads.extend(needed.iter().map(|&by| Read { by, name }));
        }
        Ok(out)
    }
    /// The accesses of a variable that is a place in memory.
    fn accesses_in_memory(&mut self, v: ValueId) -> Res<Accesses> {
        let mut out = Accesses::default();
        for (_, u) in self.uses_of_place(v) {
            match self.does_with_address(u)? {
                Does::Writes => out.writes.push(u.0),
                Does::Reads if self.matters[u.0] => {
                    let name = self.name_at(u.0);
                    out.reads.push(Read { by: u.0, name });
                }
                _ => {}
            }
        }
        Ok(out)
    }

    // Which reads come too early.

    /// The reads for which there is a way without a write, although some write can come before them.
    fn unsure(&mut self, a: &Accesses) -> List<Read> {
        let set = Writes::new(&self.flow, &a.writes);
        let late = |r: &&Read| set.can_come_before(&self.flow, r.by);
        let mut reads: List<Read> = a.reads.iter().filter(late).copied().collect();
        if reads.is_empty() {
            return reads;
        }
        self.find_loops();
        let walls: Set<BlockId> = set.first.keys().copied().collect();
        // A loop that sets something is expected to run, because arrays and structs are filled like that.
        let is_filling = |l: &&(BlockId, Set<BlockId>)| walls.iter().any(|b| l.1.contains(b));
        let after_filling: Set<BlockId> =
            self.loops.iter().filter(is_filling).map(|l| l.0).collect();
        let start = BlockId(0);
        let reached = self.flow.reached(start, &walls, |came, next| {
            !after_filling.contains(&next.to) && self.can_follow(came, next)
        });
        reads.retain(|r| {
            reached.contains(&self.flow.block_of(r.by)) && !set.stands_before(&self.flow, r.by)
        });
        if !reads.is_empty() {
            let known = self.known_by_first_thread(&walls, &reads);
            reads.retain(|r| !known.contains(&r.by));
        }
        reads
    }
    fn find_loops(&mut self) {
        if !self.loops.is_empty() {
            return;
        }
        for &id in self.f.body.order.as_slice() {
            if self.inst(id).op == Op::Loop
                && let (Some(after), Some(entry)) = (self.flow.after(id), self.flow.entry(id, 0))
            {
                let inside = self
                    .flow
                    .reached(entry, &Set::from_iter([after]), |_, w| w.to != after);
                self.loops.push((after, inside));
            }
        }
    }
    /// Whether a block that was entered on one way can be left on another one.
    ///
    /// In `f(x) && x > 0` the condition is `false` when `f` gave `false`, so only the other side can follow.
    fn can_follow(&self, came: Option<&Way>, next: &Way) -> bool {
        let body = &self.f.body;
        let Some(came) =
            came.filter(|c| self.inst(next.by).op == Op::If && self.inst(c.by).op == Op::Break)
        else {
            return true;
        };
        let cond = body.args(next.by)[0].as_value();
        let results = self.inst(InstId(self.inst(came.by).data)).results;
        let given = results.iter().position(|r| Some(r) == cond);
        let given = given.and_then(|k| body.args(came.by)[k].as_const());
        match given.and_then(|t| self.w.terms.as_int(t)) {
            Some(c) => self.flow.entry(next.by, (c == 0) as usize) == Some(next.to),
            None => true,
        }
    }
    /// The reads that only give all threads the value of the first one, when that one has always set the variable.
    fn known_by_first_thread(&self, walls: &Set<BlockId>, reads: &[Read]) -> Set<InstId> {
        let is_wave = |id: InstId, w: Wave| {
            let i = self.inst(id);
            i.op == Op::Wave && Wave::from_bits(i.data) == w
        };
        let mut found = Set::new();
        for &id in self.f.body.order.as_slice() {
            let cond = match self.inst(id).op {
                Op::If => self.f.body.args(id)[0].as_value(),
                _ => None,
            };
            let elects = cond
                .and_then(|c| self.made_by[c])
                .is_some_and(|c| is_wave(c, Wave::IsFirstLane));
            let (true, Some(yes), Some(after)) =
                (elects, self.flow.entry(id, 0), self.flow.after(id))
            else {
                continue;
            };
            let any = |_: Option<&Way>, _: &Way| true;
            let skips =
                walls.contains(&after) || self.flow.reached(yes, walls, any).contains(&after);
            if skips {
                continue;
            }
            let around = self.flow.reached(BlockId(0), &Set::from_iter([after]), any);
            for r in reads {
                let user = match self.inst(r.by).op {
                    Op::Load => self.needed_by(r.by),
                    _ => Some(r.by),
                };
                let b = self.flow.block_of(r.by);
                let is_later = b == after || !around.contains(&b);
                if is_later && user.is_some_and(|u| is_wave(u, Wave::ReadFirst)) {
                    found.insert(r.by);
                }
            }
        }
        found
    }

    // Messages.

    /// Where the source names the variable that an instruction reads.
    fn name_at(&self, id: InstId) -> Loc {
        let named = self
            .result(id)
            .and_then(|v| self.outline.told.names.get(&v));
        named.copied().unwrap_or(self.inst(id).loc)
    }
    /// The place that needs the value of a read.
    fn place_of(&self, id: InstId) -> Loc {
        self.place_through(id, |op| matches!(op, Op::Load | Op::Elem))
    }
    /// The same, where some instructions only bring the value to whoever needs it.
    fn place_through(&self, id: InstId, brings: impl Fn(Op) -> bool) -> Loc {
        let mut id = id;
        loop {
            let i = self.inst(id);
            let told = self.result(id).filter(|_| i.op == Op::Load);
            if let Some(&at) = told.and_then(|v| self.outline.told.uses.get(&v)) {
                return at;
            }
            let gives_on = match i.op {
                op if brings(op) => true,
                // Whoever uses what is in a value of an interface needs that value.
                Op::OpenDyn => true,
                // Upstream has operators that take a vector and a number.
                Op::Splat => self
                    .needed_by(id)
                    .is_some_and(|u| is_arithmetic(self.inst(u).op)),
                // Of a texture in brackets. A method that does the same is a call.
                Op::TexLoad => self.w.sources.text(self.w.sources.token(i.loc)) == "[",
                Op::Call => {
                    let callee = callee_of(self.w, TermId(i.data));
                    !callee.is_none() && self.w.kind(callee) == Kind::Get
                }
                _ => false,
            };
            match self.needed_by(id).filter(|_| gives_on) {
                Some(user) => id = user,
                None => return i.loc,
            }
        }
    }
    fn report(
        &mut self,
        code: u32,
        v: ValueId,
        name: Loc,
        at: Loc,
        make: impl FnOnce(Span) -> Diag,
    ) {
        if !self.reported.insert((code, at, v)) {
            return;
        }
        let name = match name {
            Loc::NONE => at,
            name => name,
        };
        let (name, at) = (self.w.sources.word_at(name), self.w.sources.token(at));
        let mut d = make(name);
        if name != at {
            d = d.token(at);
        }
        self.w.diags.push(d);
    }
    /// Whether a way leads from the declaration of a variable that is only a name to a read, and nothing sets it on this way.
    ///
    /// Following the value costs time for each block of the function, and most variables do not need that.
    fn is_read_unset(&self, v: ValueId) -> bool {
        let all = &self.names[&v];
        let Some(start) = self.made_by[v] else {
            return true;
        };
        let (start, declared) = (self.flow.block_of(start), self.flow.place(start));
        let mut open = list![(start, declared)];
        let mut seen = Set::new();
        while let Some((b, from)) = open.pop() {
            let mut events = self.events_in(all, b).iter().filter(|e| e.0 >= from);
            match events.find(|e| !matches!(e.1, Event::Start)) {
                Some((_, Event::Load(_))) => return true,
                Some(_) => continue,
                None => {}
            }
            for w in self.flow.ways_from(b) {
                if seen.insert(w.to) {
                    open.push((w.to, OrderId(0)));
                }
            }
        }
        false
    }
    fn check_variable(&mut self, u: Unset) -> Res<()> {
        let v = u.variable;
        let is_value = self.outline.told.empty.contains(&v);
        if !is_value && self.names.contains_key(&v) && !self.is_read_unset(v) {
            return Ok(());
        }
        let a = match is_value || self.names.contains_key(&v) {
            true => self.follow(v)?,
            false => self.accesses_in_memory(v)?,
        };
        let name = match self.f.body.names.get(&v) {
            Some(&n) if !a.reads.is_empty() => text!("{}", self.w.name(n)),
            _ => return Ok(()),
        };
        let (label, help) = match u.is_passed {
            true => (
                "only this declaration gives it a value",
                text!(
                    "declare '{name}' before the statement, and set it on every way that leads here"
                ),
            ),
            false => (
                "it is declared without a value",
                text!("set '{name}' first, or give it a value where it is declared"),
            ),
        };
        let set = Writes::new(&self.flow, &a.writes);
        for r in &a.reads {
            // A call through an interface without any value is an error of its own, once it is known who calls the function.
            if self.inst(r.by).op == Op::OpenDyn || set.can_come_before(&self.flow, r.by) {
                continue;
            }
            self.report(41016, v, r.name, self.place_of(r.by), |here| {
                let what = text!("'{name}' is used here, but nothing has set it before");
                Diag::warning(41016, here, what)
                    .label(u.declared, label)
                    .help(help.clone())
            });
        }
        for r in self.unsure(&a) {
            self.report(41035, v, r.name, self.place_of(r.by), |here| {
                let what = text!(
                    "'{name}' may have no value here, because not every way that leads here sets it"
                );
                Diag::warning(41035, here, what)
                    .label(u.declared, label)
                    .help(help.clone())
            });
        }
        Ok(())
    }
    /// An `out` parameter has no value when the function starts, and has to have one when it ends.
    fn check_out(&mut self, name: &Text, v: ValueId, ends: &mut Ends) -> Res<()> {
        let a = self.accesses_in_memory(v)?;
        let set = Writes::new(&self.flow, &a.writes);
        for r in &a.reads {
            if set.can_come_before(&self.flow, r.by) {
                continue;
            }
            self.report(41015, v, r.name, self.place_of(r.by), |here| {
                Diag::warning(
                    41015,
                    here,
                    text!(
                        "the 'out' parameter '{name}' is used here, but nothing has set it before"
                    ),
                )
                .help(text!(
                    "set '{name}' first, or declare it as 'inout' when the caller gives it a value"
                ))
            });
        }
        ends.need(&self.flow, name, None, &set);
        Ok(())
    }
    /// A constructor has to set every field that has no value of its own.
    fn check_fields(&mut self, this: ValueId) -> Res<()> {
        let Term::Mode { ty, .. } = self.w.terms.get(self.f.body.values[this]) else {
            return Ok(());
        };
        let Some((sym, args)) = self.w.head(ty) else {
            return Ok(());
        };
        // Upstream only looks at constructors of structs without parameters.
        if !self.w.terms.list(args).is_empty() {
            return Ok(());
        }
        let mut written: Map<u32, List<InstId>> = Map::new();
        for (id, k) in List::from(self.uses(this)) {
            let i = *self.inst(id);
            if i.op != Op::FieldPtr {
                // Another constructor or a method may have set all of them.
                if self.does_with_address((id, k))? == Does::Writes {
                    return Ok(());
                }
                continue;
            }
            for (_, u) in self
                .result(id)
                .map(|v| self.uses_of_place(v))
                .unwrap_or_default()
            {
                if self.does_with_address(u)? == Does::Writes {
                    written.get_or_insert_with(i.data, List::new).push(u.0);
                }
            }
        }
        if let Some(part) = self.w.struct_base(sym)? {
            let t = self.w.type_of(part)?;
            if !holds_nothing(self.w, t)? && !self.w.holds_reference(t)? {
                // The base is the first part of the struct.
                let writes = written.get(&0);
                let set = Writes::new(&self.flow, writes.map_or(&[], |l| l));
                let mut ends = self.ends();
                let name = self.w.show(t);
                ends.need(&self.flow, &name, Some(self.w.syms[part].span), &set);
                self.report_base(&ends);
            }
        }
        let mut ends = self.ends();
        for f in self.w.fields_of(sym)? {
            let t = self.w.type_of(f)?;
            let t = self.w.fill(t, args)?;
            if holds_nothing(self.w, t)? || self.w.holds_reference(t)? {
                continue;
            }
            let writes = written.get(&self.w.field_position(f)?);
            let set = Writes::new(&self.flow, writes.map_or(&[], |l| l));
            let name = text!("{}", self.w.sym_name(f));
            ends.need(&self.flow, &name, Some(self.w.syms[f].span), &set);
        }
        self.report_fields(&ends);
        Ok(())
    }
}

impl Trail {
    fn add(&mut self, v: ValueId, is_mixed: bool, at: Loc) {
        self.values.get_or_insert_with(v, || (false, at)).0 |= is_mixed;
    }
    fn mixed(&self) -> usize {
        self.values.values().filter(|v| v.0).count()
    }
    fn has(&self, v: Val) -> bool {
        v.as_value().is_some_and(|v| self.values.contains_key(&v))
    }
}

fn is_any(found: &mut dyn Iterator<Item = (&Way, bool)>) -> bool {
    for (_, is) in found {
        if is {
            return true;
        }
    }
    false
}

/// Whether upstream calculates the result of an operation while it compiles, when it knows the operands.
fn is_arithmetic(op: Op) -> bool {
    use Op::*;
    matches!(
        op,
        Neg | Add
            | Sub
            | Mul
            | Div
            | Rem
            | BitNot
            | BitAnd
            | BitOr
            | BitXor
            | Shl
            | Shr
            | Not
            | And
            | Or
            | Eq
            | Ne
            | Lt
            | Le
            | Gt
            | Ge
            | Select
            | Cast
    )
}

/// What a variable has where several ways meet.
fn join(all: impl Iterator<Item = Content>) -> Content {
    all.fold(Content::Nothing, |a, b| match (a, b) {
        (Content::Nothing, c) | (c, Content::Nothing) => c,
        (Content::Unset, c) | (c, Content::Unset) => c,
        (Content::Same(a), Content::Same(b)) if a == b => Content::Same(a),
        _ => Content::Mixed,
    })
}
