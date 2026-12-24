//! Repeats what `expand` contains for each element, and takes packs apart.
//!
//! Here all packs are known, and the value of a pack is the struct that a tuple of the same elements is.

use crate::func::{Copying, Replace};
use slag_base::{Diag, List, Span, Text, text};
use slag_ir::*;
use slag_sema::{Kind, Res, Sig};

/// How many copies the `expand` of one function may make. Those that lie in each other multiply.
pub(crate) const MAX_COPIES: u32 = 1 << 16;

/// An `expand` that is being copied for one of its elements.
#[derive(Clone, Copy)]
pub(crate) struct Element {
    /// Its instruction in the generic function.
    inst: InstId,
    index: usize,
    /// What the region gave.
    value: Option<Val>,
}

pub(crate) fn too_many() -> Text {
    text!("more than {MAX_COPIES} copies of what 'expand' repeats in a function")
}
/// Something that needs one value got a pack with this many.
pub(crate) fn not_one(at: Span, count: usize) -> Diag {
    let what = text!("one value is needed here, but this pack has {count} elements");
    Diag::error(41202, at, what).help("repeat what uses the pack with 'expand' and 'each'")
}
/// The first pack says how often something is repeated, and there has to be an element of the others each time.
pub(crate) fn too_short(at: Span) -> Diag {
    let what = "a pack in this 'expand' has fewer elements than the first one";
    Diag::error(39999, at, what).help("write the pack with the fewest elements first")
}

