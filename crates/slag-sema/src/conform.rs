//! Where the members of a type are, and what proves that a type conforms to an interface.
//!
//! A proof is a term. [`Term::Ref`] to a [`Kind::Base`] is the claim of a declaration, and [`Term::Param`] is the promise of a constraint.
//! [`Term::Proj`] derives one proof from another: from `T : IDerived` follows `T : IBase` when `IDerived` inherits from `IBase`.

use crate::infer::Infer;
use crate::world::*;
use slag_base::{List, Name, Shared};
use slag_ir::{ListId, Pass, Sym, Term, TermId};

/// How many extensions may justify each other before a type counts as wrong.
const MAX_NESTED: usize = 64;

impl World {
    /// Replaces parameters, and then everything that has become known by that.
    pub fn fill(&mut self, t: TermId, args: ListId) -> Res<TermId> {
        let t = self.terms.subst(t, args);
        self.norm(t)
    }
    pub fn fill_list(&mut self, l: ListId, args: ListId) -> Res<ListId> {
        let l = self.terms.subst_list(l, args);
        self.norm_list(l)
    }

    /// Replaces every [`Term::Proj`] whose proof is known by what the proof says.
    pub fn norm(&mut self, t: TermId) -> Res<TermId> {
        if !self.terms.has_proj(t) {
            return Ok(t);
        }
        match self.norms.get(&t) {
            Some(&Fact::Done(r)) => return Ok(r),
            // The answer depends on itself. The term stays as it is, which the question further out can still use.
            Some(Fact::Busy) => return Ok(t),
            _ => {}
        }
        self.meter.work(2);
        self.norms.insert(t, Fact::Busy);
        let r = self.norm_parts(t);
        self.norms.insert(t, r.map_or(Fact::Open, Fact::Done));
        r
    }
    fn norm_list(&mut self, l: ListId) -> Res<ListId> {
        if !self.terms.list(l).iter().any(|&t| self.terms.has_proj(t)) {
            return Ok(l);
        }
        let mut out = List::new();
        for t in List::from(self.terms.list(l)) {
            out.push(self.norm(t)?);
        }
        Ok(self.terms.add_list(&out))
    }
    fn norm_parts(&mut self, t: TermId) -> Res<TermId> {
        Ok(match self.terms.get(t) {
            Term::Proj { witness, req, args } => {
                let witness = self.norm(witness)?;
                let args = self.norm_list(args)?;
                self.answer(witness, req, args)?
            }
            Term::Ref { sym, args } => {
                let args = self.norm_list(args)?;
                self.terms.add(Term::Ref { sym, args })
            }
            Term::Func {
                params,
                result,
                throws,
            } => {
                let params = self.norm_list(params)?;
                let result = self.norm(result)?;
                let throws = self.norm(throws)?;
                self.terms.add(Term::Func {
                    params,
                    result,
                    throws,
                })
            }
            Term::Mode { pass, ty } => {
                let ty = self.norm(ty)?;
                self.terms.add(Term::Mode { pass, ty })
            }
            Term::Norm { signed, ty } => {
                let ty = self.norm(ty)?;
                self.terms.add(Term::Norm { signed, ty })
            }
            Term::Dyn(x) => {
                let x = self.norm(x)?;
                self.terms.add(Term::Dyn(x))
            }
            Term::Value { ty, bits } => {
                let ty = self.norm(ty)?;
                self.terms.value(ty, bits)
            }
            Term::Composite { ty, items } => {
                let ty = self.norm(ty)?;
                let items = self.norm_list(items)?;
                self.terms.add(Term::Composite { ty, items })
            }
            Term::Calc { op, ty, args } => {
                let ty = self.norm(ty)?;
                let args = self.norm_list(args)?;
                let args = List::from(self.terms.list(args));
                self.terms.calc(op, ty, &args)
            }
            Term::Pack(items) => {
                let items = self.norm_list(items)?;
                self.terms.add(Term::Pack(items))
            }
            Term::Each(x) => {
                let x = self.norm(x)?;
                self.terms.add(Term::Each(x))
            }
            Term::Expand(x) => {
                let x = self.norm(x)?;
                self.terms.expand(x)
            }
            Term::Opened {
                id,
                interface,
                proof,
            } => {
                let interface = self.norm(interface)?;
                self.terms.add(Term::Opened {
                    id,
                    interface,
                    proof,
                })
            }
            _ => t,
        })
    }

