//! Reverse mode: a function is split into two.
//!
//! `apply` does what the function does and keeps the values that the way back needs, in a struct called the context.
//! `propagate` takes the context and goes through the function backwards.
//! It gets the derivatives of the outputs and adds to those of the inputs.
//!
//! The way back is written first, because only then it is known which values it needs.
//! Whatever is cheap to compute again is not kept.
//! A value inside of loops is kept once for each repetition, in an array for each loop.

use super::activity::{Activity, CallInfo};
use super::forward::with_pointers;
use super::make::{FieldDual, Kinds, Make};
use super::rules::{self, Values};
use super::straight::{Places, straighten};
use super::walk::Old;
use super::{Env, Shape, Split, WRITTEN_OUT, given};
use slag_base::{Diag, List, Loc, Map, Shared, Table, text};
use slag_ir::*;
use slag_lower::{GenericFunc, GenericParam};
use slag_sema::{Custom, Derived, Res, World};

/// How many instructions are computed again instead of keeping their result.
const CHEAP: u32 = 4;

/// Something that the context holds.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum What {
    Value(ValueId),
    /// How often a loop has run.
    Count(InstId),
    /// The context of a function that is called.
    Call(InstId),
    /// What was in the place that an argument names, before the call.
    Argument(InstId, u32),
}

#[derive(Clone, Debug)]
struct Slot {
    /// The type of all values, an array for each loop around it.
    whole: TermId,
    loops: List<InstId>,
}

/// Where the derivative of a value is summed up on the way back.
#[derive(Clone, Copy, Debug)]
enum Sum {
    None,
    /// All uses are in the region that makes the value, so no memory is needed.
    Value(Val),
    Memory(Val),
}

struct Reverse<'a, 'b> {
    m: Make<'a>,
    body: &'b Body<Generic>,
    defs: Table<ValueId, Option<InstId>>,
    places: Places,
    activity: Activity,
    /// Values with uses in regions inside of the one that makes them.
    spread: Table<ValueId, bool>,
    sums: Table<ValueId, Sum>,
    /// The address of the derivative for each variable and parameter that is an address.
    shadows: Table<ValueId, Option<Val>>,
    context: Val,
    slots: List<Slot>,
    slot_of: Map<What, u32>,
    /// The repetition that is being undone, for each loop that is open.
    counters: List<(InstId, Val)>,
    /// Values that have been read from the context or computed again, with the region in which that happened.
    ready: Map<ValueId, (Val, u32)>,
    opened: Opened,
    open: List<u32>,
    regions: u32,
    failed: bool,
}

/// The forward derivative that the program gives for a function that only makes a pointer from others.
///
/// It says where the derivative of the new pointer is, which the body may not show.
fn given_pointers(
    env: &mut Env<'_>,
    func: TermId,
    src: &GenericFunc,
    shape: &Shape,
) -> Res<Option<Shared<GenericFunc>>> {
    if !shape.gives_pointer() || shape.has_values() {
        return Ok(None);
    }
    let Some(by) = env.w.custom(Custom::Forward, func)? else {
        return Ok(None);
    };
    let passes = |f: &GenericFunc| f.params.iter().map(|p| p.pass).collect::<List<_>>();
    let Some(f) = env.source(by)? else {
        return Ok(None);
    };
    // Both halves are called with the parameters of the function itself.
    if passes(&f) != passes(src) {
        return Ok(None);
    }
    // It has the derivatives of the pointers already, and usually calls the function itself for them.
    let mut f = GenericFunc::clone(&f);
    for id in f.body.walk() {
        if f.body.insts[id].op == Op::Call {
            f.body.insts[id].flags |= flags::NO_DIFF;
        }
    }
    Ok(Some(Shared::new(f)))
}

/// What both halves of a function are made from.
struct Source {
    f: GenericFunc,
    shape: Shape,
    is_trivial: bool,
    /// The parameters of the way back. The type of the first one, the context, is only known after it has been written.
    params: List<GenericParam>,
}

/// Makes both halves. `None` when that is not possible, which has been reported.
///
/// The way back asks for the halves of each function that is called, so many of these functions wait for each other.
/// What comes before and after has functions of its own, or all that they need would be on the stack that often.
pub(crate) fn split(env: &mut Env<'_>, func: TermId) -> Res<Option<Split>> {
    let Some(from) = prepared(env, func)? else {
        return Ok(None);
    };
    let mut r = Reverse::new(env.again(), &from)?;
    r.whole(&from.shape, from.is_trivial)?;
    if r.failed {
        return Ok(None);
    }
    finished(r, &from).map(Some)
}

