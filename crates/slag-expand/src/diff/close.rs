//! The body of a function for one set of generic arguments, still with terms as types.
//!
//! Derivatives are taken from this form: every type in it is known, so it is known which values have a derivative.

use super::make::Make;
use super::packs::Element;
use super::{Diff, Env};
use slag_base::{List, Name, Shared, Span, Stop, Text, text};
use slag_ir::*;
use slag_lower::{Bodies, GenericFunc, GenericParam};
use slag_sema::{Meaning, Res, Role, World};

pub(super) type Copying<'a> = Copier<'a, Generic, Generic>;

pub(super) struct Close<'a> {
    pub w: &'a mut World,
    bodies: &'a mut Bodies,
    d: &'a mut Diff,
    pub at: Span,
    args: ListId,
    /// The elements for which the `expand` around are copied, the innermost last.
    pub elements: List<Element>,
    /// How many copies the `expand` of this function have made.
    pub copies: u32,
    /// Copying cannot stop in the middle, so the reason to stop waits here until the end.
    stop: Option<Stop>,
    /// How many instructions of the new body have been counted as work.
    counted: usize,
    /// The bytes of the new body, and of the functions that wait for it.
    own: usize,
    around: usize,
}

/// Fills in the arguments of a function. `None` for one without a body.
pub(crate) fn closed(mut env: Env<'_>, sym: Sym, args: ListId) -> Res<Option<Shared<GenericFunc>>> {
    let by = match env.d.has.clone() {
        Some(has) => body_of(&mut env, sym, args, &has)?,
        None => Some(sym),
    };
    let Some(by) = by else {
        env.d.has_failed = true;
        return Ok(None);
    };
    let Env { w, bodies, d, at } = env.again();
    let f = if let Some(func) = w.requirement_of(sym)? {
        Shared::new(calling(w, sym, func)?)
    } else if let Some(f) = bodies.copying(w, by)? {
        f
    } else if w.ops.contains_key(&sym) {
        let func = own_ref(w, sym)?;
        Shared::new(calling(w, sym, func)?)
    } else {
        if !w.is_made(sym) {
            env.report_bodiless(sym)?;
        }
        return Ok(None);
    };
    let mut params = List::new();
    for p in f.params.iter() {
        let ty = w.fill_agreed(p.ty, args)?;
        params.push(GenericParam {
            ty: w.as_tuple(ty),
            ..*p
        });
    }
    let result = w.fill_agreed(f.result, args)?;
    let result = w.as_tuple(result);
    let around = d.around;
    let mut c = Close {
        w,
        bodies,
        d,
        at,
        args,
        elements: List::new(),
        copies: 0,
        stop: None,
        counted: 0,
        own: 0,
        around,
    };
    let mut body = Copier::run(&f.body, &mut c);
    for (_, i) in body.insts.iter_mut() {
        if i.op == Op::Loop && i.data != 0 {
            i.data = c.fill(TermId(i.data)).0;
        }
    }
    if let Some(stop) = c.stop {
        return Err(stop);
    }
    let mut closed = GenericFunc {
        params,
        result,
        body,
        span: f.span,
    };
    super::zeroed::mark(&mut closed);
    Ok(Some(Shared::new(closed)))
}

/// The declaration whose body is differentiated. `None` when no body is for the target, which has been reported.
fn body_of(env: &mut Env<'_>, sym: Sym, args: ListId, has: &Need) -> Res<Option<Sym>> {
    let Some(meaning) = env.w.meaning_for(sym, args, has)? else {
        return Ok(Some(sym));
    };
    env.d.uses_target = true;
    let by = match meaning {
        Meaning::Body(by) => Some(by),
        Meaning::Foreign(by) => {
            crate::targets::report_foreign_body(env.w, by, env.at)?;
            Some(by)
        }
        // A text has no derivative, but the body that it replaces on this target has one.
        Meaning::Text(..) | Meaning::Instruction(..) => {
            let by = env.w.common_body(sym)?;
            if by.is_none() {
                let name = text!("{}", env.w.name_in_program(sym));
                let help = "give it a derivative with '[ForwardDerivative(...)]' or '[BackwardDerivative(...)]'";
                env.unsupported(
                    text!("the derivative of '{name}', which is only code of the target"),
                    help,
                );
                return Ok(None);
            }
            by
        }
        Meaning::Nothing => None,
    };
    if by.is_none() {
        crate::targets::report_other_target(env.w, sym, env.at)?;
    }
    Ok(by)
}