    // Proofs.

    /// The arguments that the members of an interface see: those of the interface, the conforming type and the proof.
    pub fn inside(&mut self, interface: TermId, ty: TermId, proof: TermId) -> ListId {
        let mut args = match self.terms.get(interface) {
            Term::Ref { args, .. } => List::from(self.terms.list(args)),
            _ => List::new(),
        };
        args.push(ty);
        args.push(proof);
        self.terms.add_list(&args)
    }
    /// All arguments of a member of an interface, given the proof through which it is used.
    pub fn requirement_args(
        &mut self,
        cx: GenericsId,
        witness: TermId,
        own: ListId,
    ) -> Res<ListId> {
        let Some((ty, interface)) = self.proven(cx, witness)? else {
            return Ok(ListId::EMPTY);
        };
        let inside = self.inside(interface, ty, witness);
        let mut all = List::from(self.terms.list(inside));
        all.extend_from_slice(self.terms.list(own));
        Ok(self.terms.add_list(&all))
    }
    /// The type and the interface that a proof connects.
    pub fn proven(&mut self, cx: GenericsId, w: TermId) -> Res<Option<(TermId, TermId)>> {
        Ok(match self.terms.get(w) {
            Term::Param(j) => self.generics_table[cx]
                .params
                .get(j as usize)
                .filter(|p| matches!(p.kind, ParamKind::Conforms { .. }))
                .map(|p| (p.subject, p.ty)),
            Term::Ref { sym, args } if self.kind(sym) == Kind::Base => {
                let this = self.this_type(self.syms[sym].parent)?;
                let base = self.type_of(sym)?;
                Some((self.fill(this, args)?, self.fill(base, args)?))
            }
            Term::Proj { witness, req, .. } if self.kind(req) == Kind::Base => {
                let Some((ty, interface)) = self.proven(cx, witness)? else {
                    return Ok(None);
                };
                let inside = self.inside(interface, ty, witness);
                let base = self.type_of(req)?;
                let base = self.fill(base, inside)?;
                let from = self.syms[req].parent;
                if self.kind(from) == Kind::Assoc {
                    let ty = self.terms.add(Term::Proj {
                        witness,
                        req: from,
                        args: ListId::EMPTY,
                    });
                    Some((self.norm(ty)?, base))
                } else {
                    Some((ty, base))
                }
            }
            Term::Opened {
                id,
                interface,
                proof: true,
            } => {
                let ty = self.terms.add(Term::Opened {
                    id,
                    interface,
                    proof: false,
                });
                Some((ty, interface))
            }
            Term::Each(p) => {
                let Some((ty, interface)) = self.proven(cx, p)? else {
                    return Ok(None);
                };
                Some((self.terms.add(Term::Each(ty)), interface))
            }
            _ => None,
        })
    }
    /// Splits a proof whose claim is known into the same proof inside the declaration that makes the claim, that declaration, and its arguments.
    fn rooted(&mut self, w: TermId) -> Res<Option<(TermId, Sym, ListId)>> {
        match self.terms.get(w) {
            Term::Ref { sym, args } if self.kind(sym) == Kind::Base => {
                let parent = self.syms[sym].parent;
                let n = self.generics_len(parent)?;
                let id = self.terms.identity(n);
                let inside = self.terms.add(Term::Ref { sym, args: id });
                Ok(Some((inside, parent, args)))
            }
            Term::Proj { witness, req, args }
                if self.kind(req) == Kind::Base
                    && self.kind(self.syms[req].parent) == Kind::Interface =>
            {
                Ok(self.rooted(witness)?.map(|(w, parent, a)| {
                    let w = self.terms.add(Term::Proj {
                        witness: w,
                        req,
                        args,
                    });
                    (w, parent, a)
                }))
            }
            _ => Ok(None),
        }
    }
    /// What a proof has for a requirement. The term stays a [`Term::Proj`] when the conforming type is not known.
    fn answer(&mut self, witness: TermId, req: Sym, args: ListId) -> Res<TermId> {
        if self.terms.has_error(witness) {
            return Ok(TermId::ERROR);
        }
        // Both forms of a pack distribute over the question.
        if let Term::Pack(items) = self.terms.get(witness) {
            let mut out = List::new();
            for w in List::from(self.terms.list(items)) {
                out.push(self.answer(w, req, args)?);
            }
            let items = self.terms.add_list(&out);
            return Ok(self.terms.add(Term::Pack(items)));
        }
        let stuck = Term::Proj { witness, req, args };
        let Some((inside, owner, outer)) = self.rooted(witness)? else {
            return Ok(self.terms.add(stuck));
        };
        if self.kind(req) == Kind::Base && self.kind(self.syms[req].parent) == Kind::Interface {
            // All proofs of one fact become the first one that the type has, so that equal types have equal arguments.
            let t = self.terms.add(stuck);
            if self.terms.has_params(t) {
                return Ok(t);
            }
            let Some((ty, base)) = self.proven(GenericsId(0), t)? else {
                return Ok(t);
            };
            return Ok(self.find_proof(GenericsId(0), ty, base)?.unwrap_or(t));
        }
        let key = (inside, req);
        let known = match self.answers.get(&key) {
            Some(&Fact::Done(t)) => t,
            Some(Fact::Busy) => return Ok(self.terms.add(stuck)),
            _ => {
                self.answers.insert(key, Fact::Busy);
                let r = self.find_answer(inside, owner, req);
                self.answers.insert(key, r.map_or(Fact::Open, Fact::Done));
                r?
            }
        };
        let mut all = List::from(self.terms.list(outer));
        all.extend_from_slice(self.terms.list(args));
        let all = self.terms.add_list(&all);
        self.fill(known, all)
    }
    /// Looks up a requirement in the type that claims to conform.
    /// The answer uses the parameters of `owner`, followed by those of the requirement itself.
    fn find_answer(&mut self, proof: TermId, owner: Sym, req: Sym) -> Res<TermId> {
        let cx = self.generics(owner)?;
        let Some((ty, interface)) = self.proven(cx, proof)? else {
            return Ok(TermId::ERROR);
        };
        let inside = self.inside(interface, ty, proof);
        let data = self.syms[req];
        match data.kind {
            Kind::Assoc => self.find_assoc(cx, ty, req, inside),
            Kind::Base => {
                // A constraint on an associated type.
                let assoc = self.terms.add(Term::Proj {
                    witness: proof,
                    req: data.parent,
                    args: ListId::EMPTY,
                });
                let subject = self.norm(assoc)?;
                let bound = self.type_of(req)?;
                let bound = self.fill(bound, inside)?;
                Ok(self
                    .find_proof(cx, subject, bound)?
                    .unwrap_or(TermId::ERROR))
            }
            Kind::Global => {
                for f in self.facets(cx, ty)?.iter().filter(|f| f.proof.is_none()) {
                    let found = self
                        .named_in(f.scope, data.name)
                        .iter()
                        .copied()
                        .find(|&s| self.kind(s) == Kind::Global);
                    if let Some(s) = found {
                        if let Some(v) = self.value_of(s)? {
                            return self.fill(v, f.args);
                        }
                        return Ok(self.terms.add(Term::Ref {
                            sym: s,
                            args: f.args,
                        }));
                    }
                }
                Ok(TermId::ERROR)
            }
            k if k.is_accessor() => {
                let member = self.find_member(cx, ty, data.parent, inside)?;
                let Term::Ref { sym, args } = self.terms.get(member) else {
                    return Ok(TermId::ERROR);
                };
                let sym = match self.kind(sym) {
                    Kind::Field => self.field_accessor(sym, data.kind, owner),
                    _ => match self.accessor(sym, data.kind) {
                        Some(a) => a,
                        None => return Ok(TermId::ERROR),
                    },
                };
                Ok(self.terms.add(Term::Ref { sym, args }))
            }
            _ => self.find_member(cx, ty, req, inside),
        }
    }
    fn find_assoc(&mut self, cx: GenericsId, ty: TermId, req: Sym, inside: ListId) -> Res<TermId> {
        let name = self.syms[req].name;
        for f in self.facets(cx, ty)?.iter().filter(|f| f.proof.is_none()) {
            let found = self
                .named_in(f.scope, name)
                .iter()
                .copied()
                .find(|&s| self.kind(s).is_type());
            if let Some(s) = found {
                let t = if self.kind(s) == Kind::Alias {
                    self.type_of(s)?
                } else {
                    self.self_ref(s)?
                };
                return self.fill(t, f.args);
            }
        }
        // An enum answers with the integer type behind it.
        if let Some(e) = self.is_enum(ty)
            && name == self.attrs.enum_tag
        {
            return self.tag_type(e);
        }
        match self.decl(req).init {
            Some(e) => {
                let t = crate::check::Fx::for_decl(self, req)?.value_type(e)?;
                self.fill(t, inside)
            }
            None => Ok(TermId::ERROR),
        }
    }
    /// The function, property or subscript of a type that fulfils a requirement.
    fn find_member(&mut self, cx: GenericsId, ty: TermId, req: Sym, inside: ListId) -> Res<TermId> {
        let data = self.syms[req];
        let base = self.generics_table[cx].params.len() as u32;
        let (outer, all) = {
            let g = self.generics(req)?;
            let g = &self.generics_table[g];
            (
                g.outer.max(self.terms.list(inside).len() as u32),
                g.params.len() as u32,
            )
        };
        let own: List<TermId> = (0..all.saturating_sub(outer))
            .map(|i| self.terms.param(base + i))
            .collect();
        let mut wanted_args = List::from(self.terms.list(inside));
        wanted_args.extend_from_slice(&own);
        let wanted_args = self.terms.add_list(&wanted_args);
        let wanted = self.sig(req)?;
        let wanted = self.fill_sig(wanted, wanted_args)?;
        let facets = self.facets(cx, ty)?;
        let mut near: Option<(Sym, ListId)> = None;
        for f in facets.iter().filter(|f| f.proof.is_none()) {
            for s in List::from(self.named_in(f.scope, data.name)) {
                let kind = self.kind(s);
                if kind == Kind::Field && data.kind == Kind::Property {
                    let t = self.type_of(s)?;
                    if self.fill(t, f.args)? == wanted.result {
                        return Ok(self.terms.add(Term::Ref {
                            sym: s,
                            args: f.args,
                        }));
                    }
                    continue;
                }
                if kind != data.kind {
                    continue;
                }
                let g = self.generics(s)?;
                let g = &self.generics_table[g];
                let extra = g.params.len() as u32 - self.terms.list(f.args).len() as u32;
                if extra != own.len() as u32 {
                    continue;
                }
                let mut args = List::from(self.terms.list(f.args));
                args.extend_from_slice(&own);
                let args = self.terms.add_list(&args);
                let sig = self.sig(s)?;
                let sig = self.fill_sig(sig, args)?;
                if self.same_shape(&sig, &wanted) {
                    return Ok(self.terms.add(Term::Ref { sym: s, args }));
                }
                if near.is_none() && sig.params.len() == wanted.params.len() {
                    near = Some((s, args));
                }
            }
        }
        if self.decl(req).body.is_some() || self.has_accessor_body(req) {
            return Ok(self.terms.add(Term::Ref {
                sym: req,
                args: wanted_args,
            }));
        }
        // The arguments may still fit after conversions, for which the checker writes a function that forwards them.
        if let Some((s, args)) = near
            && data.kind == Kind::Func
        {
            let target = self.terms.add(Term::Ref { sym: s, args });
            return Ok(self.forwarder(target, req, wanted, cx, &own));
        }
        Ok(TermId::ERROR)
    }
    fn has_accessor_body(&self, s: Sym) -> bool {
        self.children_of(s)
            .iter()
            .any(|&c| self.kind(c).is_accessor() && self.decl(c).body.is_some())
    }
    pub(crate) fn fill_sig(&mut self, s: SigId, args: ListId) -> Res<Sig> {
        let mut sig = self.sig_table[s].clone();
        for p in sig.params.iter_mut() {
            p.ty = self.fill(p.ty, args)?;
        }
        sig.result = self.fill(sig.result, args)?;
        sig.throws = self.fill(sig.throws, args)?;
        sig.this_type = self.fill(sig.this_type, args)?;
        Ok(sig)
    }
    fn same_shape(&self, a: &Sig, b: &Sig) -> bool {
        let writes = |s: &Sig| s.this.is_some_and(Pass::writes);
        a.params.len() == b.params.len()
            && self.same_type(a.result, b.result)
            && a.this.is_some() == b.this.is_some()
            && (writes(b) || !writes(a))
            && a.params
                .iter()
                .zip(b.params.iter())
                .all(|(p, q)| p.pass == q.pass && self.same_type(p.ty, q.ty))
    }
    /// Whether two types are equal, no matter how it was proven that their arguments conform.
    pub fn same_type(&self, a: TermId, b: TermId) -> bool {
        if a == b {
            return true;
        }
        match (self.terms.get(a), self.terms.get(b)) {
            (Term::Ref { sym: s, args: x }, Term::Ref { sym: t, args: y }) if s == t => {
                let (x, y) = (self.terms.list(x), self.terms.list(y));
                x.len() == y.len()
                    && x.iter().zip(y).all(|(&a, &b)| {
                        self.same_type(a, b) || self.is_proof(a) && self.is_proof(b)
                    })
            }
            (
                Term::Proj {
                    witness: v,
                    req: s,
                    args: x,
                },
                Term::Proj {
                    witness: w,
                    req: t,
                    args: y,
                },
            ) => s == t && x == y && self.is_proof(v) && self.is_proof(w) && self.same_root(v, w),
            (Term::Dyn(x), Term::Dyn(y)) => self.same_type(x, y),
            _ => false,
        }
    }
    /// The type with the same proof in all places where a proof stands, so that equal types become the same term.
    pub fn without_proofs(&mut self, t: TermId) -> TermId {
        if self.is_proof(t) {
            return TermId::REFL;
        }
        let strip = |w: &mut World, l: ListId| {
            let out: List<TermId> = List::from(w.terms.list(l))
                .iter()
                .map(|&x| w.without_proofs(x))
                .collect();
            w.terms.add_list(&out)
        };
        match self.terms.get(t) {
            Term::Ref { sym, args } if args != ListId::EMPTY => {
                let args = strip(self, args);
                self.terms.add(Term::Ref { sym, args })
            }
            Term::Pack(items) => {
                let items = strip(self, items);
                self.terms.add(Term::Pack(items))
            }
            Term::Dyn(x) => {
                let x = self.without_proofs(x);
                self.terms.add(Term::Dyn(x))
            }
            _ => t,
        }
    }
    fn is_proof(&self, t: TermId) -> bool {
        match self.terms.get(t) {
            Term::Ref { sym, .. } => self.kind(sym) == Kind::Base,
            Term::Proj { req, .. } => self.kind(req) == Kind::Base,
            Term::Opened { proof, .. } => proof,
            Term::Refl => true,
            _ => false,
        }
    }
    /// Whether two derived proofs start from the same promise.
    fn same_root(&self, a: TermId, b: TermId) -> bool {
        let root = |mut t: TermId| {
            while let Term::Proj { witness, .. } = self.terms.get(t) {
                t = witness;
            }
            t
        };
        root(a) == root(b)
    }