/// Brings a function into the form that can be split. `None` when there is none, which has been reported.
#[inline(never)]
fn prepared(env: &mut Env<'_>, func: TermId) -> Res<Option<Source>> {
    let Some(src) = env.source(func)? else {
        return Ok(None);
    };
    // Nothing says what the way back does for threads that ended on the way forward.
    if let Some((_, i)) = src.body.insts.iter().find(|(_, i)| i.op == Op::Abort) {
        let at = env.w.sources.token(i.loc);
        let what = "a function with 'abort' has no reverse derivative";
        let d = Diag::error(55212, at, what);
        env.w
            .diags
            .push(d.help("return a value instead, or give the function a derivative of its own"));
        return Ok(None);
    }
    let is_trivial = env.is_trivial(func)?;
    let mut shape = env.shape(func)?;
    let mut src = src;
    let mut has_pointers = false;
    for (_, &ty) in src.body.values.iter() {
        has_pointers = has_pointers || env.is_pointer(ty)?;
    }
    if has_pointers {
        src = match given_pointers(env, func, &src, &shape)? {
            Some(f) => f,
            None => Shared::new(with_pointers(env, &src, shape.clone())?),
        };
    }
    shape = shape.of_values();
    let Some(f) = straighten(env, &src)? else {
        return Ok(None);
    };
    let mut params = List::from([GenericParam {
        name: env.w.names.add("context"),
        loc: Loc::NONE,
        pass: Pass::ConstRef,
        ty: TermId::ERROR,
    }]);
    for (p, s) in f.params.iter().zip(&shape.params) {
        let Some(d) = s.dual else {
            continue;
        };
        params.push(GenericParam {
            name: p.name,
            loc: p.loc,
            pass: Pass::InOut,
            ty: d.ty,
        });
    }
    if let Some(d) = shape.result.dual {
        params.push(GenericParam {
            name: env.w.attrs.result_gradient,
            loc: Loc::NONE,
            pass: Pass::In,
            ty: d.ty,
        });
    }
    Ok(Some(Source {
        f,
        shape,
        is_trivial,
        params,
    }))
}

/// Writes the way forward, for which the way back has said what it needs.
#[inline(never)]
fn finished(r: Reverse<'_, '_>, from: &Source) -> Res<Split> {
    let f = &from.f;
    let Reverse {
        m,
        activity,
        slots,
        slot_of,
        places,
        ..
    } = r;
    let (mut env, mut back) = m.finish();
    let whole: List<TermId> = slots.iter().map(|s| s.whole).collect();
    let context = env.w.context_type(&whole);
    let at = env.w.terms.add(Term::Mode {
        pass: Pass::Ref,
        ty: context,
    });
    let first = back.params().at(0);
    back.values[first] = at;
    let mut params = from.params.clone();
    params[0].ty = context;
    let propagate = GenericFunc {
        params,
        result: TermId::VOID,
        body: back,
        span: f.span,
    };
    let apply = Apply {
        activity: &activity,
        slots: &slots,
        slot_of: &slot_of,
        places: &places,
        context,
    }
    .write(&mut env, f)?;
    Ok(Split {
        context,
        apply: Shared::new(apply),
        propagate: Shared::new(propagate),
    })
}
fn filled<T: Clone>(n: usize, value: T) -> Table<ValueId, T> {
    let mut t = Table::new();
    t.resize(n, value);
    t
}
fn spread(body: &Body<Generic>, places: &Places) -> Table<ValueId, bool> {
    let mut out = filled(body.values.len(), false);
    for (_, &id) in body.order.iter() {
        for v in body.args(id).iter().filter_map(|a| a.as_value()) {
            out[v] |= places.values[v] != places.insts[id];
        }
    }
    out
}

/// Where a function opens values of interfaces.
#[derive(Default)]
struct Opened {
    /// For the number of an opened type, the values that have it. All of them have the same type inside.
    values: Map<u32, List<(ValueId, InstId)>>,
}
impl Opened {
    fn new(w: &World, body: &Body<Generic>) -> Opened {
        let mut out = Opened::default();
        for id in body.walk() {
            let i = &body.insts[id];
            if i.op == Op::OpenDyn
                && let Term::Opened { id: number, .. } = w.terms.get(body.values[i.results.at(0)])
            {
                let known = out.values.get_or_insert_with(number, List::new);
                known.push((i.results.at(0), id));
            }
        }
        out
    }
    fn is_empty(&self) -> bool {
        self.values.is_empty()
    }
    /// The value with this opened type that is there whenever the region of an instruction has run.
    ///
    /// The instruction may come earlier, such as the variable for a value that is opened later.
    fn around(&self, places: &Places, number: u32, at: InstId) -> Option<ValueId> {
        let all = self.values.get(&number)?;
        let found = all
            .iter()
            .find(|(_, id)| places.encloses(places.insts[*id], places.insts[at]));
        found.map(|&(v, _)| v)
    }
}

/// An instruction whose operands are asked for on the way back.
struct At<'x, 'a, 'b> {
    r: &'x mut Reverse<'a, 'b>,
    id: InstId,
}
impl<'a> Values<'a> for At<'_, 'a, '_> {
    fn make(&mut self) -> &mut Make<'a> {
        &mut self.r.m
    }
    fn arg(&mut self, i: usize) -> Res<Val> {
        let v = self.r.body.args(self.id)[i];
        self.r.value(v)
    }
    fn result(&mut self) -> Res<Val> {
        let v = self.r.body.insts[self.id].results.at(0);
        self.r.value(Val::value(v))
    }
}

