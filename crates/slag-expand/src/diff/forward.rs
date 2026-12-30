//! Forward mode: the derivative of each value is computed right after the value.
//!
//! A variable gets a second one for its derivative, and an address leads to the same place in both.

use super::make::{FieldDual, Kinds, Make};
use super::rules::{self, Values};
use super::walk::Old;
use super::{Env, Part, Shape, Treatment, is_flat};
use slag_base::{Diag, List, Map, Set, Table, text};
use slag_ir::*;
use slag_lower::{GenericFunc, GenericParam};
use slag_sema::{Derived, GenericsId, Res, Role};

struct Forward<'a, 'b> {
    m: Make<'a>,
    old: Old<'b>,
    /// The derivative of each value, or the address of the derivative for an address. `None` is zero, or that there is none.
    duals: Table<ValueId, Option<Val>>,
    /// Which results of an instruction with regions are followed by their derivatives.
    more: Map<InstId, List<(usize, TermId)>>,
    result: Part,
    /// All derivatives of the function are zero.
    is_trivial: bool,
    /// The variables and results that the source may read before it has set them.
    zeroed: Set<ValueId>,
}

/// How `fwd_diff(f)` passes a parameter of `f`.
pub(crate) fn pass_of(shape: &Shape, i: usize) -> Pass {
    match shape.params[i].pass {
        Pass::ConstRef if i == 0 && shape.has_this => Pass::In,
        Pass::Ref if i == 0 && shape.has_this => Pass::InOut,
        p => p,
    }
}

/// The body of `fwd_diff(func)`.
pub(crate) fn transform(env: &mut Env<'_>, func: TermId) -> Res<Option<GenericFunc>> {
    let Some(src) = env.source(func)? else {
        return Ok(None);
    };
    let is_trivial = env.is_trivial(func)?;
    let shape = env.shape(func)?;
    follow(env, &src, shape, Kinds::All, is_trivial).map(Some)
}
/// The function with the derivative of each pointer next to the pointer.
///
/// The way back asks for these derivatives, and so they have to be known before it is made.
pub(crate) fn with_pointers(
    env: &mut Env<'_>,
    src: &GenericFunc,
    shape: Shape,
) -> Res<GenericFunc> {
    follow(env, src, shape.of_pointers(), Kinds::Pointers, false)
}
fn follow(
    env: &mut Env<'_>,
    src: &GenericFunc,
    shape: Shape,
    kinds: Kinds,
    is_trivial: bool,
) -> Res<GenericFunc> {
    let mut params: List<GenericParam> = List::new();
    let mut types = List::new();
    for (i, p) in src.params.iter().enumerate() {
        let ty = shape.params[i].dual.map_or(p.ty, |d| d.pair);
        let pass = match kinds {
            Kinds::All => pass_of(&shape, i),
            _ => p.pass,
        };
        params.push(GenericParam {
            name: p.name,
            loc: p.loc,
            pass,
            ty,
        });
        types.push(match pass {
            Pass::In => ty,
            _ => env.w.terms.add(Term::Mode {
                pass: Pass::Ref,
                ty,
            }),
        });
    }
    let mut duals = Table::new();
    duals.resize(src.body.values.len(), None);
    let mut f = Forward {
        m: Make::new(env.again(), &types).only(kinds),
        old: Old::new(&src.body),
        duals,
        more: Map::new(),
        result: shape.result,
        is_trivial,
        zeroed: super::zeroed::find(src),
    };
    f.m.b.loc = src.span.start;
    for (i, v) in src.body.params().iter().enumerate() {
        let new = f.m.b.param(i);
        if f.zeroed.contains(&v) {
            f.m.start_with_zeros(new)?;
        }
        f.param(v, new, shape.params[i], params[i].pass)?;
        if is_trivial && let Some(d) = f.duals[v].take() {
            // What the function writes has no derivative either.
            if params[i].pass.writes() {
                let ty = f.m.ty(d)?;
                let ty = f.m.pointee(ty);
                let zero = f.m.zero_value(ty)?;
                f.m.store(d, zero);
            }
        }
    }
    f.region(src.body.root)?;
    let result = shape.result.dual.map_or(src.result, |d| d.pair);
    Ok(GenericFunc {
        params,
        result,
        body: f.m.b.finish(),
        span: src.span,
    })
}

/// An instruction whose operands have just been computed.
struct At<'x, 'a, 'b> {
    f: &'x mut Forward<'a, 'b>,
    args: &'x [Val],
    result: Val,
}