    // Functions that fulfil a requirement without being written.

    fn field_accessor(&mut self, field: Sym, kind: Kind, owner: Sym) -> Sym {
        let old = self
            .named_in(field, Name::NONE)
            .iter()
            .copied()
            .find(|&s| self.kind(s) == kind);
        if let Some(s) = old {
            return s;
        }
        let f = self.syms[field];
        let s = self.add_sym(SymData {
            kind,
            name: Name::NONE,
            parent: field,
            flags: f.flags & flag::LIBRARY | flag::MADE,
            ..f
        });
        self.made.insert(s, Made::Field(field));
        let _ = owner;
        s
    }
    fn forwarder(
        &mut self,
        target: TermId,
        req: Sym,
        sig: Sig,
        cx: GenericsId,
        own: &[TermId],
    ) -> TermId {
        let Term::Ref { sym, .. } = self.terms.get(target) else {
            return TermId::ERROR;
        };
        let d = self.syms[sym];
        let s = self.syms.push(SymData {
            kind: Kind::Func,
            flags: d.flags & (flag::LIBRARY | flag::STATIC | flag::MUTATING) | flag::MADE,
            ..d
        });
        self.made.insert(s, Made::Forward(target));
        let n = self.generics_table[cx].params.len() as u32 + own.len() as u32;
        // The function sees the parameters of the type and those of the requirement.
        let mut g = self.generics_table[cx].clone();
        if let Some(&r) = self.generics.get(&req) {
            let r = &self.generics_table[r];
            let start = r.params.len() - own.len();
            for p in &r.params[start..] {
                g.params.push(*p);
            }
        }
        let g = self.generics_table.push(g);
        self.generics.insert(s, g);
        let id = self.sig_table.push(sig);
        self.sigs.insert(s, Fact::Done(id));
        let args = self.terms.identity(n);
        self.terms.add(Term::Ref { sym: s, args })
    }