impl<'a, 'b> Reverse<'a, 'b> {
    #[inline(never)]
    fn new(env: Env<'a>, from: &'b Source) -> Res<Reverse<'a, 'b>> {
        let body = &from.f.body;
        let mut types: List<TermId> = List::new();
        for p in &from.params {
            types.push(match p.pass {
                Pass::InOut => env.w.terms.add(Term::Mode {
                    pass: Pass::Ref,
                    ty: p.ty,
                }),
                _ => p.ty,
            });
        }
        let mut m = Make::new(env, &types).only(Kinds::Values);
        m.b.loc = from.f.span.start;
        let activity = Activity::new(&mut m, body, &from.shape, from.is_trivial)?;
        let places = Places::new(body);
        let n = body.values.len();
        let context = m.b.param(0);
        let opened = Opened::new(m.w, body);
        Ok(Reverse {
            m,
            body,
            defs: body.definitions(),
            spread: spread(body, &places),
            places,
            activity,
            sums: filled(n, Sum::None),
            shadows: filled(n, None),
            context,
            slots: List::new(),
            slot_of: Map::new(),
            counters: List::new(),
            ready: Map::new(),
            opened,
            open: List::new(),
            regions: 0,
            failed: false,
        })
    }
    fn whole(&mut self, shape: &Shape, is_trivial: bool) -> Res<()> {
        let mut n = 1;
        for (v, p) in self.body.params().iter().zip(&shape.params) {
            if p.dual.is_none() {
                continue;
            }
            let a = self.m.b.param(n);
            n += 1;
            if let Some(&name) = self.body.names.get(&v) {
                let name = text!("d_{}", self.m.w.name(name));
                let name = self.m.w.names.add(&name);
                self.m.b.name(a, name);
            }
            if p.pass == Pass::In {
                self.sums[v] = Sum::Memory(a);
            } else {
                self.shadows[v] = Some(a);
                if is_trivial && p.pass.writes() {
                    self.clear(a)?;
                }
            }
        }
        let root = self.body.root;
        self.enter();
        self.prepare(root)?;
        if let Some(end) = self.body.terminator(root)
            && let Some(&v) = self.body.args(end).first()
            && shape.result.dual.is_some()
        {
            let d = self.m.b.param(n);
            self.give(v, d)?;
        }
        self.region(root)?;
        self.leave();
        self.m.b.emit(Op::Return, 0, &[], &[]);
        Ok(())
    }

    // Regions of the way back.

    fn enter(&mut self) {
        self.open.push(self.regions);
        self.regions += 1;
    }
    fn leave(&mut self) {
        self.open.pop();
    }
    /// Makes the variables for the derivatives of what a region makes.
    fn prepare(&mut self, region: RegionId) -> Res<()> {
        for &id in self.body.insts_of(region) {
            let i = self.body.insts[id];
            for v in i.results.iter() {
                if !self.activity.values[v] {
                    continue;
                }
                let ty = self.body.values[v];
                if i.op != Op::Var && (!self.spread[v] || self.m.is_address(ty)) {
                    continue;
                }
                let ty = self.m.pointee(ty);
                let Some(d) = self.m.differential(ty)? else {
                    continue;
                };
                self.reopen(d, id)?;
                let a = self.m.var(d);
                let zero = self.m.zero_value(d)?;
                self.m.store(a, zero);
                if let Some(&name) = self.body.names.get(&v) {
                    let name = text!("d_{}", self.m.w.name(name));
                    let name = self.m.w.names.add(&name);
                    self.m.b.name(a, name);
                }
                if i.op == Op::Var {
                    self.shadows[v] = Some(a);
                } else {
                    self.sums[v] = Sum::Memory(a);
                }
            }
        }
        Ok(())
    }
    /// Goes through the instructions of a region from the last to the first.
    fn region(&mut self, region: RegionId) -> Res<()> {
        for &id in self.body.insts_of(region).iter().rev() {
            self.m.step()?;
            self.m.b.loc = self.body.insts[id].loc;
            self.inst(id)?;
        }
        Ok(())
    }

    // Derivatives.

    /// Adds to the derivative of a value.
    fn give(&mut self, v: Val, d: Val) -> Res<()> {
        let Some(v) = v.as_value().filter(|&v| self.activity.values[v]) else {
            return Ok(());
        };
        match self.sums[v] {
            Sum::Memory(a) => self.add_to(a, d),
            Sum::Value(old) => {
                let ty = self.m.ty(old)?;
                self.sums[v] = Sum::Value(self.m.sum(old, d, ty)?);
                Ok(())
            }
            Sum::None => {
                self.sums[v] = Sum::Value(d);
                Ok(())
            }
        }
    }
    fn add_to(&mut self, a: Val, d: Val) -> Res<()> {
        let old = self.m.load(a)?;
        let ty = self.m.ty(old)?;
        let new = self.m.sum(old, d, ty)?;
        self.m.store(a, new);
        Ok(())
    }
    /// The derivative of a value once all its uses have been seen. `None` is zero.
    fn take(&mut self, v: ValueId) -> Res<Option<Val>> {
        if !self.activity.values[v] {
            return Ok(None);
        }
        match self.sums[v] {
            Sum::None => Ok(None),
            Sum::Value(d) => Ok(Some(d)),
            Sum::Memory(a) => self.m.load(a).map(Some),
        }
    }
    /// The address of the derivative of what an address points to.
    fn shadow(&mut self, a: Val) -> Res<Option<Val>> {
        let Some(v) = a.as_value() else {
            return Ok(None);
        };
        if let Some(s) = self.shadows[v] {
            return Ok(Some(s));
        }
        let Some(id) = self.defs[v] else {
            return Ok(None);
        };
        let i = self.body.insts[id];
        if !matches!(i.op, Op::FieldPtr | Op::ElemPtr) {
            return Ok(None);
        }
        let base = self.body.args(id)[0];
        let Some(s) = self.shadow(base)? else {
            return Ok(None);
        };
        let Some(ty) = self.m.differential(self.body.values[v])? else {
            return Ok(None);
        };
        let from = match base.as_value() {
            Some(b) => self.m.pointee(self.body.values[b]),
            None => return Ok(None),
        };
        if i.op == Op::ElemPtr {
            if !rules::has_parts(&self.m, from) {
                return Ok(None);
            }
            let at = self.value(self.body.args(id)[1])?;
            return Ok(Some(self.m.op(Op::ElemPtr, &[s, at], ty)));
        }
        Ok(match self.m.field_dual(from, i.data)? {
            FieldDual::Field(at) => Some(self.m.b.val(Op::FieldPtr, at, &[s], ty)),
            _ => None,
        })
    }

    // Values of the way there.

