//! The body of a function for one set of generic arguments, still with terms as types.
//!
//! Derivatives are taken from this form: every type in it is known, so it is known which values have a derivative.

use super::make::Make;
use super::{Diff, Env};
use slag_base::{List, Shared, Span, Stop};
use slag_ir::*;
use slag_lower::{Bodies, GenericFunc, GenericParam};
use slag_sema::{Res, World};

type Copying<'a> = Copier<'a, Generic, Generic>;

struct Close<'a> {
    w: &'a mut World,
    bodies: &'a mut Bodies,
    d: &'a mut Diff,
    at: Span,
    args: ListId,
    /// Copying cannot stop in the middle, so the reason to stop waits here until the end.
    stop: Option<Stop>,
}

/// Fills in the arguments of a function. `None` for one without a body.
pub(crate) fn closed(env: Env<'_>, sym: Sym, args: ListId) -> Res<Option<Shared<GenericFunc>>> {
    let Env { w, bodies, d, at } = env;
    let Some(f) = bodies.get(w, sym)? else {
        return Ok(None);
    };
    let mut params = List::new();
    for p in f.params.iter() {
        params.push(GenericParam {
            ty: w.fill(p.ty, args)?,
            ..*p
        });
    }
    let result = w.fill(f.result, args)?;
    let mut c = Close {
        w,
        bodies,
        d,
        at,
        args,
        stop: None,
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
    Ok(Some(Shared::new(GenericFunc {
        params,
        result,
        body,
        span: f.span,
    })))
}

impl Close<'_> {
    fn caught<T>(&mut self, r: Res<T>) -> Option<T> {
        match r {
            Ok(x) => Some(x),
            Err(stop) => {
                self.stop = Some(stop);
                None
            }
        }
    }
    fn fill(&mut self, t: TermId) -> TermId {
        let r = self.w.fill(t, self.args);
        self.caught(r).unwrap_or(TermId::ERROR)
    }
    fn val_type(&mut self, c: &Copying<'_>, v: Val) -> TermId {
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
        let env = Env {
            w: self.w,
            bodies: self.bodies,
            d: self.d,
            at: self.at,
        };
        let mut m = Make::new(env, &[]);
        core::mem::swap(&mut m.b, &mut c.out);
        let r = f(&mut m);
        core::mem::swap(&mut m.b, &mut c.out);
        self.caught(r)
    }
    /// A call that turns out to be a single instruction.
    fn instruction(&mut self, c: &mut Copying<'_>, id: InstId, sym: Sym, (op, data): (Op, u32)) {
        let args = c.vals(c.src.args(id), self);
        let r = slag_lower::passes(self.w, sym, args.len());
        let Some(passes) = self.caught(r) else {
            return;
        };
        let old = c.src.insts[id].results;
        let mut results: List<TermId> = old.iter().map(|r| self.fill(c.src.values[r])).collect();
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
        if own == 1 && outs.is_empty() && super::rules::has_definition(op) {
            let ty = results[0];
            let v = self.with_make(c, |m| super::rules::define(m, op, &plain, ty));
            c.map(
                old.at(0),
                v.flatten().unwrap_or(Val::constant(TermId::ERROR)),
            );
            return;
        }
        let new = c.out.emit(op, data, &plain, &results);
        c.out.set_flags(new, c.src.insts[id].flags);
        for (o, n) in old.iter().zip(c.out.results(new).iter()) {
            c.map(o, Val::value(n));
        }
        for (i, a) in outs.into_iter().enumerate() {
            let v = c.out.result(new, own + i);
            c.out.emit(Op::Store, 0, &[a, v], &[]);
        }
    }
}

impl Edit<Generic, Generic> for Close<'_> {
    fn ty(&mut self, t: TermId) -> TermId {
        self.fill(t)
    }
    fn constant(&mut self, t: TermId) -> Val {
        Val::constant(self.fill(t))
    }
    fn callee(&mut self, f: TermId) -> TermId {
        self.fill(f)
    }
    fn inst(&mut self, c: &mut Copying<'_>, id: InstId) -> bool {
        self.w.meter.work(1);
        let i = c.src.insts[id];
        match i.op {
            Op::Call => {
                let func = self.fill(TermId(i.data));
                let Term::Ref { sym, .. } = self.w.terms.get(func) else {
                    return false;
                };
                let Some(&op) = self.w.ops.get(&sym) else {
                    return false;
                };
                self.instruction(c, id, sym, op);
                true
            }
            // The other side may only make sense for other arguments, for which a constraint holds.
            Op::If => {
                let args = c.vals(c.src.args(id), self);
                let known = args[0].as_const().and_then(|t| self.w.terms.as_int(t));
                let Some(cond) = known else {
                    return false;
                };
                let results: List<TermId> = i
                    .results
                    .iter()
                    .map(|r| self.fill(c.src.values[r]))
                    .collect();
                let new = c.out.begin(Op::Block, 0, &[], 1, &results);
                c.map_target(id, new);
                c.region_to(id, (cond == 0) as usize, new, 0, self);
                for (o, n) in i.results.iter().zip(c.out.results(new).iter()) {
                    c.map(o, Val::value(n));
                }
                true
            }
            Op::Cast => {
                let args = c.vals(c.src.args(id), self);
                let to = self.fill(c.src.values[i.results.at(0)]);
                let from = self.val_type(c, args[0]);
                if !self.w.same_type(from, to) {
                    return false;
                }
                c.map(i.results.at(0), args[0]);
                true
            }
            op if super::rules::has_definition(op) => {
                let args = c.vals(c.src.args(id), self);
                let ty = self.fill(c.src.values[i.results.at(0)]);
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