/// A function with its own parameters as arguments.
fn own_ref(w: &mut World, sym: Sym) -> Res<TermId> {
    let g = w.generics(sym)?;
    let n = w.generics_table[g].params.len() as u32;
    let args = w.terms.identity(n);
    Ok(w.terms.add(Term::Ref { sym, args }))
}
/// A body for a function that has none. All it does is call `func` with its parameters.
fn calling(w: &mut World, sym: Sym, func: TermId) -> Res<GenericFunc> {
    let sig = w.sig(sym)?;
    let result = w.sig_table[sig].result;
    let mut params = List::new();
    let mut types = List::new();
    for p in w.passed_params(sym)? {
        let (pass, ty) = (p.pass, p.ty);
        types.push(match pass {
            Pass::In => ty,
            _ => w.terms.add(Term::Mode { pass, ty }),
        });
        params.push(GenericParam {
            name: p.name,
            loc: p.span.start,
            pass,
            ty,
        });
    }
    let span = w.syms[sym].span;
    let mut b: Builder<Generic> = Builder::new(&types);
    b.loc = span.start;
    let given: List<Val> = (0..params.len()).map(|i| b.param(i)).collect();
    if result == TermId::VOID {
        b.emit(Op::Call, func.0, &given, &[]);
        b.emit(Op::Return, 0, &[], &[]);
    } else {
        let v = b.val(Op::Call, func.0, &given, result);
        b.emit(Op::Return, 0, &[v], &[]);
    }
    Ok(GenericFunc {
        params,
        result,
        body: b.finish(),
        span,
    })
}

/// What a call through an interface hides.
enum Hidden {
    /// The requirement is not differentiable, so no derivative goes through the call.
    All,
    Some {
        params: List<bool>,
        passes: List<Pass>,
        result: bool,
    },
}