    /// Opens the values of interfaces again on whose types a term depends, for something at the place of an instruction.
    ///
    /// Without that nobody could know which type it is.
    fn reopen(&mut self, t: TermId, at: InstId) -> Res<()> {
        if !self.m.w.terms.has_opened(t) {
            return Ok(());
        }
        let mut ids: List<u32> = List::new();
        self.m.w.replace_opened(t, &mut |w, id, interface, proof| {
            ids.push(id);
            w.terms.add(Term::Opened {
                id,
                interface,
                proof,
            })
        })?;
        for id in ids {
            if let Some(v) = self.opened.around(&self.places, id, at) {
                self.value(Val::value(v))?;
            }
        }
        Ok(())
    }
    /// The same for everything in an instruction.
    fn reopen_all(&mut self, id: InstId) -> Res<()> {
        if self.opened.is_empty() {
            return Ok(());
        }
        let i = self.body.insts[id];
        let mut terms: List<TermId> = i.results.iter().map(|r| self.body.values[r]).collect();
        for a in self.body.args(id) {
            terms.push(match a.operand::<TermId>() {
                Operand::Value(v) => self.body.values[v],
                Operand::Const(t) => t,
            });
        }
        if matches!(i.op, Op::Call | Op::MakeDyn | Op::IsDyn) {
            terms.push(TermId(i.data));
        }
        for t in terms {
            self.reopen(t, id)?;
        }
        Ok(())
    }
    /// A value of the original function at the point that the way back has reached.
    fn value(&mut self, v: Val) -> Res<Val> {
        let Some(v) = v.as_value() else {
            return Ok(v);
        };
        if let Some(&(new, region)) = self.ready.get(&v)
            && self.open.contains(&region)
        {
            return Ok(new);
        }
        let ty = self.body.values[v];
        let mut limit = if self.m.w.is_opaque(ty) { 64 } else { CHEAP };
        let is_opening = self.defs[v].filter(|&id| self.body.insts[id].op == Op::OpenDyn);
        if let Some(id) = self.defs[v]
            && is_opening.is_none()
        {
            self.reopen(ty, id)?;
        }
        let new = match self.defs[v] {
            // The box is kept, and this only looks into it.
            Some(id) if is_opening.is_some() => {
                let b = self.value(self.body.args(id)[0])?;
                self.m.b.val(Op::OpenDyn, 0, &[b], ty)
            }
            // What is kept is not made again: its arguments may be gone.
            Some(id)
                if !self.slot_of.contains_key(&What::Value(v))
                    && self.is_cheap(Val::value(v), &mut limit) =>
            {
                let i = self.body.insts[id];
                let mut args = List::new();
                for &a in self.body.args(id) {
                    args.push(self.value(a)?);
                }
                self.m.b.val(i.op, i.data, &args, ty)
            }
            _ => {
                let loops = self.places.rounds(self.body, &self.defs, v);
                let a = self.slot(What::Value(v), ty, loops)?;
                let kept = self.m.load(a)?;
                self.m.unboxed(kept, ty)
            }
        };
        let here = self.open.last().copied().unwrap_or(0);
        self.ready.insert(v, (new, here));
        Ok(new)
    }
    /// Whether a value can be computed again with no more than `left` instructions, which counts down.
    fn is_cheap(&self, v: Val, left: &mut u32) -> bool {
        let Some(v) = v.as_value() else {
            return true;
        };
        let is_kept = self.slot_of.contains_key(&What::Value(v));
        let is_ready = self
            .ready
            .get(&v)
            .is_some_and(|(_, r)| self.open.contains(r));
        if is_kept || is_ready {
            return true;
        }
        let Some(id) = self.defs[v] else {
            return false;
        };
        let i = &self.body.insts[id];
        let is_fixed = match i.op {
            // What the host has set does not change while a shader runs.
            Op::Load => {
                let a = self.body.args(id)[0];
                self.m.w.is_opaque(self.body.values[v]) && a.is_const()
            }
            op => {
                op.effect() == Effect::Pure
                    && !op.gives_address()
                    && i.results.len() == 1
                    && i.regions.is_empty()
                    && !is_costly(op)
            }
        };
        if !is_fixed || *left == 0 {
            return false;
        }
        *left -= 1;
        self.body.args(id).iter().all(|&a| self.is_cheap(a, left))
    }
    /// The address in the context for something that is made inside of these loops.
    fn slot(&mut self, what: What, ty: TermId, loops: List<InstId>) -> Res<Val> {
        let n = match self.slot_of.get(&what) {
            Some(&n) => n,
            None => {
                let mut whole = match self.m.w.terms.has_opened(ty) {
                    true => self.m.w.kept_type(ty)?,
                    false => ty,
                };
                for &l in loops.iter().rev() {
                    let n = self.bound(l);
                    whole = self.m.w.array(whole, n);
                }
                let n = self.slots.len() as u32;
                self.slots.push(Slot {
                    whole,
                    loops: loops.clone(),
                });
                self.slot_of.insert(what, n);
                n
            }
        };
        let counters: List<Val> = loops
            .iter()
            .filter_map(|&l| counter(&self.counters, l))
            .collect();
        let slot = self.slots[n as usize].clone();
        Ok(self.m.slot_address(self.context, n, &slot, &counters))
    }
    /// The most repetitions of a loop.
    fn bound(&mut self, l: InstId) -> TermId {
        let n = TermId(self.body.insts[l].data);
        // An array with a length below zero would count as empty, and what it keeps would get lost.
        if n.0 != 0 && self.m.w.terms.as_int(n).is_some_and(|n| n >= 0) {
            return n;
        }
        if !self.failed {
            let at = self.m.w.sources.token(self.body.insts[l].loc);
            self.m.w.diags.push(
                slag_base::Diag::error(
                    30510,
                    at,
                    "the reverse derivative has to know how often this loop runs at most",
                )
                .help("write '[MaxIters(n)]' in front of the loop"),
            );
        }
        self.failed = true;
        self.m.w.terms.int(1)
    }