impl Replace<'_> {
    /// Puts the elements for which the code is copied in the place of those that belong to an `expand` around it.
    pub(crate) fn at_element(&mut self, t: TermId) -> TermId {
        if !self.w.terms.has_each(t) {
            return t;
        }
        let mut t = t;
        for e in self.elements.iter().rev() {
            t = self.w.terms.pick(t, e.index);
        }
        let r = self.w.norm(t);
        self.caught(r).unwrap_or(TermId::ERROR)
    }
    /// The types of the elements of a pack or tuple. `None` for everything else.
    pub(crate) fn elements_of(&mut self, t: TermId) -> Option<List<TermId>> {
        let terms = &self.w.terms;
        let pack = match terms.get(t) {
            Term::Ref { sym, args } if self.is_tuple(sym) => *terms.list(args).first()?,
            _ => t,
        };
        match self.w.terms.get(pack) {
            Term::Pack(items) => Some(List::from(self.w.terms.list(items))),
            _ => None,
        }
    }
    fn is_tuple(&self, s: Sym) -> bool {
        let magic = self.w.magic.get(&s);
        magic.is_some_and(|&m| self.w.name(m) == "tuple")
    }
    /// The value of one element of a pack or tuple with these types. What was just built is used directly.
    pub(crate) fn item(&mut self, c: &mut Copying<'_>, v: Val, types: &[TermId], i: usize) -> Val {
        if let Some(d) = c.out.def(v)
            && c.out.body().insts[d].op == Op::Make
        {
            return c.out.body().args(d)[i];
        }
        if let Some(k) = v.as_const::<ConstId>()
            && let Const::Composite(_, parts) = self.x.module.consts.get(k)
        {
            return Val::constant(parts[i]);
        }
        if types[i] == TermId::VOID {
            return Val::constant(self.x.nothing(self.w));
        }
        let r = self.x.ty(self.w, types[i]);
        let ty = self.caught(r).unwrap_or(TypeId(0));
        c.out.val(Op::Field, i as u32, &[v], ty)
    }
    /// A struct from the values of the elements.
    fn make(&mut self, c: &mut Copying<'_>, parts: List<Val>, ty: TypeId) -> Val {
        let mut all = List::new();
        for v in parts {
            // What has no value still has its place among the others.
            let t = self.val_type(c, v);
            all.push(match self.x.module.types.get(t) {
                Type::Void => Val::constant(self.x.nothing(self.w)),
                _ => v,
            });
        }
        if all.is_empty() {
            return Val::constant(self.x.zero(ty));
        }
        if let Some(parts) = self.consts(&all)
            && let Some(v) = self.x.make_constant(Op::Make, ty, parts)
        {
            return Val::constant(v);
        }
        c.out.val(Op::Make, 0, &all, ty)
    }

    /// The operands of a call with each element of a pack by itself, for a function that was given as a value.
    ///
    /// Its type says how many parameters it has after all packs are known, but not which of them the caller has in a pack.
    pub(crate) fn one_by_one(
        &mut self,
        c: &mut Copying<'_>,
        id: InstId,
        args: List<Val>,
    ) -> List<Val> {
        let mut all = List::new();
        for (&old, new) in c.src.args(id).iter().zip(args) {
            let t = self.term_of(c, old);
            match self.elements_of(t).filter(|_| self.w.terms.is_pack_type(t)) {
                Some(types) => {
                    for k in 0..types.len() {
                        all.push(self.item(c, new, &types, k));
                    }
                }
                None => all.push(new),
            }
        }
        all
    }
    /// A function that gets each element of its packs by itself, for who calls it as [`Self::one_by_one`] says.
    ///
    /// If the function has packs, this is one that makes them and calls it.
    pub(crate) fn without_packs(&mut self, sig: &Sig, f: FuncId) -> Res<FuncId> {
        if !sig.params.iter().any(|p| self.w.terms.is_pack_type(p.ty)) {
            return Ok(f);
        }
        if let Some(&f) = self.x.without_packs.get(&f) {
            return Ok(f);
        }
        if sig.throws != TermId::VOID || sig.params.iter().any(|p| p.pass != Pass::In) {
            let what =
                "a function as a value that has a pack and also throws or changes a parameter";
            self.x.unsupported(self.w, what);
            return Ok(f);
        }
        let mut types = List::new();
        let mut packs = List::new();
        for p in &sig.params {
            let own = self.elements_of(p.ty);
            let own = own.filter(|_| self.w.terms.is_pack_type(p.ty));
            packs.push(match &own {
                Some(own) => Some((self.x.ty(self.w, p.ty)?, own.len())),
                None => None,
            });
            for t in own.unwrap_or_else(|| List::from([p.ty])) {
                types.push(self.x.ty(self.w, t)?);
            }
        }
        let result = self.x.ty(self.w, sig.result)?;
        let mut out = Builder::new(&types);
        let mut first = 0;
        let mut args = List::new();
        for pack in packs {
            let n = pack.map_or(1, |(_, n)| n);
            let parts: List<Val> = (first..first + n).map(|k| out.param(k)).collect();
            first += n;
            args.push(match pack {
                None => parts[0],
                Some((ty, 0)) => Val::constant(self.x.zero(ty)),
                Some((ty, _)) => out.val(Op::Make, 0, &parts, ty),
            });
        }
        if result == self.x.void() {
            out.emit(Op::Call, f.0, &args, &[]);
            out.emit(Op::Return, 0, &[], &[]);
        } else {
            let v = out.val(Op::Call, f.0, &args, result);
            out.emit(Op::Return, 0, &[v], &[]);
        }
        let new = self.x.module.funcs.push(Func {
            name: self.x.module.funcs[f].name,
            params: types.iter().map(|_| Param::default()).collect(),
            result,
            result_io: None,
            body: out.finish(),
            inline: Inline::Free,
            span: self.x.module.funcs[f].span,
        });
        self.x.without_packs.insert(f, new);
        Ok(new)
    }

    /// Whether values of a type have fields with names, unlike those of tuples, vectors and arrays.
    fn has_fields(&mut self, t: TermId) -> bool {
        let head = self.w.head(t);
        head.is_some_and(|(s, _)| self.w.kind(s) == Kind::Struct && !self.w.magic.contains_key(&s))
    }
    /// Copies an instruction that handles packs. `false` when it does not.
    pub(crate) fn packs(&mut self, c: &mut Copying<'_>, id: InstId) -> bool {
        let src = c.src;
        let i = src.insts[id];
        match i.op {
            Op::Expand => self.repeat(c, id),
            Op::Break => {
                if self.elements.last().is_none_or(|e| e.inst.0 != i.data) {
                    return false;
                }
                let value = match src.args(id).first() {
                    Some(&v) => c.val(v, self),
                    None => Val::constant(self.x.nothing(self.w)),
                };
                if let Some(e) = self.elements.last_mut() {
                    e.value = Some(value);
                }
            }
            Op::Each => {
                let from = src.args(id)[0];
                let pack = self.term_of(c, from);
                let v = c.val(from, self);
                let is_only = i.data & 1 != 0;
                let (skipped, left_out) = (i.data as u16 as usize >> 1, i.data as usize >> 16);
                let index = match is_only {
                    false => self.elements.last().map_or(0, |e| e.index) + skipped,
                    true => 0,
                };
                match self.elements_of(pack) {
                    None if pack.is_error() => self.give_nothing(c, id),
                    Some(types) if is_only && types.len() != 1 => {
                        self.w.diags.push(not_one(self.x.at, types.len()));
                        self.give_nothing(c, id);
                    }
                    Some(types) if index + left_out < types.len() => {
                        let v = self.item(c, v, &types, index);
                        self.instead(c, id, v);
                    }
                    _ => {
                        self.too_short();
                        self.give_nothing(c, id);
                    }
                }
            }
            Op::Take => {
                let from = src.args(id)[0];
                let types = self.term_of(c, from);
                let types = self.elements_of(types).unwrap_or_default();
                let v = c.val(from, self);
                let n = types.len();
                let part = match i.data {
                    2 => 1.min(n)..n,
                    3 => 0..n.saturating_sub(1),
                    // The checker lets only packs through that have elements.
                    _ if n == 0 => {
                        self.give_nothing(c, id);
                        return true;
                    }
                    end => {
                        let v = self.item(c, v, &types, if end == 0 { 0 } else { n - 1 });
                        self.instead(c, id, v);
                        return true;
                    }
                };
                let parts = part.map(|k| self.item(c, v, &types, k)).collect();
                let ty = self.result_type(c, id);
                let v = self.make(c, parts, ty);
                self.instead(c, id, v);
            }
            // A pack stands for all of its elements.
            Op::Make
            | Op::Printf
            | Op::Abort
            | Op::TensorLoad
            | Op::TensorStore
            | Op::TensorPlace => {
                let args = src.args(id);
                let result = i.results.first().map(|r| self.term_of(c, Val::value(r)));
                // A field of a declared struct has the pack as a whole. Lambdas take packs with them like this.
                if result.is_some_and(|t| self.has_fields(t)) {
                    return false;
                }
                let mut parts = List::new();
                let mut any = false;
                for &a in args {
                    let t = self.term_of(c, a);
                    let v = c.val(a, self);
                    if self.w.terms.is_pack_type(t)
                        && let Some(types) = self.elements_of(t)
                    {
                        any = true;
                        for i in 0..types.len() {
                            parts.push(self.item(c, v, &types, i));
                        }
                    } else {
                        parts.push(v);
                    }
                }
                let is_struct = result.is_some_and(|t| self.elements_of(t).is_some());
                if !any && !is_struct {
                    return false;
                }
                if i.op != Op::Make {
                    let results: List<TypeId> =
                        i.results.iter().map(|r| self.ty(src.values[r])).collect();
                    let new = c.out.emit(i.op, i.data, &parts, &results);
                    for (o, n) in i.results.iter().zip(c.out.results(new).iter()) {
                        c.map(o, Val::value(n));
                    }
                    return true;
                }
                let ty = self.result_type(c, id);
                let v = self.make(c, parts, ty);
                self.instead(c, id, v);
            }
            Op::Field => {
                let from = src.args(id)[0];
                let generic = match from.as_value() {
                    Some(v) => src.values[v],
                    None => return false,
                };
                if !self.w.terms.is_pack_type(generic) {
                    return false;
                }
                // The entries before this one can stand for any number of elements.
                let mut lens = List::new();
                for entry in self.w.terms.entries(generic) {
                    let is_pack = self.w.terms.is_pack_type(entry);
                    let entry = self.fill(entry);
                    let types = self.elements_of(entry).filter(|_| is_pack);
                    lens.push(types.map_or(1, |l| l.len()));
                }
                let entry = i.data as usize;
                let first: usize = lens[..entry].iter().sum();
                let types = self.term_of(c, from);
                let types = self.elements_of(types).unwrap_or_default();
                let v = c.val(from, self);
                let is_pack = self.w.terms.is_pack_type(src.values[i.results.at(0)]);
                let v = if is_pack {
                    let all = first..first + lens[entry];
                    let parts = all.map(|k| self.item(c, v, &types, k)).collect();
                    let ty = self.result_type(c, id);
                    self.make(c, parts, ty)
                } else {
                    self.item(c, v, &types, first)
                };
                self.instead(c, id, v);
            }
            _ => return false,
        }
        true
    }
    fn too_short(&mut self) {
        self.w.diags.push(too_short(self.x.at));
    }
    /// Copies the region of an `expand` once for each element.
    fn repeat(&mut self, c: &mut Copying<'_>, id: InstId) {
        let i = c.src.insts[id];
        let ty = self.term_of(c, Val::value(i.results.at(0)));
        let Some(types) = self.elements_of(ty) else {
            if !ty.is_error() {
                self.too_short();
            }
            self.give_nothing(c, id);
            return;
        };
        let mut parts = List::new();
        for index in 0..types.len() {
            if self.copies >= MAX_COPIES {
                // All `expand` around this one stop as well, but only the first one says why.
                if self.copies == MAX_COPIES {
                    self.copies += 1;
                    self.x.unsupported(self.w, too_many());
                }
                self.give_nothing(c, id);
                return;
            }
            self.copies += 1;
            self.w.meter.work(1);
            self.elements.push(Element {
                inst: id,
                index,
                value: None,
            });
            c.region_insts(i.regions.at(0), self);
            let value = self.elements.pop().and_then(|e| e.value);
            // Without a value the code never comes to its end.
            let Some(value) = value else { return };
            parts.push(value);
        }
        let ty = self.result_type(c, id);
        let v = self.make(c, parts, ty);
        self.instead(c, id, v);
    }
}