impl<'a> Values<'a> for At<'_, 'a, '_> {
    fn make(&mut self) -> &mut Make<'a> {
        &mut self.f.m
    }
    fn arg(&mut self, i: usize) -> Res<Val> {
        Ok(self.args[i])
    }
    fn result(&mut self) -> Res<Val> {
        Ok(self.result)
    }
}

impl Forward<'_, '_> {
    fn param(&mut self, old: ValueId, new: Val, part: Part, pass: Pass) -> Res<()> {
        let is_copy = pass == Pass::In && part.pass != Pass::In;
        let Some(dual) = part.dual else {
            let mut new = new;
            if is_copy {
                let a = self.m.var(part.ty);
                self.m.store(a, new);
                new = a;
            }
            self.old.map(&mut self.m, old, new);
            return Ok(());
        };
        let (value, d) = if pass == Pass::In {
            let mut parts = [
                self.m.half(0, new, dual, part.ty),
                self.m.half(1, new, dual, dual.ty),
            ];
            if is_copy {
                for (v, ty) in parts.iter_mut().zip([part.ty, dual.ty]) {
                    let a = self.m.var(ty);
                    self.m.store(a, *v);
                    *v = a;
                }
            }
            (parts[0], parts[1])
        } else {
            (
                self.m.field_ptr(new, 0, part.ty),
                self.m.field_ptr(new, 1, dual.ty),
            )
        };
        self.old.map(&mut self.m, old, value);
        self.duals[old] = Some(d);
        Ok(())
    }
    fn dual(&self, v: Val) -> Option<Val> {
        v.as_value().and_then(|v| self.duals[v])
    }
    /// The derivative of an operand, as a value even when it is zero.
    fn full(&mut self, v: Val, ty: TermId) -> Res<Val> {
        if let Some(d) = self.dual(v) {
            return Ok(d);
        }
        let of = self.type_of(v)?;
        if let Role::Pointer { .. } = self.m.w.role(GenericsId(0), of, false)? {
            let mut env = self.m.env();
            env.unsupported(
                "a pointer to derivatives that comes from a pointer without them",
                "make it from a pointer that has derivatives, or write 'no_diff' before it",
            );
        }
        self.m.zero_value(ty)
    }
    fn type_of(&mut self, v: Val) -> Res<TermId> {
        match v.as_value() {
            Some(v) => Ok(self.old.body.values[v]),
            None => self.m.ty(v),
        }
    }
    fn region(&mut self, r: RegionId) -> Res<()> {
        for &id in self.old.body.insts_of(r) {
            if self.m.b.ended() {
                break;
            }
            self.inst(id)?;
        }
        Ok(())
    }
    fn inst(&mut self, id: InstId) -> Res<()> {
        self.m.step()?;
        let i = self.old.body.insts[id];
        self.m.b.loc = i.loc;
        match i.op {
            op if op.has_regions() => return self.nested(id),
            Op::Break => {
                let mut args = self.old.args(id);
                let old = List::from(self.old.body.args(id));
                let more = self.more.get(&InstId(i.data)).cloned().unwrap_or_default();
                for (n, ty) in more {
                    let d = self.full(old[n], ty)?;
                    args.push(d);
                }
                let to = self.old.target(i.data);
                self.m.b.jump(Op::Break, to, &args);
            }
            Op::Continue | Op::Next => {
                let args = self.old.args(id);
                let to = self.old.target(i.data);
                self.m.b.jump(i.op, to, &args);
            }
            Op::Return => {
                let mut args = self.old.args(id);
                if let (Some(d), Some(&old)) = (self.result.dual, self.old.body.args(id).first()) {
                    let dv = self.full(old, d.ty)?;
                    args[0] = self.m.pair(args[0], dv, d)?;
                }
                self.m.b.emit(Op::Return, 0, &args, &[]);
            }
            Op::Var => {
                let new = self.old.copy(&mut self.m, id);
                let r = i.results.at(0);
                let ty = self.m.pointee(self.old.body.values[r]);
                if let Some(d) = self.m.differential(ty)? {
                    let at = self.m.address_type(d);
                    let a = self.m.b.emit(Op::Var, 0, &[], &[at]);
                    // This holds for a variable that is only set as a whole, too.
                    if self.zeroed.contains(&r) {
                        self.m.b.set_flags(a, flags::ZEROED);
                    }
                    let a = self.m.b.result(a, 0);
                    self.duals[r] = Some(a);
                    let v = self.m.b.result(new, 0);
                    self.m.name_dual(v, a);
                }
            }
            Op::Load => {
                self.old.copy(&mut self.m, id);
                let r = i.results.at(0);
                let old = self.old.body.args(id)[0];
                if let Some(a) = self.dual(old)
                    && !is_flat(&i)
                {
                    self.duals[r] = Some(self.m.load(a)?);
                }
            }
            Op::Store | Op::StoreSwizzle => {
                self.old.copy(&mut self.m, id);
                let (to, v) = (self.old.body.args(id)[0], self.old.body.args(id)[1]);
                let whole = self.type_of(to)?;
                let whole = self.m.pointee(whole);
                if let Some(a) = self.dual(to)
                    && (i.op == Op::Store || rules::has_parts(&self.m, whole))
                {
                    let ty = self.type_of(v)?;
                    let d = self.m.differential(ty)?.unwrap_or(ty);
                    let d = self.full(v, d)?;
                    self.m.b.emit(i.op, i.data, &[a, d], &[]);
                }
            }
            Op::FieldPtr => {
                self.old.copy(&mut self.m, id);
                let (r, base) = (i.results.at(0), self.old.body.args(id)[0]);
                if let Some(a) = self.dual(base) {
                    let ty = self.type_of(base)?;
                    let ty = self.m.pointee(ty);
                    if let FieldDual::Field(at) = self.m.field_dual(ty, i.data)? {
                        let ty = self.m.differential(self.old.body.values[r])?;
                        let ty = ty.unwrap_or(TermId::ERROR);
                        self.duals[r] = Some(self.m.b.val(Op::FieldPtr, at, &[a], ty));
                    }
                }
            }
            Op::ElemPtr => {
                self.old.copy(&mut self.m, id);
                let (r, base) = (i.results.at(0), self.old.body.args(id)[0]);
                let at = self.old.val(self.old.body.args(id)[1]);
                let whole = self.type_of(base)?;
                let whole = self.m.pointee(whole);
                if let Some(a) = self.dual(base)
                    && rules::has_parts(&self.m, whole)
                    && let Some(ty) = self.m.differential(self.old.body.values[r])?
                {
                    self.duals[r] = Some(self.m.op(Op::ElemPtr, &[a, at], ty));
                }
            }
            Op::Call => self.call(id)?,
            op => {
                let new = self.old.copy(&mut self.m, id);
                if !rules::has_rule(op) || is_flat(&i) {
                    return Ok(());
                }
                let r = i.results.at(0);
                let ty = self.old.body.values[r];
                let olds = List::from(self.old.body.args(id));
                let args = self.old.vals(&olds);
                let mut types = List::new();
                for &v in &olds {
                    types.push(self.type_of(v)?);
                }
                let duals: List<Option<Val>> = olds.iter().map(|&v| self.dual(v)).collect();
                let result = self.m.b.result(new, 0);
                let mut at = At {
                    f: self,
                    args: &args,
                    result,
                };
                self.duals[r] = rules::forward(&mut at, &i, ty, &types, &duals)?;
                if op == Op::Pow && self.m.differential(ty)?.is_some() {
                    let small = rules::is_small(&mut self.m, args[0], ty);
                    let zero = self.m.zero(ty);
                    let v = self.m.select(small, zero, result, ty);
                    self.old.map(&mut self.m, r, v);
                }
            }
        }
        Ok(())
    }
    /// An instruction with regions gives the derivatives of its results after the results.
    fn nested(&mut self, id: InstId) -> Res<()> {
        let i = self.old.body.insts[id];
        let mut more = List::new();
        for (n, ty) in self.old.result_types(id).into_iter().enumerate() {
            if let Some(d) = self.m.differential(ty)? {
                more.push((n, d));
            }
        }
        let types: List<TermId> = more.iter().map(|&(_, d)| d).collect();
        let new = self.old.begin(&mut self.m, id, &types);
        self.more.insert(id, more.clone());
        for (n, r) in i.regions.iter().enumerate() {
            self.m.b.open(new, n, &[]);
            self.region(r)?;
            self.m.b.close();
        }
        self.old.map_results(&mut self.m, id, new);
        for (at, (n, _)) in more.into_iter().enumerate() {
            self.duals[i.results.at(n)] = Some(self.m.b.result(new, i.results.len() + at));
        }
        Ok(())
    }
    fn call(&mut self, id: InstId) -> Res<()> {
        let i = self.old.body.insts[id];
        let func = self.m.w.through(TermId(i.data))?;
        let olds = List::from(self.old.body.args(id));
        let Term::Ref { .. } = self.m.w.terms.get(func) else {
            if !func.is_error() {
                let name = self.m.w.show(func);
                self.m.env().unsupported(
                    text!("a derivative through a call of '{name}', which is not known here"),
                    "call the function itself, and not a value that stands for it",
                );
            }
            self.old.copy(&mut self.m, id);
            return Ok(());
        };
        let all = self.m.follows() == Kinds::All;
        let mut shape = self.m.env().shape(func)?;
        let is_mixed = shape.gives_pointer() && shape.has_values();
        if !all {
            shape = shape.of_pointers();
        }
        let is_constant = self.is_trivial
            || self.m.env().treatment(func, i.flags)? == Treatment::Constant
            || all && self.m.w.only_goes_back(func)?
            || shape.params.len() != olds.len();
        if is_constant {
            self.old.copy(&mut self.m, id);
            let is_zero = self.m.env().is_trivial(func)?;
            for (p, &a) in shape.params.iter().zip(&olds) {
                if p.pass == Pass::Out || p.pass == Pass::InOut && is_zero {
                    self.clear(a)?;
                }
            }
            return Ok(());
        }
        if is_mixed {
            let at = self.m.w.sources.token(i.loc);
            let name = self.m.w.show(func);
            self.m.w.diags.push(
                Diag::error(
                    30118,
                    at,
                    text!("'{name}' gives a pointer with a derivative, and also has values with derivatives"),
                )
                .help("use one function for the values and another for the pointer"),
            );
            self.old.copy(&mut self.m, id);
            return Ok(());
        }
        let mut args = List::new();
        // The places that a pair is written back to.
        let mut back: List<(Val, usize)> = List::new();
        for (n, (p, &old)) in shape.params.iter().zip(&olds).enumerate() {
            let a = self.old.val(old);
            let by_value = match all {
                true => pass_of(&shape, n) == Pass::In,
                false => p.pass == Pass::In,
            };
            let Some(dual) = p.dual else {
                args.push(if by_value && p.pass != Pass::In {
                    self.m.load(a)?
                } else {
                    a
                });
                continue;
            };
            if p.pass == Pass::In {
                let d = self.full(old, dual.ty)?;
                args.push(self.m.pair(a, d, dual)?);
                continue;
            }
            let mut pair = None;
            if p.pass != Pass::Out {
                let v = self.m.load(a)?;
                let d = match self.dual(old) {
                    Some(d) => self.m.load(d)?,
                    None => self.m.zero_value(dual.ty)?,
                };
                pair = Some(self.m.pair(v, d, dual)?);
            }
            if by_value {
                args.extend(pair);
                continue;
            }
            let place = self.m.var(dual.pair);
            if let Some(v) = pair {
                self.m.store(place, v);
            }
            if p.pass != Pass::ConstRef {
                back.push((place, n));
            }
            args.push(place);
        }
        let derived = match all {
            true => self.m.w.derive(Derived::Forward, func)?,
            false => func,
        };
        let old_result = i.results.first();
        let types: List<TermId> = match (old_result, shape.result.dual) {
            (Some(_), Some(d)) => List::from([d.pair]),
            _ => self.old.result_types(id),
        };
        let new = self.m.b.emit(Op::Call, derived.0, &args, &types);
        if !all {
            self.m.b.set_flags(new, i.flags);
        }
        if let Some(r) = old_result {
            let v = self.m.b.result(new, 0);
            match shape.result.dual {
                Some(d) => {
                    let ty = self.old.body.values[r];
                    let p = self.m.half(0, v, d, ty);
                    self.old.map(&mut self.m, r, p);
                    self.duals[r] = Some(self.m.half(1, v, d, d.ty));
                }
                None => self.old.map(&mut self.m, r, v),
            }
        }
        for (place, n) in back {
            let p = shape.params[n];
            let Some(dual) = p.dual else {
                continue;
            };
            let pair = self.m.load(place)?;
            let v = self.m.half(0, pair, dual, p.ty);
            let a = self.old.val(olds[n]);
            self.m.store(a, v);
            if let Some(d) = self.dual(olds[n]) {
                let v = self.m.half(1, pair, dual, dual.ty);
                self.m.store(d, v);
            }
        }
        for (p, &a) in shape.params.iter().zip(&olds) {
            if all && p.pass == Pass::Out && p.dual.is_none() {
                self.clear(a)?;
            }
        }
        Ok(())
    }
    /// Sets the derivative of a variable to zero, because its value is not the one that the derivative belongs to any more.
    fn clear(&mut self, a: Val) -> Res<()> {
        let Some(d) = self.dual(a) else {
            return Ok(());
        };
        let ty = self.m.ty(d)?;
        let ty = self.m.pointee(ty);
        let zero = self.m.zero_value(ty)?;
        self.m.store(d, zero);
        Ok(())
    }
}