    // Instructions.

    fn inst(&mut self, id: InstId) -> Res<()> {
        self.reopen_all(id)?;
        let i = self.body.insts[id];
        let args = List::from(self.body.args(id));
        match i.op {
            Op::If => self.branch(id)?,
            Op::Loop => self.repeat(id)?,
            Op::Load => {
                if let Some(d) = self.take(i.results.at(0))?
                    && let Some(s) = self.shadow(args[0])?
                {
                    self.add_to(s, d)?;
                }
            }
            Op::Store => {
                if !self.activity.is_active_place(args[0]) {
                    return Ok(());
                }
                let Some(s) = self.shadow(args[0])? else {
                    return Ok(());
                };
                let d = self.m.load(s)?;
                self.clear(s)?;
                self.give(args[1], d)?;
            }
            Op::StoreSwizzle => {
                if !self.activity.is_active_place(args[0]) {
                    return Ok(());
                }
                let Some(s) = self.shadow(args[0])? else {
                    return Ok(());
                };
                let whole = match args[0].as_value() {
                    Some(v) => self.m.pointee(self.body.values[v]),
                    None => return Ok(()),
                };
                if !rules::has_parts(&self.m, whole) {
                    return Ok(());
                }
                let ty = match args[1].as_value() {
                    Some(v) => self.body.values[v],
                    None => self.m.ty(args[1])?,
                };
                let all = self.m.load(s)?;
                let d = self.m.b.val(Op::Swizzle, i.data, &[all], ty);
                let zero = self.m.zero(ty);
                self.m.b.emit(Op::StoreSwizzle, i.data, &[s, zero], &[]);
                self.give(args[1], d)?;
            }
            Op::Call => self.call(id)?,
            op if rules::has_rule(op) && i.results.len() == 1 => {
                let r = i.results.at(0);
                let Some(d) = self.take(r)? else {
                    return Ok(());
                };
                if matches!(op, Op::Ddx | Op::Ddy) {
                    self.failed = true;
                    let help = "write 'no_diff' before it, or take the difference of values that the function gets";
                    self.m.env().unsupported(
                        "the reverse derivative of a difference between pixels",
                        help,
                    );
                    return Ok(());
                }
                let mut types = List::new();
                for &a in &args {
                    types.push(match a.as_value() {
                        Some(v) => self.body.values[v],
                        None => self.m.ty(a)?,
                    });
                }
                let wanted: List<bool> = args.iter().map(|&a| self.activity.is_active(a)).collect();
                let ty = self.body.values[r];
                let mut at = At { r: self, id };
                for (n, d) in rules::backward(&mut at, &i, ty, &types, &wanted, d)? {
                    self.give(args[n], d)?;
                }
            }
            _ => {}
        }
        Ok(())
    }
    /// Sets the derivative behind an address to zero.
    fn clear(&mut self, s: Val) -> Res<()> {
        let ty = self.m.ty(s)?;
        let ty = self.m.pointee(ty);
        let zero = self.m.zero_value(ty)?;
        self.m.store(s, zero);
        Ok(())
    }
    fn branch(&mut self, id: InstId) -> Res<()> {
        if !self.activity.is_involved(self.body, id) {
            return Ok(());
        }
        let i = self.body.insts[id];
        let mut ds = List::new();
        for r in i.results.iter() {
            ds.push(self.take(r)?);
        }
        let cond = self.value(self.body.args(id)[0])?;
        let new = self.m.b.begin(Op::If, 0, &[cond], 2, &[]);
        for (n, r) in i.regions.iter().enumerate() {
            self.m.b.open(new, n, &[]);
            self.enter();
            self.prepare(r)?;
            if let Some(end) = self.body.terminator(r) {
                for (&a, d) in self.body.args(end).iter().zip(&ds) {
                    if let Some(d) = *d {
                        self.give(a, d)?;
                    }
                }
            }
            self.region(r)?;
            self.leave();
            self.m.b.jump(Op::Break, new, &[]);
            self.m.b.close();
        }
        Ok(())
    }
    fn repeat(&mut self, id: InstId) -> Res<()> {
        if !self.activity.is_involved(self.body, id) {
            return Ok(());
        }
        let i = self.body.insts[id];
        let int = TermId::scalar(Scalar::I32);
        let times = self.bound(id);
        let loops = self.places.loops[self.places.insts[id]].clone();
        let a = self.slot(What::Count(id), int, loops)?;
        let n = self.m.load(a)?;
        let left = self.m.var(int);
        self.m.store(left, n);
        let new = self.m.b.begin(Op::Loop, times.0, &[], 2, &[]);
        self.m.b.set_flags(new, i.flags & !WRITTEN_OUT);
        self.m.b.open(new, 0, &[]);
        let n = self.m.load(left)?;
        let zero = self.m.int(0);
        let more = self.m.op(Op::Gt, &[n, zero], TermId::BOOL);
        let test = self.m.b.begin(Op::If, 0, &[more], 2, &[]);
        for (side, to) in [(0, test), (1, new)] {
            self.m.b.open(test, side, &[]);
            self.m.b.jump(Op::Break, to, &[]);
            self.m.b.close();
        }
        let n = self.m.load(left)?;
        let one = self.m.int(1);
        let n = self.m.sub(n, one, int);
        self.m.store(left, n);
        self.enter();
        self.counters.push((id, n));
        let r = i.regions.at(0);
        self.prepare(r)?;
        self.region(r)?;
        self.counters.pop();
        self.leave();
        self.m.b.jump(Op::Continue, new, &[]);
        self.m.b.close();
        self.m.b.open(new, 1, &[]);
        self.m.b.jump(Op::Next, new, &[]);
        self.m.b.close();
        Ok(())
    }
    fn call(&mut self, id: InstId) -> Res<()> {
        let i = self.body.insts[id];
        let args = List::from(self.body.args(id));
        let info = self.activity.calls[&id].clone();
        if info.is_constant || !self.activity.is_involved(self.body, id) {
            let is_zero = self.m.env().is_trivial(info.func)?;
            for (p, &a) in info.shape.params.iter().zip(&args) {
                // What the function has written over does not matter any more.
                let is_over = p.pass == Pass::Out || p.pass == Pass::InOut && is_zero;
                if is_over && let Some(s) = self.shadow(a)? {
                    self.clear(s)?;
                }
            }
            return Ok(());
        }
        if let Some(by) = self.m.w.custom(Custom::Backward, info.func)? {
            return self.call_given(id, &info, by);
        }
        // Only the type inside of a value of an interface says what the function keeps.
        let is_open = self.m.w.terms.has_opened(info.func);
        let kept = if is_open {
            self.m.w.context_of(info.func)
        } else {
            let Some(split) = self.m.env().split(info.func, i.loc)? else {
                self.failed = true;
                return Ok(());
            };
            split.context
        };
        let loops = self.places.loops[self.places.insts[id]].clone();
        let mut given = List::new();
        // The variables that collect the derivatives of values.
        let mut back = List::new();
        for (p, &a) in info.shape.params.iter().zip(&args) {
            let Some(d) = p.dual else {
                continue;
            };
            let shadow = match p.pass {
                Pass::In => None,
                _ => self.shadow(a)?,
            };
            if let Some(s) = shadow {
                given.push(s);
                continue;
            }
            let v = self.m.var(d.ty);
            let zero = self.m.zero_value(d.ty)?;
            self.m.store(v, zero);
            given.push(v);
            if p.pass == Pass::In {
                back.push((a, v));
            }
        }
        if let Some(d) = info.shape.result.dual {
            let sum = match i.results.first() {
                Some(r) => self.take(r)?,
                None => None,
            };
            given.push(match sum {
                Some(d) => d,
                None => self.m.zero_value(d.ty)?,
            });
        }
        let mut context = self.slot(What::Call(id), kept, loops)?;
        if is_open {
            let v = self.m.load(context)?;
            let v = self.m.unboxed(v, kept);
            context = self.m.var(kept);
            self.m.store(context, v);
        }
        let mut all = List::from([context]);
        all.extend(given);
        let f = self.m.w.derive(Derived::Propagate, info.func)?;
        self.m.b.emit(Op::Call, f.0, &all, &[]);
        for (a, v) in back {
            if self.activity.is_active(a) {
                let d = self.m.load(v)?;
                self.give(a, d)?;
            }
        }
        for (p, &a) in info.shape.params.iter().zip(&args) {
            if p.pass == Pass::Out
                && let Some(s) = self.shadow(a)?
            {
                self.clear(s)?;
            }
        }
        Ok(())
    }
}