    /// The function without parameters that gives the default of a parameter or the initial value of a variable.
    pub fn value_function(&mut self, made: Made) -> Res<Sym> {
        let (owner, index, result) = match made {
            Made::Default(f, i) => {
                let sig = self.sig(f)?;
                (f, i, self.sig_table[sig].params[i as usize].ty)
            }
            Made::Init(v) => (v, u32::MAX, self.type_of(v)?),
            _ => return Ok(Sym::NONE),
        };
        if let Some(&s) = self.value_functions.get(&(owner, index)) {
            return Ok(s);
        }
        let d = self.syms[owner];
        // It is no child of its owner, so that no name can mean it.
        let s = self.syms.push(SymData {
            kind: Kind::Func,
            flags: d.flags & flag::LIBRARY | flag::MADE | flag::STATIC,
            ..d
        });
        self.made.insert(s, made);
        let g = self.generics(owner)?;
        self.generics.insert(s, g);
        let id = self.sig_table.push(Sig {
            params: List::new(),
            result,
            throws: TermId::VOID,
            this: None,
            this_type: TermId::ERROR,
            variadic: false,
        });
        self.sigs.insert(s, Fact::Done(id));
        self.value_functions.insert((owner, index), s);
        Ok(s)
    }

    // Facets.

    /// The places where members of a type are found, the nearest first.
    pub fn facets(&mut self, cx: GenericsId, ty: TermId) -> Res<Shared<List<Facet>>> {
        // Only a type with parameters depends on the constraints around it.
        let cx = if self.terms.has_params(ty) {
            cx
        } else {
            GenericsId(0)
        };
        let key = (cx, ty);
        if let Some(f) = self.facets.get(&key) {
            return Ok(f.clone());
        }
        if let Some((_, l)) = self.open_facets.iter().find(|(k, _)| *k == key) {
            self.partial_reads += 1;
            return Ok(Shared::new(l.clone()));
        }
        if self.open_facets.len() > MAX_NESTED {
            return Ok(Shared::new(List::new()));
        }
        self.settle_extensions()?;
        self.meter.work(8);
        let at = self.open_facets.len();
        let reads = self.partial_reads;
        self.open_facets.push((key, List::new()));
        let r = self.find_facets(cx, ty, at);
        self.open_facets.truncate(at + 1);
        let list = self.open_facets.pop().map(|(_, l)| l).unwrap_or_default();
        r?;
        let list = Shared::new(list);
        // An answer that used an unfinished list may lack something. It is kept only when nothing is unfinished any more.
        if self.partial_reads == reads || at == 0 {
            self.facets.insert(key, list.clone());
        }
        Ok(list)
    }
    fn found(&self, at: usize) -> &List<Facet> {
        &self.open_facets[at].1
    }
    fn find_facets(&mut self, cx: GenericsId, ty: TermId, at: usize) -> Res<()> {
        let head = self.head(ty);
        if let Some((sym, args)) = head {
            self.add_type(cx, at, sym, args, ty, 0)?;
        }
        // Promises of the constraints around.
        for j in 0..self.generics_table[cx].params.len() as u32 {
            let p = self.generics_table[cx].params[j as usize];
            if matches!(p.kind, ParamKind::Conforms { optional: false })
                && self.same_type(p.subject, ty)
            {
                let proof = self.terms.param(j);
                self.add_interface(at, p.ty, ty, proof, 0)?;
            }
        }
        match self.terms.get(ty) {
            // The constraints of an associated type.
            Term::Proj { witness, req, .. } if self.kind(req) == Kind::Assoc => {
                if let Some((of, interface)) = self.proven(cx, witness)? {
                    let inside = self.inside(interface, of, witness);
                    for c in List::from(self.children_of(req)) {
                        if self.kind(c) != Kind::Base {
                            continue;
                        }
                        let bound = self.type_of(c)?;
                        let bound = self.fill(bound, inside)?;
                        let proof = self.terms.add(Term::Proj {
                            witness,
                            req: c,
                            args: ListId::EMPTY,
                        });
                        self.add_interface(at, bound, ty, proof, 0)?;
                    }
                }
            }
            // An element of a pack conforms when the pack does.
            Term::Each(pack) => {
                for j in 0..self.generics_table[cx].params.len() as u32 {
                    let p = self.generics_table[cx].params[j as usize];
                    if matches!(p.kind, ParamKind::Conforms { optional: false })
                        && p.subject == pack
                    {
                        let proof = self.terms.param(j);
                        let proof = self.terms.add(Term::Each(proof));
                        self.add_interface(at, p.ty, ty, proof, 0)?;
                    }
                }
            }
            Term::Opened {
                id,
                interface,
                proof: false,
            } => {
                let proof = self.terms.add(Term::Opened {
                    id,
                    interface,
                    proof: true,
                });
                self.add_interface(at, interface, ty, proof, 0)?;
            }
            _ => {}
        }
        // Extensions of anything that fulfils a constraint. One may need what another one adds.
        let general = List::from(self.extensions.get(&Sym::NONE).map_or(&[][..], |l| l));
        loop {
            let mut more = false;
            for &e in &general {
                more |= self.add_extension(cx, at, e, ty, 0)?;
            }
            if !more {
                return Ok(());
            }
        }
    }
    /// Adds a declared type with its extensions, the struct it inherits from and the interfaces it claims.
    fn add_type(
        &mut self,
        cx: GenericsId,
        at: usize,
        sym: Sym,
        args: ListId,
        ty: TermId,
        up: u32,
    ) -> Res<()> {
        self.open_facets[at].1.push(Facet {
            scope: sym,
            args,
            term: ty,
            proof: None,
            up,
        });
        for e in List::from(self.extensions.get(&sym).map_or(&[][..], |l| l)) {
            self.add_extension(cx, at, e, ty, up)?;
        }
        for b in List::from(self.children_of(sym)) {
            if self.kind(b) != Kind::Base {
                continue;
            }
            let base = self.type_of(b)?;
            let base = self.fill(base, args)?;
            match self.terms.get(base) {
                Term::Ref { sym: s, args: a } if self.kind(s) != Kind::Interface => {
                    if self.found(at).iter().any(|f| f.scope == s) {
                        self.cycle_in_bases(sym);
                        continue;
                    }
                    self.add_type(cx, at, s, a, base, up + 1)?;
                }
                Term::Ref { .. } => {
                    let proof = self.terms.add(Term::Ref { sym: b, args });
                    self.add_interface(at, base, ty, proof, up)?;
                }
                _ => {}
            }
        }
        Ok(())
    }
    fn cycle_in_bases(&mut self, s: Sym) {
        let (name, span) = (slag_base::text!("{}", self.sym_name(s)), self.syms[s].span);
        self.error(
            39999,
            span,
            slag_base::text!("'{name}' inherits from itself"),
        );
    }
    fn add_interface(
        &mut self,
        at: usize,
        interface: TermId,
        ty: TermId,
        proof: TermId,
        up: u32,
    ) -> Res<()> {
        let Term::Ref { sym, .. } = self.terms.get(interface) else {
            return Ok(());
        };
        if self.kind(sym) != Kind::Interface
            || self
                .found(at)
                .iter()
                .any(|f| f.proof.is_some() && f.term == interface)
        {
            return Ok(());
        }
        let args = self.inside(interface, ty, proof);
        self.open_facets[at].1.push(Facet {
            scope: sym,
            args,
            term: interface,
            proof: Some(proof),
            up,
        });
        for b in List::from(self.children_of(sym)) {
            if self.kind(b) != Kind::Base {
                continue;
            }
            let base = self.type_of(b)?;
            let base = self.fill(base, args)?;
            let proof = self.terms.add(Term::Proj {
                witness: proof,
                req: b,
                args: ListId::EMPTY,
            });
            self.add_interface(at, base, ty, proof, up)?;
        }
        Ok(())
    }
    /// Adds an extension if it applies to the type.
    fn add_extension(
        &mut self,
        cx: GenericsId,
        at: usize,
        e: Sym,
        ty: TermId,
        up: u32,
    ) -> Res<bool> {
        if self.found(at).iter().any(|f| f.scope == e) {
            return Ok(false);
        }
        let Some(args) = self.match_extension(cx, e, ty)? else {
            return Ok(false);
        };
        self.open_facets[at].1.push(Facet {
            scope: e,
            args,
            term: ty,
            proof: None,
            up,
        });
        for b in List::from(self.children_of(e)) {
            if self.kind(b) != Kind::Base {
                continue;
            }
            let base = self.type_of(b)?;
            let base = self.fill(base, args)?;
            let proof = self.terms.add(Term::Ref { sym: b, args });
            self.add_interface(at, base, ty, proof, up)?;
        }
        Ok(true)
    }
    /// The arguments with which an extension extends exactly this type.
    fn match_extension(&mut self, cx: GenericsId, e: Sym, ty: TermId) -> Res<Option<ListId>> {
        let target = self.type_of(e)?;
        let g = self.generics(e)?;
        if self.generics_table[g].params.is_empty() {
            return Ok((target == ty).then_some(ListId::EMPTY));
        }
        let mut infer = Infer::new(self, g);
        infer.exact = true;
        if !infer.unify(self, cx, target, ty)? {
            return Ok(None);
        }
        infer.solve(self, cx).map(|r| r.ok().map(|s| s.args))
    }
    /// Sorts new extensions by the declaration that they extend.
    fn settle_extensions(&mut self) -> Res<()> {
        while let Some(e) = self.new_extensions.pop() {
            let head = match self.decl(e).ty {
                Some(t) => crate::check::Fx::for_decl(self, e)?.head_of(t)?,
                None => None,
            };
            let Some(head) = head else { continue };
            let l = self.extensions.get_or_insert_with(head, List::new);
            // The order of declaration decides between extensions, not the order in which they were sorted.
            let at = l.iter().position(|&o| o > e).unwrap_or(l.len());
            l.insert(at, e);
        }
        Ok(())
    }

