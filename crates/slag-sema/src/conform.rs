//! Where the members of a type are, and what proves that a type conforms to an interface.
//!
//! A proof is a term. [`Term::Ref`] to a [`Kind::Base`] is the claim of a declaration, and [`Term::Param`] is the promise of a constraint.
//! [`Term::Proj`] derives one proof from another: from `T : IDerived` follows `T : IBase` when `IDerived` inherits from `IBase`.

use crate::infer::Infer;
use crate::world::*;
use slag_base::{Diag, List, Name, Shared, text};
use slag_ir::{ListId, Pass, Sym, Term, TermId};

/// How many extensions may justify each other before a type counts as wrong.
const MAX_NESTED: usize = 64;

/// How many structs may inherit from each other, as many as types may lie in each other.
const MAX_BASES: u32 = 128;

impl World {
    /// Whether a function was made to compute a default argument.
    pub fn gives_default(&self, s: Sym) -> bool {
        matches!(self.made.get(&s), Some(Made::Default(..)))
    }
    /// Replaces parameters, and then everything that has become known by that.
    pub fn fill(&mut self, t: TermId, args: ListId) -> Res<TermId> {
        let t = self.terms.subst(t, args);
        self.norm(t)
    }
    pub fn fill_list(&mut self, l: ListId, args: ListId) -> Res<ListId> {
        let l = self.terms.subst_args(l, args);
        self.norm_list(l)
    }

    /// Whether a term may stand for another one.
    fn is_question(&self, t: TermId) -> bool {
        self.terms.has_proj(t) || self.is_linked && self.terms.is_late(t)
    }
    /// Replaces every [`Term::Proj`] whose proof is known by what the proof says, and in a program every name that waited for it by what it means.
    pub fn norm(&mut self, t: TermId) -> Res<TermId> {
        if !self.is_question(t) {
            return Ok(t);
        }
        match self.norms.get(&t) {
            Some(&Fact::Done(r)) => return Ok(r),
            // The answer depends on itself. The term stays as it is, which the question further out can still use.
            Some(Fact::Busy) => {
                self.partial_reads += 1;
                return Ok(t);
            }
            _ => {}
        }
        self.meter.work(2);
        let reads = self.partial_reads;
        self.norms.insert(t, Fact::Busy);
        let r = self.norm_parts(t);
        let fact = self.fact_of(r, reads);
        self.norms.insert(t, fact);
        r
    }
    fn norm_list(&mut self, l: ListId) -> Res<ListId> {
        if !self.terms.list(l).iter().any(|&t| self.is_question(t)) {
            return Ok(l);
        }
        let mut out = List::new();
        for t in List::from(self.terms.list(l)) {
            out.push(self.norm(t)?);
        }
        Ok(self.terms.add_list(&out))
    }
    fn norm_parts(&mut self, t: TermId) -> Res<TermId> {
        if let Term::Proj { witness, req, args } = self.terms.get(t) {
            let witness = self.norm(witness)?;
            let args = self.norm_list(args)?;
            return self.answer(witness, req, args);
        }
        let old = t;
        let t = self.with_parts(t, World::norm)?;
        if t != old && matches!(self.terms.get(old), Term::Expand { .. }) {
            // The pack has just become known, and what stands for each of its elements can have an answer now.
            return self.norm(t);
        }
        match self.terms.get(t) {
            Term::Ref { sym, args } if self.is_linked && self.terms.is_decided_later(sym) => {
                self.meant(sym, args)
            }
            _ => self.measured(t),
        }
    }
    /// Puts another term in the place of each part of a term. A [`Term::Proj`] has no parts here, because its proof decides what it means.
    pub(crate) fn with_parts(
        &mut self,
        t: TermId,
        mut f: impl FnMut(&mut World, TermId) -> Res<TermId>,
    ) -> Res<TermId> {
        let term = self.terms.get(t);
        if let Term::Proj { .. } = term {
            return Ok(t);
        }
        let parts: List<TermId> = self.terms.parts(term).collect();
        let mut new = List::new();
        for &x in &parts {
            new.push(f(self, x)?);
        }
        if new == parts {
            return Ok(t);
        }
        let mut new = new.into_iter();
        Ok(self
            .terms
            .rebuild(t, &mut |_, x, _| new.next().unwrap_or(x)))
    }