impl Reverse<'_, '_> {
    /// Goes back through a call with a function that the program gives for that.
    ///
    /// It takes the arguments of the call itself, so these are kept in place of a context.
    fn call_given(&mut self, id: InstId, info: &CallInfo, by: TermId) -> Res<()> {
        let args = List::from(self.body.args(id));
        let loops = self.places.loops[self.places.insts[id]].clone();
        let passes = given::passes(&mut self.m.env(), Derived::Backward, info.func, by)?;
        let mut passes = passes.iter().copied();
        let mut given = List::new();
        let mut back = List::new();
        for (n, (p, &a)) in info.shape.params.iter().zip(&args).enumerate() {
            let shadow = match (p.dual, p.pass) {
                (None, _) | (_, Pass::In) => None,
                _ => self.shadow(a)?,
            };
            if p.pass == Pass::Out {
                let Some(d) = p.dual else {
                    continue;
                };
                passes.next();
                given.push(match shadow {
                    Some(s) => self.m.load(s)?,
                    None => self.m.zero_value(d.ty)?,
                });
                if let Some(s) = shadow {
                    self.clear(s)?;
                }
                continue;
            }
            if p.pass == Pass::Ref && p.dual.is_none() {
                // The derivative may change what the reference leads to, so it cannot get a copy.
                if a.as_value().is_some() {
                    let what = "a derivative given for a function that takes a reference to something else than a global variable";
                    self.m.env().unsupported(
                        what,
                        "pass a global variable, or let the function take the value as 'inout'",
                    );
                }
                passes.next();
                given.push(a);
                continue;
            }
            let mut v = if p.pass == Pass::In {
                self.value(a)?
            } else {
                let at = self.slot(What::Argument(id, n as u32), p.ty, loops.clone())?;
                let kept = self.m.load(at)?;
                self.m.unboxed(kept, p.ty)
            };
            let mut ty = p.ty;
            if let Some(dual) = p.dual {
                let d = match shadow {
                    Some(s) if p.pass == Pass::InOut => self.m.load(s)?,
                    _ => self.m.zero_value(dual.ty)?,
                };
                ty = dual.pair;
                v = self.m.pair(v, d, dual)?;
            }
            let pass = passes.next().unwrap_or(Pass::In);
            if pass == Pass::In {
                given.push(v);
                continue;
            }
            let place = self.m.var(ty);
            self.m.store(place, v);
            given.push(place);
            if let Some(d) = p.dual
                && pass != Pass::ConstRef
            {
                back.push((place, d.ty, p.pass, a, shadow));
            }
        }
        if let Some(d) = info.shape.result.dual {
            let sum = match self.body.insts[id].results.first() {
                Some(r) => self.take(r)?,
                None => None,
            };
            given.push(match sum {
                Some(d) => d,
                None => self.m.zero_value(d.ty)?,
            });
        }
        self.m.run(by, &given)?;
        for (place, ty, pass, a, shadow) in back {
            let at = self.m.field_ptr(place, 1, ty);
            let d = self.m.load(at)?;
            match shadow {
                Some(s) if pass == Pass::InOut => self.m.store(s, d),
                Some(s) => self.add_to(s, d)?,
                None => self.give(a, d)?,
            }
        }
        Ok(())
    }
}