    /// The proof that a type conforms to an interface.
    pub fn find_proof(
        &mut self,
        cx: GenericsId,
        ty: TermId,
        interface: TermId,
    ) -> Res<Option<TermId>> {
        if self.terms.has_error(ty) || self.terms.has_error(interface) {
            return Ok(Some(TermId::ERROR));
        }
        match self.terms.get(ty) {
            Term::Pack(items) => {
                let mut out = List::new();
                for t in List::from(self.terms.list(items)) {
                    match self.find_proof(cx, t, interface)? {
                        Some(p) => out.push(p),
                        None => return Ok(None),
                    }
                }
                let items = self.terms.add_list(&out);
                return Ok(Some(self.terms.add(Term::Pack(items))));
            }
            Term::Expand(p) => {
                return Ok(self
                    .find_proof(cx, p, interface)?
                    .map(|p| self.terms.add(Term::Expand(p))));
            }
            _ => {}
        }
        let facets = self.facets(cx, ty)?;
        let mut proofs = facets
            .iter()
            .filter(|f| f.up == 0)
            .filter_map(|f| f.proof.map(|p| (f.term, p)));
        let same = proofs
            .clone()
            .find(|(t, _)| *t == interface)
            .or_else(|| proofs.find(|(t, _)| self.same_type(*t, interface)));
        Ok(same.map(|(_, p)| p))
    }
}