impl Close<'_> {
    /// Whether the function has to end here, because the host allows no more work or no more memory.
    fn is_over(&mut self, c: &Copying<'_>) -> bool {
        let made = c.out.body().insts.len();
        self.w.meter.work(1 + made.saturating_sub(self.counted));
        self.counted = made;
        self.own = c.out.body().bytes();
        if self.w.meter.is_due() {
            super::weigh(self.w, self.bodies, self.d, self.around + self.own);
        }
        let over = self.w.meter.check();
        self.stop = self.stop.or(over.err());
        over.is_err()
    }
    pub fn caught<T>(&mut self, r: Res<T>) -> Option<T> {
        match r {
            Ok(x) => Some(x),
            Err(stop) => {
                self.stop = Some(stop);
                None
            }
        }
    }
    pub fn fill(&mut self, t: TermId) -> TermId {
        let r = self.w.fill_agreed(t, self.args);
        let t = self.caught(r).unwrap_or(TermId::ERROR);
        self.at_element(t)
    }
    fn fill_callee(&mut self, func: TermId) -> TermId {
        let r = self.w.fill_callee(func, self.args);
        let func = self.caught(r).unwrap_or(TermId::ERROR);
        self.at_element(func)
    }
    pub fn val_type(&mut self, c: &Copying<'_>, v: Val) -> TermId {
        match v.as_value() {
            Some(v) => c.out.ty(v),
            None => {
                let r = super::make::const_type(self.w, v.as_const().unwrap_or(TermId::ERROR));
                self.caught(r).unwrap_or(TermId::ERROR)
            }
        }
    }
    /// Runs code that needs the helpers of [`Make`] on the body under construction.
    fn with_make<T>(
        &mut self,
        c: &mut Copying<'_>,
        f: impl FnOnce(&mut Make<'_>) -> Res<T>,
    ) -> Option<T> {
        let mut m = Make::new(self.env(), &[]);
        core::mem::swap(&mut m.b, &mut c.out);
        let r = f(&mut m);
        core::mem::swap(&mut m.b, &mut c.out);
        self.caught(r)
    }
    /// Which parameters, and lastly the result, have a derivative that a caller through an interface cannot see.
    ///
    /// The requirement says what callers know. Its `This` need not be differentiable although the type is.
    /// `None` when the callers see everything.
    fn hidden(&mut self, callee: TermId, func: TermId) -> Res<Option<Hidden>> {
        let req = match self.w.terms.get(callee) {
            Term::Proj { req, .. } => req,
            // The type of a parameter that takes a function promises no derivative.
            Term::Param(_) => return Ok(Some(Hidden::All)),
            _ => return Ok(None),
        };
        if !self.w.kind(req).is_callable() {
            return Ok(None);
        }
        if !self.w.is_differentiable(req)? {
            let shows = match self.w.terms.get(func) {
                Term::Ref { sym, .. } => self.w.takes_place_of(req, sym)?,
                _ => false,
            };
            return Ok((!shows).then_some(Hidden::All));
        }
        let cx = self.w.generics(req)?;
        let mut roles = List::new();
        for p in self.w.passed_params(req)? {
            roles.push(self.w.role(cx, p.ty, p.no_diff)?);
        }
        let sig = self.w.sig(req)?;
        let (result, no_diff) = {
            let s = &self.w.sig_table[sig];
            (s.result, s.no_diff_result)
        };
        let result = self.w.role(cx, result, no_diff)? == Role::Plain;
        let func = self.w.through(func)?;
        let shape = self.env().shape(func)?;
        let params: List<bool> = roles
            .iter()
            .zip(&shape.params)
            .map(|(r, p)| *r == Role::Plain && p.dual.is_some())
            .collect();
        let result = result && shape.result.dual.is_some();
        if !result && !params.iter().any(|&h| h) {
            return Ok(None);
        }
        let passes = shape.params.iter().map(|p| p.pass).collect();
        Ok(Some(Hidden::Some {
            params,
            passes,
            result,
        }))
    }
    /// The same value without its derivative.
    fn plain(&mut self, c: &mut Copying<'_>, v: Val) -> Val {
        let ty = self.val_type(c, v);
        let new = c.out.emit(Op::Cast, 0, &[v], &[ty]);
        c.out.set_flags(new, flags::NO_DIFF);
        c.out.result(new, 0)
    }
    /// A call through an interface that hides some derivatives. `callee` is a function or an instruction.
    fn call_hidden(&mut self, c: &mut Copying<'_>, id: InstId, func: TermId, h: &Hidden) {
        let mut args = c.vals(c.src.args(id), self);
        let mut back = List::new();
        let hides_result = match h {
            Hidden::All => false,
            Hidden::Some {
                params,
                passes,
                result,
            } => {
                for (i, (&hides, &pass)) in params.iter().zip(passes).enumerate() {
                    if !hides {
                        continue;
                    }
                    if pass == Pass::In {
                        args[i] = self.plain(c, args[i]);
                        continue;
                    }
                    let a = args[i];
                    let at = self.val_type(c, a);
                    let Term::Mode { ty, .. } = self.w.terms.get(at) else {
                        continue;
                    };
                    let place = c.out.emit(Op::Var, 0, &[], &[at]);
                    let place = c.out.result(place, 0);
                    if pass != Pass::Out {
                        let v = c.out.val(Op::Load, 0, &[a], ty);
                        let v = self.plain(c, v);
                        c.out.emit(Op::Store, 0, &[place, v], &[]);
                    }
                    args[i] = place;
                    if pass != Pass::ConstRef {
                        back.push((a, place, ty));
                    }
                }
                *result
            }
        };
        let old = c.src.insts[id];
        let types: List<TermId> = old
            .results
            .iter()
            .map(|r| self.ty(c.src.values[r]))
            .collect();
        let hides_all = matches!(h, Hidden::All);
        let op = match self.w.terms.get(func) {
            Term::Ref { sym, .. } if !hides_all => self.w.ops.get(&sym).map(|&op| (sym, op)),
            _ => None,
        };
        if let Some((sym, op)) = op {
            self.instruction(c, id, sym, &args, op);
        } else {
            let new = c.out.emit(Op::Call, func.0, &args, &types);
            let more = if hides_all { flags::NO_DIFF } else { 0 };
            c.out.set_flags(new, old.flags | more);
            for (o, n) in old.results.iter().zip(c.out.results(new).iter()) {
                c.map(o, Val::value(n));
            }
        }
        if hides_result {
            for r in old.results.iter() {
                let v = c.vals(&[Val::value(r)], self)[0];
                let v = self.plain(c, v);
                c.map(r, v);
            }
        }
        for (a, place, ty) in back {
            let v = c.out.val(Op::Load, 0, &[place], ty);
            let v = self.plain(c, v);
            c.out.emit(Op::Store, 0, &[a, v], &[]);
        }
    }
    pub fn env(&mut self) -> Env<'_> {
        self.d.around = self.around + self.own;
        Env {
            w: self.w,
            bodies: self.bodies,
            d: self.d,
            at: self.at,
        }
    }
    /// A call that turns out to be a single instruction.
    fn instruction(
        &mut self,
        c: &mut Copying<'_>,
        id: InstId,
        sym: Sym,
        args: &[Val],
        (op, data): (Op, u32),
    ) {
        let args = &self.spread_args(c, sym, args)[..];
        let r = slag_lower::passes(self.w, sym, args.len());
        let Some(passes) = self.caught(r) else {
            return;
        };
        let old = c.src.insts[id].results;
        let mut results: List<TermId> = old.iter().map(|r| self.ty(c.src.values[r])).collect();
        let own = results.len();
        let mut plain = List::new();
        let mut outs: List<Val> = List::new();
        for (&a, p) in args.iter().zip(passes) {
            if p != Pass::Out {
                plain.push(a);
                continue;
            }
            // The instruction gives this value as a further result.
            let t = self.val_type(c, a);
            if let Term::Mode { ty, .. } = self.w.terms.get(t) {
                results.push(ty);
                outs.push(a);
            }
        }
        if let (Op::BitCast, &[a], &[to]) = (op, &plain[..], &results[..]) {
            // A value can only be cast to its own type without losing its derivative, and there it stays what it is.
            let from = self.val_type(c, a);
            if self.w.same_type(from, to) {
                c.map(old.at(0), a);
                return;
            }
        }
        let from = plain.first().map(|&a| self.val_type(c, a));
        let r = slag_lower::is_flat(self.w, sym, op, from, results.first().copied());
        let is_flat = self.caught(r).unwrap_or(false);
        if own == 1 && outs.is_empty() && !is_flat && super::rules::has_definition(op) {
            let ty = results[0];
            let v = self.with_make(c, |m| super::rules::define(m, op, &plain, ty));
            c.map(
                old.at(0),
                v.flatten().unwrap_or(Val::constant(TermId::ERROR)),
            );
            return;
        }
        let new = c.out.emit(op, data, &plain, &results);
        let more = if is_flat { flags::FLAT } else { 0 };
        c.out.set_flags(new, c.src.insts[id].flags | more);
        for (o, n) in old.iter().zip(c.out.results(new).iter()) {
            c.map(o, Val::value(n));
        }
        for (i, a) in outs.into_iter().enumerate() {
            let v = c.out.result(new, own + i);
            c.out.emit(Op::Store, 0, &[a, v], &[]);
        }
    }
}