/// Instructions that are not computed twice.
fn is_costly(op: Op) -> bool {
    matches!(
        op,
        Op::MatMul
            | Op::Inverse
            | Op::Determinant
            | Op::Pow
            | Op::Exp
            | Op::Exp2
            | Op::Exp10
            | Op::Log
            | Op::Log2
            | Op::Log10
            | Op::Sin
            | Op::Cos
            | Op::Tan
            | Op::Asin
            | Op::Acos
            | Op::Atan
            | Op::Atan2
            | Op::Sinh
            | Op::Cosh
            | Op::Tanh
            | Op::Asinh
            | Op::Acosh
            | Op::Atanh
            | Op::TanhSlope
    )
}

impl Make<'_> {
    fn slot_address(&mut self, context: Val, n: u32, slot: &Slot, counters: &[Val]) -> Val {
        let mut ty = slot.whole;
        let mut a = self.field_ptr(context, n, ty);
        for &c in counters {
            ty = self.w.as_array(ty).map_or(TermId::ERROR, |(e, _)| e);
            let at = self.address_type(ty);
            a = self.op(Op::ElemPtr, &[a, c], at);
        }
        a
    }
}

/// Writes the function that keeps what the way back needs.
struct Apply<'x> {
    activity: &'x Activity,
    slots: &'x [Slot],
    slot_of: &'x Map<What, u32>,
    places: &'x Places,
    context: TermId,
}

struct Applying<'a, 'b, 'x> {
    m: Make<'a>,
    old: Old<'b>,
    plan: &'x Apply<'x>,
    context: Val,
    /// The variable that counts the repetitions of each loop that is open.
    counters: List<(InstId, Val)>,
}

impl Apply<'_> {
    fn write(&self, env: &mut Env<'_>, f: &GenericFunc) -> Res<GenericFunc> {
        let mut types: List<TermId> = f.body.params().iter().map(|v| f.body.values[v]).collect();
        types.push(env.w.terms.add(Term::Mode {
            pass: Pass::Ref,
            ty: self.context,
        }));
        let mut params = f.params.clone();
        params.push(GenericParam {
            name: env.w.names.add("context"),
            loc: Loc::NONE,
            pass: Pass::Out,
            ty: self.context,
        });
        let mut m = Make::new(env.again(), &types);
        m.b.loc = f.span.start;
        let context = m.b.param(types.len() - 1);
        let mut a = Applying {
            m,
            old: Old::new(&f.body),
            plan: self,
            context,
            counters: List::new(),
        };
        let zeroed = super::zeroed::find(f);
        for (i, v) in f.body.params().iter().enumerate() {
            let new = a.m.b.param(i);
            if zeroed.contains(&v) {
                a.m.start_with_zeros(new)?;
            }
            a.old.map(&mut a.m, v, new);
            a.keep(What::Value(v), new)?;
        }
        a.region(f.body.root)?;
        Ok(GenericFunc {
            params,
            result: f.result,
            body: a.m.b.finish(),
            span: f.span,
        })
    }
}