    /// Puts something else in the place of every [`Term::Opened`]. `f` gets its number, its interface, and whether it is the proof.
    pub fn replace_opened(
        &mut self,
        t: TermId,
        f: &mut dyn FnMut(&mut World, u32, TermId, bool) -> TermId,
    ) -> Res<TermId> {
        if !self.terms.has_opened(t) {
            return Ok(t);
        }
        let t = match self.terms.get(t) {
            Term::Opened {
                id,
                interface,
                proof,
            } => {
                let interface = self.replace_opened(interface, f)?;
                return Ok(f(self, id, interface, proof));
            }
            Term::Proj { witness, req, args } => {
                let witness = self.replace_opened(witness, f)?;
                let mut own = List::new();
                for x in List::from(self.terms.list(args)) {
                    own.push(self.replace_opened(x, f)?);
                }
                let args = self.terms.add_list(&own);
                self.terms.add(Term::Proj { witness, req, args })
            }
            _ => self.with_parts(t, |w, x| w.replace_opened(x, f))?,
        };
        self.norm(t)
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
            Term::Proj { witness, req, .. }
                if matches!(self.kind(req), Kind::Base | Kind::Constraint) =>
            {
                let Some((ty, interface)) = self.proven(cx, witness)? else {
                    return Ok(None);
                };
                let Some(c) = self.claim(req)? else {
                    return Ok(None);
                };
                let inside = self.inside(interface, ty, witness);
                Some((self.fill(c.subject, inside)?, self.fill(c.bound, inside)?))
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
            Term::Each { pack, out } => {
                let Some((ty, interface)) = self.proven(cx, pack)? else {
                    return Ok(None);
                };
                Some((self.terms.each(ty, out), interface))
            }
            Term::End { pack, last } => {
                let known = self.proven(cx, pack)?;
                known.map(|(ty, interface)| (self.terms.end(ty, last), interface))
            }
            Term::Trim { pack, last } => {
                let known = self.proven(cx, pack)?;
                known.map(|(ty, interface)| (self.terms.trim(ty, last), interface))
            }
            Term::Branch {
                pack,
                empty,
                filled,
            } => {
                let (a, b) = (self.proven(cx, empty)?, self.proven(cx, filled)?);
                let (Some((empty, interface)), Some((filled, _))) = (a, b) else {
                    return Ok(None);
                };
                Some((self.terms.branch(pack, empty, filled), interface))
            }
            _ => None,
        })
    }
    /// Splits a proof whose claim is known into the same proof inside the declaration that makes the claim, that declaration, and its arguments.
    fn rooted(&mut self, w: TermId) -> Res<Option<(TermId, Sym, ListId)>> {
        match self.terms.get(w) {
            Term::Ref { sym, args } if self.kind(sym) == Kind::Base => {
                let parent = self.syms[sym].parent;
                if self.hides_type(parent) {
                    return Ok(None);
                }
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
        // A pack of proofs has a pack of answers.
        if self.terms.is_pack_type(witness) {
            let mut out = List::new();
            for w in self.terms.entries(witness) {
                if let Term::Expand { pattern, over } = self.terms.get(w) {
                    let answer = self.answer(pattern, req, args)?;
                    let all = self.terms.expand(answer, over);
                    out.extend(self.terms.entries(all));
                } else {
                    out.push(self.answer(w, req, args)?);
                }
            }
            return Ok(self.terms.pack(&out));
        }
        // Looking into both sides would not end for a type that uses itself with a smaller pack.
        if let Term::Branch { .. } = self.terms.get(witness) {
            return Ok(self.terms.add(Term::Proj { witness, req, args }));
        }
        if let Some(half) = self.half_of_both(witness, req) {
            return Ok(half);
        }
        let stuck = Term::Proj { witness, req, args };
        let Some((inside, owner, outer)) = self.rooted(witness)? else {
            // The derivative of a derivative has the type of the derivative.
            if let Term::Proj {
                witness: first,
                req: through,
                ..
            } = self.terms.get(witness)
                && self.syms[req].name == self.attrs.differential
                && self.syms[through].parent == req
            {
                return self.answer(first, req, args);
            }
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
        let Some(known) = self.known_answer(inside, owner, req)? else {
            return Ok(self.terms.add(stuck));
        };
        let mut all = List::from(self.terms.list(outer));
        all.extend_from_slice(self.terms.list(args));
        let all = self.terms.add_list(&all);
        self.fill(known, all)
    }
    /// `None` while the same question is being answered.
    fn known_answer(&mut self, inside: TermId, owner: Sym, req: Sym) -> Res<Option<TermId>> {
        let key = (inside, req);
        match self.answers.get(&key) {
            Some(&Fact::Done(t)) => Ok(Some(t)),
            Some(Fact::Busy) => {
                self.partial_reads += 1;
                Ok(None)
            }
            _ => {
                let reads = self.partial_reads;
                self.answers.insert(key, Fact::Busy);
                self.open_answers += 1;
                let r = self.seen_as(false, |w| w.find_answer(inside, owner, req));
                self.open_answers -= 1;
                let fact = self.fact_of(r, reads);
                self.answers.insert(key, fact);
                r.map(Some)
            }
        }
    }
    /// What the declaration behind a proof has for a requirement, with the parameters that both see. An error term when it has nothing.
    pub(crate) fn stored_answer(&mut self, proof: TermId, req: Sym) -> Res<TermId> {
        let Some((inside, owner, _)) = self.rooted(proof)? else {
            return Ok(TermId::ERROR);
        };
        Ok(self
            .known_answer(inside, owner, req)?
            .unwrap_or(TermId::ERROR))
    }
    /// Looks up a requirement in the type that claims to conform.
    /// The answer uses the parameters of `owner`, followed by those of the requirement itself.
    fn find_answer(&mut self, proof: TermId, owner: Sym, req: Sym) -> Res<TermId> {
        let cx = self.generics(owner)?;
        let Some((ty, interface)) = self.proven(cx, proof)? else {
            return Ok(TermId::ERROR);
        };
        let inside = self.inside(interface, ty, proof);
        if let Some((how, base)) = self.origin(req) {
            let t = self.known_answer(proof, owner, base)?;
            return self.derive(how, t.unwrap_or(TermId::ERROR));
        }
        let data = self.syms[req];
        match data.kind {
            Kind::Assoc => match self.find_assoc(cx, ty, owner, req, inside)? {
                TermId::ERROR => self.made_answer(owner, cx, ty, req, inside),
                // Whoever asks makes values of this type, and an interface as such has none.
                t => Ok(self.as_value_type(t)),
            },
            Kind::Base | Kind::Constraint => {
                let Some(c) = self.claim(req)? else {
                    return Ok(TermId::ERROR);
                };
                let subject = self.fill(c.subject, inside)?;
                let bound = self.fill(c.bound, inside)?;
                Ok(self
                    .find_proof(cx, subject, bound)?
                    .unwrap_or(TermId::ERROR))
            }
            Kind::Global => {
                for f in self.places(cx, ty, owner)? {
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
                let member = self.find_member(cx, ty, owner, data.parent, Some(req), inside)?;
                let Term::Ref { sym, args } = self.terms.get(member) else {
                    return Ok(TermId::ERROR);
                };
                let sym = match self.kind(sym) {
                    k if k.is_accessor() => sym,
                    Kind::Field | Kind::Bits => self.field_accessor(sym, data.kind, owner),
                    _ => match self.accessor(sym, data.kind) {
                        Some(a) => a,
                        None => return Ok(TermId::ERROR),
                    },
                };
                Ok(self.terms.add(Term::Ref { sym, args }))
            }
            _ => match self.find_member(cx, ty, owner, req, None, inside)? {
                TermId::ERROR => self.made_answer(owner, cx, ty, req, inside),
                t => Ok(t),
            },
        }
    }
    /// Where the members of a type are that can fulfil what `owner` claims.
    ///
    /// Those beside the claim go first, because every extension can bring its own answers for another variant of an interface.
    fn places(&mut self, cx: GenericsId, ty: TermId, owner: Sym) -> Res<List<Facet>> {
        let facets = self.facets(cx, ty)?;
        let (own, others): (List<Facet>, List<Facet>) = facets
            .iter()
            .copied()
            .filter(|f| f.proof.is_none())
            .partition(|f| f.scope == owner);
        Ok(own.into_iter().chain(others).collect())
    }
    fn find_assoc(
        &mut self,
        cx: GenericsId,
        ty: TermId,
        owner: Sym,
        req: Sym,
        inside: ListId,
    ) -> Res<TermId> {
        let name = self.syms[req].name;
        for f in self.places(cx, ty, owner)? {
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
    ///
    /// For the `accessor` of a requirement the result can also be a function that does the same with a member that differs.
    fn find_member(
        &mut self,
        cx: GenericsId,
        ty: TermId,
        owner: Sym,
        req: Sym,
        accessor: Option<Sym>,
        inside: ListId,
    ) -> Res<TermId> {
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
        let places = self.places(cx, ty, owner)?;
        // Structs without constructors can be made from the values of their fields.
        let mut near: Option<Sym> = match data.kind {
            Kind::Ctor => self
                .head(ty)
                .map(|(s, _)| s)
                .filter(|&s| self.kind(s) == Kind::Struct),
            _ => None,
        };
        let own_type = self.head(ty).map(|(s, _)| s);
        // A method of the base takes the base, so it needs a function that picks out the base first.
        let mut inherited = false;
        let mut behind: Option<GenericsId> = None;
        for f in &places {
            for s in List::from(self.named_in(f.scope, data.name)) {
                let kind = self.kind(s);
                if matches!(kind, Kind::Field | Kind::Bits) && data.kind == Kind::Property {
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
                near.get_or_insert(s);
                let g = self.generics(s)?;
                let g = &self.generics_table[g];
                let extra = g.params.len() as u32 - self.terms.list(f.args).len() as u32;
                if (extra == 0) != own.is_empty() {
                    continue;
                }
                let (mut around, mut args) = (cx, f.args);
                if extra > 0 {
                    around = match behind {
                        Some(g) => g,
                        None => self.around_requirement(cx, req, wanted_args, own.len())?,
                    };
                    behind = Some(around);
                    // The two may ask for the same in another order, and a function that asks for less still does what is wanted.
                    match self.args_from(around, s, f.args)? {
                        Ok(found) => args = found,
                        Err(_) => continue,
                    }
                }
                let sig = self.sig(s)?;
                let sig = self.fill_sig(sig, args)?;
                if inherited || !self.same_shape(around, &sig, &wanted)? {
                    continue;
                }
                if kind == Kind::Func
                    && sig.this.is_some()
                    && self.kind(f.scope) == Kind::Struct
                    && Some(f.scope) != own_type
                {
                    inherited = true;
                    near = Some(s);
                    continue;
                }
                return Ok(self.terms.add(Term::Ref { sym: s, args }));
            }
        }
        if self.has_default(req) && !inherited {
            // A method that a call fits wins over the default even when its signature differs, as if it were written for the interface.
            if let Some(near) = near.filter(|_| data.kind == Kind::Func) {
                let cx = self.around_requirement(cx, req, wanted_args, own.len())?;
                let made = self.forwarder(near, ty, req, wanted, cx);
                if let Term::Ref { sym, .. } = self.terms.get(made)
                    && self.forwards(sym)?
                {
                    return Ok(made);
                }
            }
            return Ok(self.terms.add(Term::Ref {
                sym: req,
                args: wanted_args,
            }));
        }
        // A call may still fit, with conversions or generic arguments, so the checker writes a function with that call.
        let Some(near) = near else {
            return Ok(TermId::ERROR);
        };
        let (sym, sig) = match (data.kind, accessor) {
            (Kind::Func | Kind::Ctor, _) => (req, wanted),
            (Kind::Subscript, Some(a)) => {
                let sig = self.sig(a)?;
                (a, self.fill_sig(sig, wanted_args)?)
            }
            (Kind::Subscript, None) => {
                let args = self.terms.identity(base);
                return Ok(self.terms.add(Term::Ref { sym: near, args }));
            }
            _ => return Ok(TermId::ERROR),
        };
        let cx = self.around_requirement(cx, sym, wanted_args, own.len())?;
        Ok(self.forwarder(near, ty, sym, sig, cx))
    }
    /// Whether an interface itself says what a requirement does for a type that has nothing of its own.
    pub(crate) fn has_default(&self, req: Sym) -> bool {
        match self.kind(req) {
            Kind::Property | Kind::Subscript => self.children_of(req).iter().any(|&c| {
                self.kind(c).is_accessor() && !self.is_unwritten(c) && self.decl(c).body.is_some()
            }),
            _ => self.decl(req).body.is_some(),
        }
    }
    /// Whether this is the `get` of a property that names no accessors, as in `property int p { }`.
    /// It shares the declaration of the property, whose braces are not the body of a function.
    pub fn is_unwritten(&self, s: Sym) -> bool {
        let d = &self.syms[s];
        d.kind.is_accessor() && d.decl == self.syms[d.parent].decl
    }
    /// A signature for these arguments.
    pub fn fill_sig(&mut self, s: SigId, args: ListId) -> Res<Sig> {
        let mut sig = self.sig_table[s].clone();
        for p in sig.params.iter_mut() {
            p.ty = self.fill(p.ty, args)?;
        }
        sig.result = self.fill(sig.result, args)?;
        sig.throws = self.fill(sig.throws, args)?;
        sig.this_type = self.fill(sig.this_type, args)?;
        Ok(sig)
    }
    pub(crate) fn same_shape(&mut self, cx: GenericsId, a: &Sig, b: &Sig) -> Res<bool> {
        let writes = |s: &Sig| s.this.is_some_and(Pass::writes);
        if a.params.len() != b.params.len()
            || a.this.is_some() != b.this.is_some()
            || writes(a) && !writes(b)
            || a.gives_place != b.gives_place
            || !self.equal(cx, a.result, b.result)?
            || !self.equal(cx, a.throws, b.throws)?
        {
            return Ok(false);
        }
        for (p, q) in a.params.iter().zip(b.params.iter()) {
            let is_same = p.pass == q.pass && (q.is_shared || !p.is_shared);
            if !is_same || !self.equal(cx, p.ty, q.ty)? {
                return Ok(false);
            }
        }
        Ok(true)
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
                        // The same position holds a proof in both, but a parameter does not show that it is one.
                        self.same_type(a, b) || self.is_proof(a) || self.is_proof(b)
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
            ) => s == t && x == y && self.is_proof(v) && self.is_proof(w) && self.same_owner(v, w),
            (Term::Dyn(x), Term::Dyn(y)) => self.same_type(x, y),
            (Term::Pack(x), Term::Pack(y)) => {
                let (x, y) = (self.terms.list(x), self.terms.list(y));
                x.len() == y.len() && x.iter().zip(y).all(|(&a, &b)| self.same_type(a, b))
            }
            (
                Term::Expand {
                    pattern: a,
                    over: x,
                },
                Term::Expand {
                    pattern: b,
                    over: y,
                },
            ) => self.same_type(a, b) && self.same_type(x, y),
            (
                Term::End { pack: x, last: a } | Term::Trim { pack: x, last: a },
                Term::End { pack: y, last: b } | Term::Trim { pack: y, last: b },
            ) => {
                let is_end = |t| matches!(self.terms.get(t), Term::End { .. });
                a == b && is_end(x) == is_end(y) && self.same_type(x, y)
            }
            (
                Term::Branch {
                    pack: p,
                    empty: a,
                    filled: x,
                },
                Term::Branch {
                    pack: q,
                    empty: b,
                    filled: y,
                },
            ) => self.same_type(p, q) && self.same_type(a, b) && self.same_type(x, y),
            _ => false,
        }
    }
    /// The type with the same proof in all places where a proof stands, so that equal types become the same term.
    pub fn without_proofs(&mut self, t: TermId) -> TermId {
        // A type can be in itself on 2^n ways, such as `P<P<int, int>, P<int, int>>`.
        if let Some(&known) = self.bare.get(&t) {
            return known;
        }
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
        let bare = match self.terms.get(t) {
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
            _ => return t,
        };
        self.bare.insert(t, bare);
        bare
    }
    pub(crate) fn is_proof(&self, t: TermId) -> bool {
        match self.terms.get(t) {
            Term::Ref { sym, .. } => self.kind(sym) == Kind::Base,
            Term::Proj { req, .. } => matches!(self.kind(req), Kind::Base | Kind::Constraint),
            Term::Opened { proof, .. } => proof,
            Term::Refl => true,
            Term::Pack(items) => {
                let items = self.terms.list(items);
                !items.is_empty() && items.iter().all(|&t| self.is_proof(t))
            }
            Term::Each { pack: t, .. }
            | Term::Expand { pattern: t, .. }
            | Term::End { pack: t, .. }
            | Term::Trim { pack: t, .. }
            | Term::Branch { empty: t, .. } => self.is_proof(t),
            _ => false,
        }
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
    /// A function that does what a requirement says by calling the members of the type with its name. `near` is one of those members.
    ///
    /// `cx` has the parameters that the function sees.
    fn forwarder(&mut self, near: Sym, ty: TermId, req: Sym, sig: Sig, cx: GenericsId) -> TermId {
        let mut sig = sig;
        for p in sig.params.iter_mut() {
            // It belongs to the file of the interface.
            p.decl = None;
        }
        let d = self.syms[near];
        let r = self.syms[req];
        let kind = match r.kind {
            Kind::Ctor => Kind::Func,
            k => k,
        };
        let name = match r.kind.is_accessor() {
            true => self.syms[r.parent].name,
            false => r.name,
        };
        // Private members of the type can be meant, so the function stands inside of it.
        let parent = if self.kind(near).is_type() || kind.is_accessor() {
            near
        } else {
            d.parent
        };
        let s = self.syms.push(SymData {
            kind,
            parent,
            flags: d.flags & flag::LIBRARY | r.flags & (flag::STATIC | flag::MUTATING) | flag::MADE,
            ..d
        });
        self.made.insert(s, Made::Forward(ty, name));
        self.generics.insert(s, Some(cx));
        let n = self.generics_table[cx].params.len() as u32;
        let id = self.sig_table.push(sig);
        self.sigs.insert(s, Fact::Done(id));
        let args = self.terms.identity(n);
        self.terms.add(Term::Ref { sym: s, args })
    }
    /// The parameters of a type with the last `own` parameters of a requirement behind them.
    ///
    /// `args` are what the requirement gets: what its interface knows about the type, and the parameters behind those of the type.
    pub(crate) fn around_requirement(
        &mut self,
        cx: GenericsId,
        req: Sym,
        args: ListId,
        own: usize,
    ) -> Res<GenericsId> {
        let mut g = self.generics_table[cx].clone();
        (g.outer, g.own) = (g.params.len() as u32, 0);
        // A requirement without parameters shares the entry of its interface.
        if own > 0
            && let Some(&Some(r)) = self.generics.get(&req)
        {
            let r = &self.generics_table[r];
            g.own = r.own;
            for mut p in List::from(&r.params[r.params.len() - own..]) {
                // What is known about a parameter names it by its number, which is another one here.
                p.subject = self.fill(p.subject, args)?;
                p.ty = self.fill(p.ty, args)?;
                g.params.push(p);
            }
        }
        Ok(self.generics_table.push(g))
    }
    /// The arguments with which a function takes the parameters of a requirement, or what keeps it from that.
    ///
    /// `cx` has the parameters of the requirement behind those of the type, and `outer` are the arguments for what stands around the function.
    pub(crate) fn args_from(
        &mut self,
        cx: GenericsId,
        s: Sym,
        outer: ListId,
    ) -> Res<Result<ListId, &'static str>> {
        const OTHER: &str = "has other generic parameters than are asked for";
        const MORE: &str = "asks for more of a generic parameter than the interface promises";
        let g = self.generics(s)?;
        let first = self.terms.list(outer).len();
        if self.generics_table[g].outer as usize != first {
            return Ok(Err(OTHER));
        }
        // What is no proof stands in the same order in both.
        let given = |w: &World, g: GenericsId| -> List<(usize, ParamKind)> {
            let g = &w.generics_table[g];
            let params = g.params.iter().enumerate().skip(g.outer as usize);
            let params = params.map(|(i, p)| (i, p.kind));
            params.filter(|(_, k)| !k.is_proof()).collect()
        };
        let (has, wanted) = (given(self, g), given(self, cx));
        if !has.iter().map(|p| p.1).eq(wanted.iter().map(|p| p.1)) {
            return Ok(Err(OTHER));
        }
        let mut infer = Infer::new(self, g);
        for (i, t) in List::from(self.terms.list(outer)).into_iter().enumerate() {
            infer.give(i, t);
        }
        for (&(i, _), &(j, _)) in has.iter().zip(&wanted) {
            infer.give(i, self.terms.param(j as u32));
        }
        let solved = infer.solve(self, cx)?;
        Ok(solved.map(|s| s.args).map_err(|_| MORE))
    }

    /// The function for the value that a parameter or a field gets when nobody names one.
    pub fn default_function(&mut self, owner: Sym, index: u32) -> Res<Sym> {
        self.value_function(match self.kind(owner) {
            Kind::Field => Made::Init(owner),
            _ => Made::Default(owner, index),
        })
    }
    /// The function without parameters that gives the default of a parameter or the initial value of a variable.
    pub fn value_function(&mut self, made: Made) -> Res<Sym> {
        let (owner, index, result) = match made {
            Made::Default(f, i) => {
                let sig = self.sig(f)?;
                (f, i, self.sig_table[sig].params[i as usize].ty)
            }
            Made::Init(v) | Made::Start(v) => (v, u32::MAX, self.type_of(v)?),
            _ => return Ok(Sym::NONE),
        };
        if let Some(&s) = self.value_functions.get(&(owner, index)) {
            return Ok(s);
        }
        let g = self.generics(owner)?;
        let d = self.syms[owner];
        // It is no child of its owner, so that no name can mean it.
        let s = self.syms.push(SymData {
            kind: Kind::Func,
            flags: d.flags & flag::LIBRARY | flag::MADE | flag::STATIC,
            ..d
        });
        self.made.insert(s, made);
        self.generics.insert(s, Some(g));
        let id = self.sig_table.push(Sig {
            params: List::new(),
            result,
            throws: TermId::VOID,
            this: None,
            this_type: TermId::ERROR,
            variadic: false,
            gives_place: false,
            no_diff_result: false,
            no_diff_this: false,
        });
        self.sigs.insert(s, Fact::Done(id));
        self.value_functions.insert((owner, index), s);
        Ok(s)
    }

    // Facets.

    /// Whether nothing is unfinished on which an answer could depend.
    pub(crate) fn is_at_rest(&self) -> bool {
        self.open_facets.is_empty()
            && self.open_claims == 0
            && self.open_answers == 0
            && self.unsorted == 0
            && self.filling.is_empty()
    }
    /// What to store of an answer. One that used something unfinished may be wrong, and is kept only when nothing is unfinished any more.
    ///
    /// `reads` is what [`World::partial_reads`] was before.
    fn fact_of(&self, r: Res<TermId>, reads: u32) -> Fact<TermId> {
        match r {
            Ok(t) if self.partial_reads == reads || self.is_at_rest() => Fact::Done(t),
            _ => Fact::Open,
        }
    }
    /// Notes that an answer builds on one of [`World::drafts`].
    pub(crate) fn read_draft(&mut self) {
        self.partial_reads += 1;
        self.drafts.reads += 1;
    }
    /// Whether an answer is unfinished only because constraints are still being read. It stays right until the next one is.
    ///
    /// The arguments are what [`World::partial_reads`] and [`Drafts::reads`] were before.
    pub(crate) fn is_draft(&self, reads: u32, drafts: u32) -> bool {
        self.drafts.reads != drafts && self.partial_reads - reads == self.drafts.reads - drafts
    }
    /// Forgets the answers that something new about generic parameters can change.
    pub(crate) fn end_drafts(&mut self) {
        self.drafts.facets.clear();
        self.drafts.canons.clear();
    }
    /// Whether the constraints of these parameters are still being read.
    fn is_being_filled(&self, g: GenericsId) -> bool {
        let is_it = |s| self.generics.get(s) == Some(&Some(g));
        self.filling.iter().any(is_it)
    }
    /// The places where members of a type are found, the nearest first.
    pub fn facets(&mut self, cx: GenericsId, ty: TermId) -> Res<Shared<List<Facet>>> {
        // Only a type with parameters depends on the constraints around it.
        let cx = if self.terms.has_params(ty) {
            cx
        } else {
            GenericsId(0)
        };
        let ty = self.canon(cx, ty)?;
        let key = (cx, ty);
        if let Some(f) = self.facets.get(&key) {
            return Ok(f.clone());
        }
        if let Some(f) = self.drafts.facets.get(&key) {
            let f = f.clone();
            self.read_draft();
            return Ok(f);
        }
        if let Some(open) = self.open_facets.iter_mut().find(|l| l.key == key) {
            open.reads += 1;
            self.partial_reads += 1;
            return Ok(Shared::new(open.facets.clone()));
        }
        if self.open_facets.len() > MAX_NESTED {
            self.partial_reads += 1;
            return Ok(Shared::new(List::new()));
        }
        self.settle_extensions()?;
        self.meter.work(8);
        let at = self.open_facets.len();
        let (reads, before) = (self.partial_reads, self.drafts.reads);
        self.open_facets.push(OpenFacets {
            key,
            facets: List::new(),
            reads: 0,
        });
        let r = self.find_facets(cx, ty, at);
        self.open_facets.truncate(at + 1);
        let open = self.open_facets.pop();
        r?;
        let (list, own_reads) = open.map_or_else(Default::default, |l| (l.facets, l.reads));
        let drafts = self.drafts.reads - before;
        if self.partial_reads - reads == own_reads + drafts {
            // Nothing but this list was read before it was finished, and now it is.
            self.partial_reads = reads + drafts;
        }
        let list = Shared::new(list);
        let is_outermost = self.is_at_rest();
        let unread = core::mem::take(&mut self.unread_claims);
        if is_outermost && !unread.is_empty() {
            for c in unread {
                self.claim(c)?;
            }
            return self.facets(cx, ty);
        }
        self.unread_claims = unread;
        // An answer that used something unfinished may lack something. It is kept only when nothing is unfinished any more.
        if self.partial_reads == reads || is_outermost {
            self.facets.insert(key, list.clone());
        } else if self.is_draft(reads, before) {
            self.drafts.facets.insert(key, list.clone());
        }
        Ok(list)
    }
    fn found(&self, at: usize) -> &List<Facet> {
        &self.open_facets[at].facets
    }
    fn find_facets(&mut self, cx: GenericsId, ty: TermId, at: usize) -> Res<()> {
        if self.unsorted > 0 {
            self.partial_reads += 1;
        } else if self.is_being_filled(cx) {
            self.read_draft();
        }
        let head = self.head(ty);
        if let Some((sym, args)) = head {
            self.add_type(cx, at, sym, args, ty, 0)?;
        }
        // Promises of the constraints around.
        for j in 0..self.generics_table[cx].params.len() as u32 {
            let p = self.generics_table[cx].params[j as usize];
            if matches!(p.kind, ParamKind::Conforms { optional: false })
                && self.equal(cx, p.subject, ty)?
            {
                let proof = self.terms.param(j);
                self.add_interface(at, p.ty, ty, proof, 0)?;
            }
        }
        // Promises of the interfaces to which the type belongs, also under its other names.
        if self.is_open(ty) {
            let mut add = |w: &mut World, c: crate::equal::Claim, proof: TermId| {
                if w.equal(cx, c.subject, ty)? {
                    w.add_interface(at, c.bound, ty, proof, 0)?;
                }
                Ok(())
            };
            // What is said about the type itself comes first, because what is equal to it may be named through that.
            self.claims_about(cx, ty, false, &mut add)?;
            for name in self.class_of(cx, ty)? {
                if name != ty {
                    self.claims_about(cx, name, false, &mut add)?;
                }
            }
        }
        match self.terms.get(ty) {
            // An element of a pack conforms when the pack does.
            Term::Each { pack, out } => {
                for (interface, proofs) in self.promises_about(cx, pack) {
                    let proof = self.terms.each(proofs, out);
                    self.add_interface(at, interface, ty, proof, 0)?;
                }
            }
            Term::End { pack, last } => {
                for (interface, proofs) in self.promises_about(cx, pack) {
                    let proof = self.terms.end(proofs, last);
                    self.add_interface(at, interface, ty, proof, 0)?;
                }
            }
            // What both types can do does not depend on which one it is.
            Term::Branch {
                pack,
                empty,
                filled,
            } => {
                let of_empty = self.facets(cx, empty)?;
                for f in of_empty.iter() {
                    let Some(a) = f.proof else { continue };
                    let Some(b) = self.find_proof(cx, filled, f.term)? else {
                        continue;
                    };
                    let proof = self.terms.branch(pack, a, b);
                    self.add_interface(at, f.term, ty, proof, 0)?;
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
        let general = self.extensions_of(Sym::NONE)?;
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
        self.open_facets[at].facets.push(Facet {
            scope: sym,
            args,
            term: ty,
            proof: None,
            up,
        });
        for e in self.extensions_of(sym)? {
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
                    if up == MAX_BASES {
                        let span = self.syms[b].span;
                        let d =
                            Diag::error(39997, span, "too many structs inherit from each other")
                                .help(text!("they may do so {MAX_BASES} levels deep"));
                        self.diags.push(d);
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
        // Proofs lie in each other as interfaces do, and one that is too large has become an error.
        if self.kind(sym) != Kind::Interface
            || proof == TermId::ERROR
            || self
                .found(at)
                .iter()
                .any(|f| f.proof.is_some() && f.term == interface)
        {
            return Ok(());
        }
        let args = self.inside(interface, ty, proof);
        self.open_facets[at].facets.push(Facet {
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
        self.open_facets[at].facets.push(Facet {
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
        if self.is_being_filled(g) {
            // Without its constraints it would fit too much.
            self.partial_reads += 1;
            return Ok(None);
        }
        let mut infer = Infer::new(self, g);
        infer.exact = true;
        if !infer.unify(self, cx, target, ty)? {
            return Ok(None);
        }
        infer.solve(self, cx).map(|r| r.ok().map(|s| s.args))
    }
    /// The extensions of a declaration. [`Sym::NONE`] stands for those that extend a generic parameter.
    fn extensions_of(&mut self, sym: Sym) -> Res<List<Sym>> {
        self.read_extensions(sym);
        self.settle_extensions()?;
        Ok(List::from(self.extensions.get(&sym).map_or(&[][..], |l| l)))
    }
    /// Sorts new extensions by the declaration that they extend.
    pub(crate) fn settle_extensions(&mut self) -> Res<()> {
        while let Some(e) = self.new_extensions.pop() {
            if e == self.known.both_proof {
                continue;
            }
            self.unsorted += 1;
            let head = self.head_of_extension(e);
            self.unsorted -= 1;
            let head = match head {
                Ok(Some(head)) => head,
                Ok(None) => continue,
                Err(stop) => {
                    self.new_extensions.push(e);
                    return Err(stop);
                }
            };
            // The order of declaration decides between extensions, not the order in which they were read or sorted.
            // Those of the library come first, although they may be read later.
            let order = |s: Sym| (!self.has(s, flag::LIBRARY), s);
            let old = self.extensions.get(&head).map_or(&[][..], |l| l);
            let at = old.partition_point(|&o| order(o) < order(e));
            let l = self.extensions.get_or_insert_with(head, List::new);
            l.insert(at, e);
        }
        Ok(())
    }
    pub(crate) fn head_of_extension(&mut self, e: Sym) -> Res<Option<Sym>> {
        match self.decl(e).ty {
            Some(t) => crate::check::Fx::for_decl(self, e)?.head_of(t),
            None => Ok(None),
        }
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
                        Some(p) => out.extend(match self.terms.get(t) {
                            Term::Expand { .. } => self.terms.entries(p),
                            _ => List::from([p]),
                        }),
                        None => return Ok(None),
                    }
                }
                return Ok(Some(self.terms.pack(&out)));
            }
            Term::Expand { pattern, over } => {
                let proof = self.find_proof(cx, pattern, interface)?;
                return Ok(proof.map(|p| {
                    let all = self.terms.expand(p, over);
                    self.terms.pack(&[all])
                }));
            }
            // An element of a known pack conforms when all of them do.
            Term::Each { pack, out } if self.terms.is_pack_type(pack) => {
                let proof = self.find_proof(cx, pack, interface)?;
                return Ok(proof.map(|p| self.terms.each(p, out)));
            }
            // So do the elements that are left when one is taken away.
            Term::Trim { pack, last } => {
                let proof = self.find_proof(cx, pack, interface)?;
                return Ok(proof.map(|p| self.terms.trim(p, last)));
            }
            // The word only says how a texture stores the values. They can do what those of the type can.
            Term::Norm { ty, .. } => return self.find_proof(cx, ty, interface),
            _ => {}
        }
        let facets = self.facets(cx, ty)?;
        let proofs = facets
            .iter()
            .filter(|f| f.up == 0)
            .filter_map(|f| f.proof.map(|p| (f.term, p)));
        let same = proofs
            .clone()
            .find(|(t, _)| *t == interface)
            .or_else(|| proofs.clone().find(|(t, _)| self.same_type(*t, interface)));
        if let Some((_, p)) = same {
            return Ok(Some(p));
        }
        let all: List<(TermId, TermId)> = proofs.collect();
        for (t, p) in all {
            if self.equal(cx, t, interface)? {
                return Ok(Some(p));
            }
        }
        if let Term::Dyn(inner) = self.terms.get(ty)
            && let Some(p) = self.prove_box(cx, inner, interface)?
        {
            return Ok(Some(p));
        }
        self.prove_both(cx, ty, interface)
    }
}