impl Close<'_> {
    /// Puts something into the place of code whose derivative nobody knows, which is reported if it is still there in the end.
    fn underived(&mut self, c: &mut Copying<'_>, id: InstId, name: &str, text: &str) {
        let i = c.src.insts[id];
        let op = match i.op {
            Op::NativeRead => Op::NativeRead,
            _ => Op::Native,
        };
        let types: List<TermId> = i.results.iter().map(|r| self.ty(c.src.values[r])).collect();
        let code = Native {
            name,
            text,
            ..Native::default()
        };
        let data = self.w.names.add(&code.write()).0;
        let new = c.out.emit(op, data, &[], &types);
        for (o, n) in i.results.iter().zip(c.out.results(new).iter()) {
            c.map(o, Val::value(n));
        }
    }
}

impl Edit<Generic, Generic> for Close<'_> {
    fn ty(&mut self, t: TermId) -> TermId {
        let t = self.fill(t);
        self.w.as_tuple(t)
    }
    fn constant(&mut self, t: TermId) -> Val {
        Val::constant(self.fill(t))
    }
    fn callee(&mut self, f: TermId) -> TermId {
        self.fill_callee(f)
    }
    fn inst(&mut self, c: &mut Copying<'_>, id: InstId) -> bool {
        if self.is_over(c) {
            // Nobody sees what is here, but it has to be a function until its end.
            c.out.emit(Op::Unreachable, 0, &[], &[]);
            return true;
        }
        let i = c.src.insts[id];
        if self.packs(c, id) {
            return true;
        }
        match i.op {
            // Nobody knows the derivative of a text, and a branch that the target never takes may have one.
            Op::Native | Op::NativeRead => {
                let data = Text::from(self.w.name(Name(i.data)));
                let name = Native::read(&data).unwrap_or_default().name;
                self.underived(c, id, name, Native::UNDERIVED);
                true
            }
            Op::Asm => {
                let has_place = c.src.args(id).iter().any(|a| {
                    a.as_value().is_some_and(|v| {
                        matches!(self.w.terms.get(c.src.values[v]), Term::Mode { .. })
                    })
                });
                if has_place {
                    self.underived(c, id, "", Native::UNDERIVED_BLOCK);
                }
                has_place
            }
            Op::Call => {
                let callee = TermId(i.data);
                let func = self.fill_callee(callee);
                let hidden = self.hidden(callee, func);
                if let Some(h) = self.caught(hidden).flatten() {
                    self.call_hidden(c, id, func, &h);
                    return true;
                }
                let Term::Ref { sym, .. } = self.w.terms.get(func) else {
                    return false;
                };
                let Some(&op) = self.w.ops.get(&sym) else {
                    return false;
                };
                let args = c.vals(c.src.args(id), self);
                self.instruction(c, id, sym, &args, op);
                true
            }
            // The other side may only make sense for other arguments, for which a constraint holds.
            Op::If => {
                let args = c.vals(c.src.args(id), self);
                let known = args[0].as_const().and_then(|t| self.w.terms.as_int(t));
                let Some(cond) = known else {
                    return false;
                };
                let results: List<TermId> =
                    i.results.iter().map(|r| self.ty(c.src.values[r])).collect();
                let new = c.out.begin(Op::Block, 0, &[], 1, &results);
                c.map_target(id, new);
                c.region_to(id, (cond == 0) as usize, new, 0, self);
                for (o, n) in i.results.iter().zip(c.out.results(new).iter()) {
                    c.map(o, Val::value(n));
                }
                true
            }
            Op::Cast | Op::BitCast | Op::Reinterpret => {
                let args = c.vals(c.src.args(id), self);
                let to = self.ty(c.src.values[i.results.at(0)]);
                let from = self.val_type(c, args[0]);
                if !self.w.same_type(from, to) || i.flags & flags::NO_DIFF != 0 {
                    return false;
                }
                c.map(i.results.at(0), args[0]);
                true
            }
            op if super::rules::has_definition(op) && i.flags & flags::FLAT == 0 => {
                let args = c.vals(c.src.args(id), self);
                let ty = self.ty(c.src.values[i.results.at(0)]);
                let v = self.with_make(c, |m| super::rules::define(m, op, &args, ty));
                c.map(
                    i.results.at(0),
                    v.flatten().unwrap_or(Val::constant(TermId::ERROR)),
                );
                true
            }
            _ => false,
        }
    }
}