impl Applying<'_, '_, '_> {
    /// The address for something in the context, if the way back asks for it.
    fn slot(&mut self, what: What) -> Res<Option<Val>> {
        let Some(&n) = self.plan.slot_of.get(&what) else {
            return Ok(None);
        };
        let slot = &self.plan.slots[n as usize];
        let mut counters = List::new();
        for &l in &slot.loops {
            if let Some(c) = counter(&self.counters, l) {
                counters.push(self.m.load(c)?);
            }
        }
        Ok(Some(self.m.slot_address(self.context, n, slot, &counters)))
    }
    fn keep(&mut self, what: What, v: Val) -> Res<()> {
        if let Some(a) = self.slot(what)? {
            let v = self.m.boxed(v)?;
            self.m.store(a, v);
        }
        Ok(())
    }
    fn region(&mut self, r: RegionId) -> Res<()> {
        for &id in self.old.body.insts_of(r) {
            self.inst(id)?;
        }
        Ok(())
    }
    fn inst(&mut self, id: InstId) -> Res<()> {
        self.m.step()?;
        let i = self.old.body.insts[id];
        self.m.b.loc = i.loc;
        match i.op {
            Op::Loop => return self.repeat(id),
            Op::If => {
                let new = self.old.begin(&mut self.m, id, &[]);
                for (n, r) in i.regions.iter().enumerate() {
                    self.m.b.open(new, n, &[]);
                    self.region(r)?;
                    self.m.b.close();
                }
                self.old.map_results(&mut self.m, id, new);
            }
            Op::Break | Op::Continue | Op::Next => {
                let args = self.old.args(id);
                let to = self.old.target(i.data);
                self.m.b.jump(i.op, to, &args);
            }
            Op::Call => {
                for (n, &a) in self.old.body.args(id).iter().enumerate() {
                    if let Some(at) = self.slot(What::Argument(id, n as u32))? {
                        let a = self.old.val(a);
                        let v = self.m.load(a)?;
                        let v = self.m.boxed(v)?;
                        self.m.store(at, v);
                    }
                }
                let Some(context) = self.slot(What::Call(id))? else {
                    self.call_itself(id)?;
                    return self.keep_results(id);
                };
                let CallInfo { func, .. } = self.plan.activity.calls[&id];
                let f = self.m.w.derive(Derived::Apply, func)?;
                let mut args = self.old.args(id);
                let is_open = self.m.w.terms.has_opened(func);
                let place = match is_open {
                    true => {
                        let ty = self.m.w.context_of(func);
                        self.m.var(ty)
                    }
                    false => context,
                };
                args.push(place);
                let types = self.old.result_types(id);
                let new = self.m.b.emit(Op::Call, f.0, &args, &types);
                self.old.map_results(&mut self.m, id, new);
                if is_open {
                    let v = self.m.load(place)?;
                    let v = self.m.boxed(v)?;
                    self.m.store(context, v);
                }
            }
            _ => _ = self.old.copy(&mut self.m, id),
        }
        self.keep_results(id)
    }
    /// Calls the function that the program names, which takes pointers without their derivatives.
    fn call_itself(&mut self, id: InstId) -> Res<()> {
        let info = &self.plan.activity.calls[&id];
        let shape = self.m.env().shape(info.func)?;
        if info.is_constant || !shape.has_pointers() {
            self.old.copy(&mut self.m, id);
            return Ok(());
        }
        let mut args = self.old.args(id);
        for (a, p) in args.iter_mut().zip(&shape.params) {
            if !p.is_pointer() {
                continue;
            }
            *a = match p.pass {
                Pass::In => self.m.b.val(Op::Field, 0, &[*a], p.ty),
                _ => self.m.field_ptr(*a, 0, p.ty),
            };
        }
        if shape.gives_pointer() {
            let mut env = self.m.env();
            let what = "a pointer to derivatives that comes from a function whose derivative is given by the program";
            let help = "take the pointer as a parameter";
            env.unsupported(what, help);
        }
        let types = self.old.result_types(id);
        let new = self.m.b.emit(Op::Call, info.func.0, &args, &types);
        self.old.map_results(&mut self.m, id, new);
        Ok(())
    }
    fn keep_results(&mut self, id: InstId) -> Res<()> {
        // What the start of a loop computes before the test is not made in every repetition, so it is kept behind the test.
        if self.is_before_test(id) {
            return Ok(());
        }
        for r in self.old.body.insts[id].results.iter() {
            let v = self.old.val(Val::value(r));
            self.keep(What::Value(r), v)?;
        }
        Ok(())
    }
    fn is_before_test(&self, id: InstId) -> bool {
        let body = self.old.body;
        let region = self.plan.places.insts[id];
        let Some(&l) = self.plan.places.loops[region].last() else {
            return false;
        };
        if body.insts[l].regions.at(0) != region {
            return false;
        }
        let all = body.insts_of(region);
        let test = test_place(body, l);
        all.iter().take(test).any(|&i| i == id)
    }
    fn repeat(&mut self, id: InstId) -> Res<()> {
        let body = self.old.body;
        let i = body.insts[id];
        let int = TermId::scalar(Scalar::I32);
        let is_counted = self.plan.slot_of.contains_key(&What::Count(id));
        if is_counted {
            let n = self.m.var(int);
            let zero = self.m.int(0);
            self.m.store(n, zero);
            self.counters.push((id, n));
        }
        let new = self.old.begin(&mut self.m, id, &[]);
        self.m.b.open(new, 0, &[]);
        let all = body.insts_of(i.regions.at(0));
        let test = test_place(body, id);
        for (n, &inner) in all.iter().enumerate() {
            if body.insts[inner].op == Op::Continue
                && let Some(c) = counter(&self.counters, id)
            {
                let old = self.m.load(c)?;
                let one = self.m.int(1);
                let next = self.m.add(old, one, int);
                self.m.store(c, next);
            }
            self.inst(inner)?;
            if n == test {
                for &early in &all[..test] {
                    for r in body.insts[early].results.iter() {
                        let v = self.old.val(Val::value(r));
                        self.keep(What::Value(r), v)?;
                    }
                }
            }
        }
        self.m.b.close();
        self.m.b.open(new, 1, &[]);
        self.region(i.regions.at(1))?;
        self.m.b.close();
        if is_counted && let Some((_, c)) = self.counters.pop() {
            let n = self.m.load(c)?;
            self.keep(What::Count(id), n)?;
        }
        Ok(())
    }
}
fn counter(open: &[(InstId, Val)], l: InstId) -> Option<Val> {
    open.iter().find(|(i, _)| *i == l).map(|&(_, v)| v)
}
/// The place of the test in the first region of a loop.
fn test_place(body: &Body<Generic>, l: InstId) -> usize {
    let is_test = |&i: &InstId| {
        body.insts[i].op == Op::If
            && body.insts[i].regions.iter().any(|r| {
                body.terminator(r)
                    .is_some_and(|t| body.insts[t].op == Op::Break && body.insts[t].data == l.0)
            })
    };
    body.insts_of(body.insts[l].regions.at(0))
        .iter()
        .position(is_test)
        .unwrap_or(0)
}
