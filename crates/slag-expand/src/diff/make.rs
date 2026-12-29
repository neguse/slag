//! Helpers to write instructions whose types are terms.

use super::{Diff, Dual, Env};
use slag_base::{List, Map, Span, text};
use slag_ir::*;
use slag_lower::Bodies;
use slag_sema::{GenericsId, Kind, Res, Role, World};

/// Which derivatives a pass follows.
///
/// Those of pointers go the same way as the computation, also when the others are computed backwards.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Kinds {
    All,
    Pointers,
    Values,
}

/// A body under construction.
pub(crate) struct Make<'a> {
    pub w: &'a mut World,
    bodies: &'a mut Bodies,
    d: &'a mut Diff,
    at: Span,
    pub b: Builder<Generic>,
    kinds: Kinds,
    /// The differential types that have been looked up.
    known: Map<TermId, Option<TermId>>,
    /// How many instructions of the body have been counted as work.
    counted: usize,
    /// The bytes of the functions that wait for this one.
    around: usize,
}

impl<'a> Make<'a> {
    pub fn new(env: Env<'a>, params: &[TermId]) -> Make<'a> {
        let around = env.d.around;
        Make {
            w: env.w,
            bodies: env.bodies,
            d: env.d,
            at: env.at,
            b: Builder::new(params),
            kinds: Kinds::All,
            known: Map::new(),
            counted: 0,
            around,
        }
    }
    /// Called for each instruction of the old function. Stops when the host allows no more work or no more memory.
    ///
    /// Some instructions become very many, so what they are replaced by counts as well.
    pub fn step(&mut self) -> Res<()> {
        let body = self.b.body();
        let made = body.insts.len();
        self.w.meter.work(1 + made.saturating_sub(self.counted));
        self.counted = made;
        if self.w.meter.is_due() {
            super::weigh(self.w, self.bodies, self.d, self.around + body.bytes());
        }
        self.w.meter.check()
    }
    /// The same for a pass that leaves out some derivatives.
    pub fn only(mut self, kinds: Kinds) -> Make<'a> {
        self.kinds = kinds;
        self
    }
    pub fn follows(&self) -> Kinds {
        self.kinds
    }
    pub fn env(&mut self) -> Env<'_> {
        self.d.around = self.around + self.b.body().bytes();
        Env {
            w: self.w,
            bodies: self.bodies,
            d: self.d,
            at: self.at,
        }
    }
    /// Ends the body, and gives back what it was made with.
    pub fn finish(self) -> (Env<'a>, Body<Generic>) {
        let env = Env {
            w: self.w,
            bodies: self.bodies,
            d: self.d,
            at: self.at,
        };
        (env, self.b.finish())
    }
    /// Names the derivative of a variable after the variable.
    pub fn name_dual(&mut self, v: Val, d: Val) {
        let name = v.as_value().and_then(|v| self.b.body().names.get(&v));
        if let Some(&n) = name {
            let name = text!("d_{}", self.w.name(n));
            let name = self.w.names.add(&name);
            self.b.name(d, name);
        }
    }

    // Types.

    /// The type of a constant or value.
    pub fn ty(&mut self, v: Val) -> Res<TermId> {
        match v.as_value() {
            Some(v) => Ok(self.b.ty(v)),
            None => const_type(self.w, v.as_const().unwrap_or(TermId::ERROR)),
        }
    }
    pub fn address_type(&mut self, ty: TermId) -> TermId {
        self.w.terms.add(Term::Mode {
            pass: Pass::Ref,
            ty,
        })
    }
    /// The type of the derivative of a value of this type. `None` when it has none.
    pub fn differential(&mut self, ty: TermId) -> Res<Option<TermId>> {
        if let Some(&d) = self.known.get(&ty) {
            return Ok(d);
        }
        let d = match self.w.terms.get(ty) {
            Term::Mode { ty: inner, .. } => self.differential(inner)?.map(|d| self.address_type(d)),
            _ => match self.w.role(GenericsId(0), ty, false)? {
                Role::Value { differential, .. } if self.kinds != Kinds::Pointers => {
                    Some(differential)
                }
                Role::Pointer { differential, .. } if self.kinds != Kinds::Values => {
                    Some(differential)
                }
                _ => None,
            },
        };
        self.known.insert(ty, d);
        Ok(d)
    }
    /// The type that an address points to, or the type itself.
    pub fn pointee(&self, ty: TermId) -> TermId {
        match self.w.terms.get(ty) {
            Term::Mode { ty, .. } => ty,
            _ => ty,
        }
    }
    pub fn is_address(&self, ty: TermId) -> bool {
        matches!(self.w.terms.get(ty), Term::Mode { .. })
    }
    pub fn is_scalar(&self, ty: TermId) -> bool {
        ty.as_scalar().is_some()
    }
    /// The type of the rows of a matrix.
    pub fn row_type(&mut self, ty: TermId) -> TermId {
        match self.w.as_matrix(ty) {
            Some([elem, _, cols, _]) => self.w.vector(elem, cols),
            None => TermId::ERROR,
        }
    }

    // Values.

    pub fn op(&mut self, op: Op, args: &[Val], ty: TermId) -> Val {
        self.b.val(op, 0, args, ty)
    }
    /// The value that a function declares for one of its parameters. `this` is the value that the function belongs to, if it belongs to one.
    pub fn default_value(&mut self, func: TermId, index: usize, this: Option<Val>) -> Res<Val> {
        let Term::Ref { sym, args } = self.w.terms.get(func) else {
            return Ok(self.zero(TermId::ERROR));
        };
        let sym = self.w.default_function(sym, index as u32)?;
        let func = self.w.terms.add(Term::Ref { sym, args });
        let shape = self.env().shape(func)?;
        let this: List<Val> = this.filter(|_| shape.has_this).into_iter().collect();
        Ok(self.b.val(Op::Call, func.0, &this, shape.result.ty))
    }
    /// The part of a struct behind an address that a method belongs to: the struct itself, or one that it inherits from.
    pub fn part_for(&mut self, place: Val, ty: TermId, method: TermId) -> Res<Val> {
        let facets = self.w.facets(GenericsId(0), ty)?;
        let owner = match self.w.terms.get(method) {
            Term::Ref { sym, .. } => self.w.syms[sym].parent,
            _ => Sym::NONE,
        };
        let up = facets.iter().find(|f| f.scope == owner).map_or(0, |f| f.up);
        let mut place = place;
        for f in facets.iter() {
            // The base of a struct is its first field.
            if f.proof.is_none()
                && (1..=up).contains(&f.up)
                && self.w.kind(f.scope) != Kind::Extension
            {
                place = self.field_ptr(place, 0, f.term);
            }
        }
        Ok(place)
    }
    /// Calls a function without looking at what it returns.
    pub fn run(&mut self, func: TermId, args: &[Val]) -> Res<()> {
        match self.env().shape(func)?.result.ty {
            TermId::VOID => {
                self.b.emit(Op::Call, func.0, args, &[]);
            }
            ty => {
                self.b.val(Op::Call, func.0, args, ty);
            }
        }
        Ok(())
    }
    /// The value with zeros in all parts.
    pub fn zero(&mut self, ty: TermId) -> Val {
        Val::constant(self.w.terms.add(Term::Composite {
            ty,
            items: ListId::EMPTY,
        }))
    }
    pub fn int(&mut self, n: i64) -> Val {
        Val::constant(self.w.terms.int(n))
    }
    /// The derivative of something constant: what `dzero` of the type gives.
    pub fn zero_value(&mut self, ty: TermId) -> Res<Val> {
        let dzero = self.w.attrs.dzero;
        let own = match self.requirement(ty, dzero)? {
            // Only the type inside of a value of an interface says which function this is.
            Some(f) if self.w.terms.has_opened(f) => Some(f),
            Some(f) => {
                let sym = slag_lower::callee_of(self.w, f);
                // Those of the library and those that the checker made give zero in every part.
                (!self.w.is_made(sym) && !self.w.is_library(sym)).then_some(f)
            }
            None => None,
        };
        Ok(match own {
            Some(f) => self.b.val(Op::Call, f.0, &[], ty),
            None => self.zero(ty),
        })
    }
    /// A value as the context holds it, which must not depend on the type inside of a value of an interface.
    pub fn boxed(&mut self, v: Val) -> Res<Val> {
        let ty = self.ty(v)?;
        if !self.w.terms.has_opened(ty) {
            return Ok(v);
        }
        let to = self.w.kept_type(ty)?;
        // Nothing is ever asked of the type inside, so there is nothing to prove.
        Ok(self.b.val(Op::MakeDyn, TermId::REFL.0, &[v], to))
    }
    /// The opposite of [`Make::boxed`]. The value on whose type this one depends has to be open.
    pub fn unboxed(&mut self, v: Val, ty: TermId) -> Val {
        match self.w.terms.has_opened(ty) {
            true => self.op(Op::AsType, &[v], ty),
            false => v,
        }
    }
    /// The derivative of a value in a box, given that of the box. It is zero when nobody has given one.
    pub fn derivative_inside(&mut self, d: Val, ty: TermId, to: TermId) -> Res<Val> {
        let Role::Value { proof, .. } = self.w.role(GenericsId(0), ty, false)? else {
            return Ok(self.zero(to));
        };
        let f = self.w.derivative_inside(ty, proof);
        Ok(self.b.val(Op::Call, f.0, &[d], to))
    }
    /// The derivative of a box, given that of the value inside. `ty` is the type of the derivative inside.
    pub fn derivative_box(&mut self, d: Val, ty: TermId, to: TermId) -> Res<Val> {
        match self.w.role(GenericsId(0), ty, false)? {
            Role::Value { proof, .. } => Ok(self.b.val(Op::MakeDyn, proof.0, &[d], to)),
            _ => Ok(self.zero(to)),
        }
    }
    pub fn bool(&mut self, b: bool) -> Val {
        Val::constant(self.w.terms.bool(b))
    }
    /// The scalar in a type that instructions compute with.
    fn number_in(&self, ty: TermId) -> TermId {
        match self.w.as_coop_vec(ty) {
            Some((elem, _)) => elem,
            None => self.w.element(ty),
        }
    }
    /// The type for the answers when each component of a type is asked something.
    pub fn bools(&mut self, ty: TermId) -> TermId {
        match self.w.as_coop_vec(ty) {
            Some((_, n)) => {
                let sym = self.w.known.coop_vec;
                self.w.terms.reference(sym, &[TermId::BOOL, n])
            }
            None => self.w.with_element(ty, TermId::BOOL),
        }
    }
    /// A number in every component of a scalar, vector or matrix of floats.
    pub fn number(&mut self, ty: TermId, x: f64) -> Val {
        let elem = self.number_in(ty);
        let bits = match elem.as_scalar() {
            Some(s) => s.float_bits(x),
            None => 0,
        };
        let v = Val::constant(self.w.terms.value(elem, bits));
        self.splat(v, ty)
    }
    /// A scalar in every component of a type.
    pub fn splat(&mut self, v: Val, ty: TermId) -> Val {
        if self.is_scalar(ty) {
            v
        } else {
            self.op(Op::Splat, &[v], ty)
        }
    }
    pub fn neg(&mut self, a: Val, ty: TermId) -> Val {
        self.op(Op::Neg, &[a], ty)
    }
    pub fn add(&mut self, a: Val, b: Val, ty: TermId) -> Val {
        self.op(Op::Add, &[a, b], ty)
    }
    pub fn sub(&mut self, a: Val, b: Val, ty: TermId) -> Val {
        self.op(Op::Sub, &[a, b], ty)
    }
    pub fn mul(&mut self, a: Val, b: Val, ty: TermId) -> Val {
        self.op(Op::Mul, &[a, b], ty)
    }
    pub fn div(&mut self, a: Val, b: Val, ty: TermId) -> Val {
        self.op(Op::Div, &[a, b], ty)
    }
    /// Compares two values of a type, component by component.
    pub fn compare(&mut self, op: Op, a: Val, b: Val, ty: TermId) -> Val {
        let to = self.bools(ty);
        self.op(op, &[a, b], to)
    }
    pub fn select(&mut self, cond: Val, yes: Val, no: Val, ty: TermId) -> Val {
        self.op(Op::Select, &[cond, yes, no], ty)
    }
    pub fn elem(&mut self, v: Val, i: i64, ty: TermId) -> Val {
        let i = self.int(i);
        self.op(Op::Elem, &[v, i], ty)
    }
    pub fn load(&mut self, a: Val) -> Res<Val> {
        let ty = self.ty(a)?;
        let ty = self.pointee(ty);
        Ok(self.op(Op::Load, &[a], ty))
    }
    pub fn store(&mut self, a: Val, v: Val) {
        self.b.emit(Op::Store, 0, &[a, v], &[]);
    }
    pub fn var(&mut self, ty: TermId) -> Val {
        let at = self.address_type(ty);
        self.op(Op::Var, &[], at)
    }
    pub fn field_ptr(&mut self, a: Val, i: u32, ty: TermId) -> Val {
        let at = self.address_type(ty);
        self.b.val(Op::FieldPtr, i, &[a], at)
    }
    /// A value together with its derivative. For a pack this is a pack of pairs.
    pub fn pair(&mut self, v: Val, d: Val, dual: Dual) -> Res<Val> {
        if !self.w.is_tuple(dual.pair) {
            return Ok(self.op(Op::Make, &[v, d], dual.pair));
        }
        let mut parts = List::new();
        for (i, pair) in self.w.tuple_items(dual.pair).into_iter().enumerate() {
            let halves = self.fields(pair)?;
            let x = self.b.val(Op::Field, i as u32, &[v], halves[0]);
            let y = self.b.val(Op::Field, i as u32, &[d], halves[1]);
            parts.push(self.op(Op::Make, &[x, y], pair));
        }
        Ok(self.tuple(&parts, dual.pair))
    }
    /// The value in such a pair for `half` 0, and the derivative for 1. `ty` is its type.
    pub fn half(&mut self, half: u32, pair: Val, of: Dual, ty: TermId) -> Val {
        if !self.w.is_tuple(of.pair) {
            return self.b.val(Op::Field, half, &[pair], ty);
        }
        let mut parts = List::new();
        let types = self.w.tuple_items(ty);
        for (i, p) in self.w.tuple_items(of.pair).into_iter().enumerate() {
            let p = self.b.val(Op::Field, i as u32, &[pair], p);
            parts.push(self.b.val(Op::Field, half, &[p], types[i]));
        }
        self.tuple(&parts, ty)
    }
    /// A tuple of some elements. An empty one is a constant, because nothing makes it.
    pub fn tuple(&mut self, parts: &[Val], ty: TermId) -> Val {
        match parts {
            [] => self.zero(ty),
            _ => self.op(Op::Make, parts, ty),
        }
    }
    /// The sum of two derivatives of one type.
    pub fn sum(&mut self, a: Val, b: Val, ty: TermId) -> Res<Val> {
        let number = self.number_in(ty).as_scalar().is_some_and(Scalar::is_float);
        if number && self.w.as_array(ty).is_none() {
            return Ok(self.add(a, b, ty));
        }
        let dadd = self.w.attrs.dadd;
        match self.requirement(ty, dadd)? {
            Some(f) => Ok(self.b.val(Op::Call, f.0, &[a, b], ty)),
            None => {
                let name = self.w.show(ty);
                self.env().unsupported(
                    text!("adding two derivatives of the type '{name}'"),
                    "add the parts of the values one by one",
                );
                Ok(a)
            }
        }
    }
    /// The function that a type has for `dzero` or `dadd`.
    fn requirement(&mut self, ty: TermId, name: slag_base::Name) -> Res<Option<TermId>> {
        let interface = self.w.known.differentiable;
        let Role::Value { proof, .. } = self.w.role(GenericsId(0), ty, false)? else {
            return Ok(None);
        };
        let Some(&req) = self.w.named_in(interface, name).first() else {
            return Ok(None);
        };
        let t = self.w.terms.add(Term::Proj {
            witness: proof,
            req,
            args: ListId::EMPTY,
        });
        self.w.norm(t).map(Some)
    }

    // Parts of structs.

    /// The types of the fields of a struct, in the order that instructions number them.
    pub fn fields(&mut self, ty: TermId) -> Res<List<TermId>> {
        let Some((sym, args)) = self.w.head(ty) else {
            return Ok(List::new());
        };
        if sym == self.w.known.optional {
            return Ok(List::from([self.w.terms.list(args)[0], TermId::BOOL]));
        }
        if sym == self.w.known.tuple {
            return Ok(self.w.tuple_items(ty));
        }
        let mut out = List::new();
        for f in self
            .w
            .struct_base(sym)?
            .into_iter()
            .chain(self.w.fields_of(sym)?)
        {
            let t = self.w.type_of(f)?;
            let t = self.w.fill(t, args)?;
            out.push(self.w.as_tuple(t));
        }
        Ok(out)
    }
    /// Where the derivative of a field of a struct is.
    pub fn field_dual(&mut self, ty: TermId, field: u32) -> Res<FieldDual> {
        let Some((sym, args)) = self.w.head(ty) else {
            return Ok(FieldDual::None);
        };
        if sym == self.w.known.optional {
            return Ok(match field {
                0 => FieldDual::Field(0),
                _ => FieldDual::Same(field),
            });
        }
        if sym == self.w.known.tuple {
            return Ok(FieldDual::Field(field));
        }
        let Some(d) = self.differential(ty)? else {
            return Ok(FieldDual::None);
        };
        let bases = self.w.struct_base(sym)?.is_some() as u32;
        let own = self.w.fields_of(sym)?;
        let Some(&f) = field.checked_sub(bases).and_then(|i| own.get(i as usize)) else {
            return Ok(FieldDual::None);
        };
        if !self.w.has_derivative(f) {
            return Ok(FieldDual::None);
        }
        let Some(g) = self.w.derivative_field(f, d)? else {
            return Ok(FieldDual::None);
        };
        // A generic struct that keeps derivatives in a struct of its own kind only fits for some arguments.
        let of = |w: &mut World, f: Sym, args: ListId| {
            let t = w.type_of(f)?;
            w.fill(t, args)
        };
        let from = of(self.w, f, args)?;
        let to = match self.w.head(d) {
            Some((_, args)) => of(self.w, g, args)?,
            None => TermId::ERROR,
        };
        let wanted = self.differential(from)?;
        if wanted.map(|t| self.w.without_proofs(t)) != Some(self.w.without_proofs(to)) {
            let (name, d) = (text!("{}", self.w.sym_name(f)), self.w.show(d));
            self.env().unsupported(
                text!(
                    "keeping the derivative of '{name}' in a '{d}', which has another type for it"
                ),
                "give both fields types that belong together",
            );
            return Ok(FieldDual::None);
        }
        Ok(FieldDual::Field(self.w.field_position(g)?))
    }
}

/// What the differential type of a struct has for one of its fields.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum FieldDual {
    None,
    /// The derivative of the field.
    Field(u32),
    /// The same value as the field itself.
    Same(u32),
}

/// The type of a constant.
pub(crate) fn const_type(w: &mut World, t: TermId) -> Res<TermId> {
    Ok(match w.terms.get(t) {
        Term::Value { ty, .. } | Term::Composite { ty, .. } | Term::Calc { ty, .. } => ty,
        Term::Pack(items) => {
            let mut types = List::new();
            for t in List::from(w.terms.list(items)) {
                types.push(const_type(w, t)?);
            }
            let pack = w.terms.pack_type(&types);
            w.as_tuple(pack)
        }
        Term::Text(_) => TermId::STRING,
        Term::Void => TermId::VOID,
        Term::Ref { sym, args } => {
            let ty = w.type_of(sym)?;
            let ty = w.fill(ty, args)?;
            w.terms.add(Term::Mode {
                pass: Pass::Ref,
                ty,
            })
        }
        _ => TermId::ERROR,
    })
}
