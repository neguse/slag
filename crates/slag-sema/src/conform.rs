//! Where the members of a type are, and what proves that a type conforms to an interface.
//!
//! A proof is a term. [`Term::Ref`] to a [`Kind::Base`] is the claim of a declaration, and [`Term::Param`] is the promise of a constraint.
//! [`Term::Proj`] derives one proof from another: from `T : IDerived` follows `T : IBase` when `IDerived` inherits from `IBase`.

use crate::infer::Infer;
use crate::knowledge::Promise;
use crate::nearest::{Line, Pairs, Part};
use crate::world::*;
use slag_base::{Code, Diag, List, Map, Name, Set, Severity, Shared, Span, Stop};
use slag_ir::{Calc, ListId, Pass, Sym, Term, TermId, Terms};
use slag_syntax::Expr;

/// How many extensions may justify each other before a type counts as wrong.
const MAX_NESTED: usize = 64;

/// How often a search may run into [`MAX_NESTED`] before this limit halves.
///
/// An extension can ask for something about a bigger type, for which the same extension asks again, and so on without an end.
/// Every level asks at least twice, so that with a fixed limit there would be 2 to the power of 64 questions.
const MAX_CUTS: u32 = 16;

/// How much of a search may be repeated because something in it was unfinished.
///
/// Constraints that ask about each other can make each part of a search begin many of the others again.
/// Such a search would take a time that doubles with every step on the way. Upstream runs out of its stack there.
const MAX_AGAIN: u32 = 1 << 20;

/// The same for the search for the members of a type, which is that much more work than looking up one answer.
const FACETS: u32 = 32;

/// How many structs may inherit from each other, as many as types may lie in each other. Who follows them stops there, and the check of the declarations reports it.
pub(crate) const MAX_BASES: u32 = 128;

/// How many interfaces may inherit from each other. Their proofs lie in each other too, and other terms have to fit around the longest one.
pub(crate) const MAX_INHERITED: u32 = 96;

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
        let known = self.norms.get(&t).copied();
        match known {
            Some(Fact::Done(r)) => return Ok(r),
            // The answer depends on itself. The term stays as it is, which the question further out can still use.
            Some(Fact::Busy) => {
                if let Some(first) = self.sizing.iter().position(|&(size, _)| size == t) {
                    return Err(Stop::Circle(self.sizing.len() - first));
                }
                self.partial_reads += 1;
                return Ok(t);
            }
            Some(Fact::Open) if self.is_lost(1) => {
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
            let found = self.answer(witness, req, args)?;
            // What follows from a claim is another claim, and the program can have come to a third one before.
            return match self.has_agreed() && self.is_proof(found) {
                true => self.agreed(found),
                false => Ok(found),
            };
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
        self.replace_in(t, f, &mut Map::new())
    }
    /// `known` has the parts that are done. A type can have the same part in many places, and then twice as often with each level.
    fn replace_in(
        &mut self,
        t: TermId,
        f: &mut dyn FnMut(&mut World, u32, TermId, bool) -> TermId,
        known: &mut Map<TermId, TermId>,
    ) -> Res<TermId> {
        if !self.terms.has_opened(t) {
            return Ok(t);
        }
        if let Some(&new) = known.get(&t) {
            return Ok(new);
        }
        self.meter.work(1);
        let new = match self.terms.get(t) {
            Term::Opened {
                id,
                interface,
                proof,
            } => {
                let interface = self.replace_in(interface, f, known)?;
                f(self, id, interface, proof)
            }
            Term::Proj { witness, req, args } => {
                let witness = self.replace_in(witness, f, known)?;
                let mut own = List::new();
                for x in List::from(self.terms.list(args)) {
                    own.push(self.replace_in(x, f, known)?);
                }
                let args = self.terms.add_list(&own);
                let new = self.terms.add(Term::Proj { witness, req, args });
                self.norm(new)?
            }
            _ => {
                let new = self.with_parts(t, |w, x| w.replace_in(x, f, known))?;
                self.norm(new)?
            }
        };
        known.insert(t, new);
        Ok(new)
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
    pub fn rooted(&mut self, w: TermId) -> Res<Option<(TermId, Sym, ListId)>> {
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
            let t = self.terms.add(stuck);
            if self.terms.has_params(t) {
                return Ok(t);
            }
            // An extension of all types that fulfil a constraint knows only these about the type, and nothing of what else the type claims.
            if self.is_general(owner)
                && let Some(known) = self.known_answer(inside, owner, req)?
                && known != TermId::ERROR
            {
                return match self.rooted(known)? {
                    Some((_, by, _)) if by == owner => Ok(self.claim_with(known, outer)),
                    _ => self.fill(known, outer),
                };
            }
            // Otherwise all proofs of one fact become the first one that the type has, so that equal types have equal arguments.
            let Some((ty, base)) = self.proven(GenericsId(0), t)? else {
                return Ok(t);
            };
            // That is the first one for the module that makes the claim. What other modules say does not change what a claim has.
            let cx = self.root_generics(owner);
            return match self.find_proof(cx, ty, base)? {
                // An extension gets the first claim that fits, and that one can have something else for what follows from it.
                Some(found) if found != t => self.norm(found),
                _ => Ok(t),
            };
        }
        let Some(known) = self.known_answer(inside, owner, req)? else {
            return Ok(self.terms.add(stuck));
        };
        let mut all = List::from(self.terms.list(outer));
        all.extend_from_slice(self.terms.list(args));
        let all = self.terms.add_list(&all);
        self.fill(known, all)
    }
    /// The same proof with other arguments for the declaration that makes the claim.
    pub fn claim_with(&mut self, proof: TermId, args: ListId) -> TermId {
        let same = match self.terms.get(proof) {
            Term::Proj {
                witness,
                req,
                args: own,
            } => Term::Proj {
                witness: self.claim_with(witness, args),
                req,
                args: own,
            },
            Term::Ref { sym, .. } => Term::Ref { sym, args },
            _ => return proof,
        };
        self.terms.add(same)
    }
    /// `None` while the same question is being answered.
    fn known_answer(&mut self, inside: TermId, owner: Sym, req: Sym) -> Res<Option<TermId>> {
        let kind = self.kind(req);
        // One member answers for all accessors, because everybody who uses the member asks it for its own accessors.
        if kind.is_accessor() {
            let whole = self.syms[req].parent;
            let answer = self.known_answer(inside, owner, whole)?;
            return Ok(answer.map(|t| match self.terms.get(t) {
                // Which member it is will only be known with the type.
                Term::Proj { witness, args, .. } => {
                    self.terms.add(Term::Proj { witness, req, args })
                }
                _ => self.accessor_of(t, kind),
            }));
        }
        let key = (inside, req);
        let known = self.answers.get(&key).copied();
        match known {
            Some(Fact::Done(t)) => Ok(Some(t)),
            Some(Fact::Busy) => {
                self.partial_reads += 1;
                Ok(None)
            }
            Some(Fact::Open) if self.is_lost(1) => {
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
    /// The accessor of the property or subscript that a term means, or an error term when it has none of this kind.
    fn accessor_of(&mut self, member: TermId, kind: Kind) -> TermId {
        let Term::Ref { sym, args } = self.terms.get(member) else {
            return TermId::ERROR;
        };
        match self.accessor(sym, kind) {
            Some(sym) => self.terms.add(Term::Ref { sym, args }),
            None => TermId::ERROR,
        }
    }
    /// What the declaration behind a proof has for a requirement, with the parameters that both see. An error term when it has nothing.
    pub fn stored_answer(&mut self, proof: TermId, req: Sym) -> Res<TermId> {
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
        // What only follows from a claim has the answers of the claim that counts.
        let is_member = !matches!(self.kind(req), Kind::Base | Kind::Constraint);
        if is_member
            && self.claimant(proof).0 > 0
            && let Some(first) = self.find_proof(cx, ty, interface)?
            && !self.terms.has_error(first)
            && self
                .rooted(first)?
                .is_none_or(|(inside, ..)| inside != proof)
            && !self.repeats(cx, proof, first)?
        {
            let g = self.generics(req)?;
            let g = &self.generics_table[g];
            let outer = g.outer.max(self.terms.list(inside).len() as u32);
            let own = (g.params.len() as u32).saturating_sub(outer);
            let base = self.generics_table[cx].params.len() as u32;
            let own: List<TermId> = (0..own).map(|i| self.terms.param(base + i)).collect();
            let own = self.terms.add_list(&own);
            return self.answer(first, req, own);
        }
        let data = self.syms[req];
        let found = match data.kind {
            Kind::Assoc => match self.find_assoc(cx, ty, owner, proof, req, inside)? {
                TermId::ERROR => TermId::ERROR,
                t if self.names_itself(t, proof, req) => {
                    return self.made_answer(owner, cx, ty, req, inside);
                }
                // Whoever asks makes values of this type, and an interface as such has none.
                t => return Ok(self.as_value_type(t)),
            },
            Kind::Base | Kind::Constraint => {
                let Some(c) = self.claim(req)? else {
                    return Ok(TermId::ERROR);
                };
                let subject = self.fill(c.subject, inside)?;
                let bound = self.fill(c.bound, inside)?;
                return Ok(self
                    .find_proof(cx, subject, bound)?
                    .unwrap_or(TermId::ERROR));
            }
            Kind::Global => return self.find_constant(cx, ty, owner, proof, req, inside),
            _ => self.find_member(cx, ty, owner, proof, req, inside)?,
        };
        if found != TermId::ERROR {
            return Ok(found);
        }
        // What the compiler would write must not hide that the type has something else under the name.
        for f in self.places(cx, ty, owner, proof)? {
            if !self.named_in(f.scope, data.name).is_empty() {
                return Ok(TermId::ERROR);
            }
        }
        self.made_answer(owner, cx, ty, req, inside)
    }
    /// Whether a type gives as its derivative only another name for its derivative. That says nothing, so the compiler makes it.
    pub(crate) fn names_itself(&self, t: TermId, proof: TermId, req: Sym) -> bool {
        let itself = Term::Proj {
            witness: proof,
            req,
            args: ListId::EMPTY,
        };
        self.syms[req].parent == self.known.differentiable && self.terms.get(t) == itself
    }
    /// Whether a type gives only the name of its derivative and no type for it.
    pub(crate) fn is_left_to_compiler(&self, alias: Sym, req: Sym) -> bool {
        let ast = self.ast_of(alias);
        let ty = ast.decls[self.syms[alias].decl].ty;
        let is_name = |e| ast.exprs[e] == Expr::Name(self.syms[alias].name);
        self.syms[req].parent == self.known.differentiable && ty.is_some_and(is_name)
    }
    /// Where the members of a type are that can fulfil what `owner` claims with a proof.
    ///
    /// Those beside the claim go first, because every extension can bring its own answers for another variant of an interface.
    /// But as upstream has it, this is so only for the interface that the claim names, and not for those that this one inherits from.
    pub(crate) fn places(
        &mut self,
        cx: GenericsId,
        ty: TermId,
        owner: Sym,
        proof: TermId,
    ) -> Res<List<Facet>> {
        let facets = self.facets(cx, ty)?;
        let is_named = self.claimant(proof).0 == 0;
        let mut places: List<Facet> = facets.iter().copied().collect();
        places.retain(|f| f.proof.is_none());
        let here = self.module_of(owner);
        // A module knows its own extensions before those that it imports, whatever the rest of the program has.
        let is_imported = |f: &Facet| {
            self.kind(f.scope) == Kind::Extension
                && !self.has(f.scope, flag::LIBRARY)
                && self.module_of(f.scope) != here
        };
        places.sort_by_key(|f| (!(is_named && f.scope == owner), f.up, is_imported(f)));
        Ok(places)
    }
    fn find_assoc(
        &mut self,
        cx: GenericsId,
        ty: TermId,
        owner: Sym,
        proof: TermId,
        req: Sym,
        inside: ListId,
    ) -> Res<TermId> {
        let name = self.syms[req].name;
        for f in self.places(cx, ty, owner, proof)? {
            let found = self
                .named_in(f.scope, name)
                .iter()
                .copied()
                .find(|&s| self.kind(s).is_type());
            if let Some(s) = found {
                let t = match self.kind(s) {
                    // Its type is what is being asked here, so asking for it would lead back.
                    Kind::Alias if self.is_left_to_compiler(s, req) => {
                        let witness = self.terms.list(inside).last().copied();
                        return Ok(self.terms.add(Term::Proj {
                            witness: witness.unwrap_or(TermId::ERROR),
                            req,
                            args: ListId::EMPTY,
                        }));
                    }
                    Kind::Alias => self.type_of(s)?,
                    _ => self.self_ref(s)?,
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
    /// The constant of a type that fulfils a requirement. Whoever uses it knows its type and calculates with its value, so nothing else can stand in for it.
    fn find_constant(
        &mut self,
        cx: GenericsId,
        ty: TermId,
        owner: Sym,
        proof: TermId,
        req: Sym,
        inside: ListId,
    ) -> Res<TermId> {
        let wanted = self.type_of(req)?;
        let wanted = self.fill(wanted, inside)?;
        for f in self.places(cx, ty, owner, proof)? {
            for s in List::from(self.named_in(f.scope, self.syms[req].name)) {
                if !self.is_static_const(s) {
                    continue;
                }
                let has = self.type_of(s)?;
                let has = self.fill(has, f.args)?;
                if !self.equal(cx, has, wanted)? {
                    continue;
                }
                if let Some(v) = self.value_of(s)? {
                    return self.fill(v, f.args);
                }
                let var = self.terms.add(Term::Ref {
                    sym: s,
                    args: f.args,
                });
                // Generic code names a number here, and not the variable that the program puts it into when it starts.
                return Ok(
                    match self.is_countable(wanted) && !self.terms.is_decided_later(s) {
                        true => self.terms.calc(Calc::Read, wanted, &[var]),
                        false => var,
                    },
                );
            }
        }
        Ok(TermId::ERROR)
    }
    /// Whether a declaration says `static const`, which is what an interface asks for.
    pub(crate) fn is_static_const(&self, s: Sym) -> bool {
        self.kind(s) == Kind::Global && self.has(s, flag::STATIC) && self.has(s, flag::CONST)
    }
    /// The function, property or subscript of a type that fulfils a requirement.
    ///
    /// When nothing there is exactly what the interface asks for, the checker writes a member that uses what the type has under the name.
    fn find_member(
        &mut self,
        cx: GenericsId,
        ty: TermId,
        owner: Sym,
        proof: TermId,
        req: Sym,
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
        // Structs without constructors can be made from the values of their fields.
        let mut near: Option<Sym> = match data.kind {
            Kind::Ctor => self
                .head(ty)
                .map(|(s, _)| s)
                .filter(|&s| self.kind(s) == Kind::Struct),
            _ => None,
        };
        let mut behind: Option<GenericsId> = None;
        let mut fitting: List<(Sym, ListId)> = List::new();
        'places: for f in &self.places(cx, ty, owner, proof)? {
            // A constructor of the base makes only a part of the value.
            if data.kind == Kind::Ctor && f.up > 0 {
                continue;
            }
            for s in List::from(self.named_in(f.scope, data.name)) {
                let kind = self.kind(s);
                if kind != data.kind {
                    // A variable can do what a property does, but it has no accessors that somebody could call.
                    if data.kind == Kind::Property && kind.is_variable() {
                        near.get_or_insert(s);
                    }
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
                if !self.same_shape(around, &sig, &wanted)? || !self.has_accessors_of(s, req) {
                    continue;
                }
                // A member of the base takes the base, so it needs somebody who picks out the base first.
                if sig.this.is_some() && f.up > 0 {
                    near = Some(s);
                    break 'places;
                }
                fitting.push((s, args));
            }
        }
        // Of several members with the same types, the first one counts that has the derivatives too.
        if fitting.len() > 1 && matches!(data.kind, Kind::Func | Kind::Ctor) {
            for (sym, args) in fitting.clone() {
                if self.agrees_in_derivatives(sym, req)? {
                    return Ok(self.terms.add(Term::Ref { sym, args }));
                }
            }
        }
        if let Some(&(sym, args)) = fitting.first() {
            return Ok(self.terms.add(Term::Ref { sym, args }));
        }
        // Without a value, the accessors of a subscript would have nothing whose elements they could name.
        if data.kind == Kind::Subscript && wanted.this.is_none() {
            near = None;
        }
        let has_default = self.has_default(req);
        // Arrays, vectors and what refers to them have elements without declaring a subscript.
        if data.kind == Kind::Subscript && wanted.this.is_some() && !has_default {
            near.get_or_insert(owner);
        }
        // A call may still fit, with conversions or generic arguments, so the checker writes a function with that call.
        if let Some(near) = near {
            let cx = self.around_requirement(cx, req, wanted_args, own.len())?;
            let made = self.forwarder(near, ty, req, wanted_args, cx)?;
            // What a call fits wins over the default even when its signature differs, as if it were written for the interface.
            if !has_default || self.forwards(made)?.unfit.is_none() {
                let args = self
                    .terms
                    .identity(self.generics_table[cx].params.len() as u32);
                return Ok(self.terms.add(Term::Ref { sym: made, args }));
            }
        }
        Ok(match has_default {
            true => self.terms.add(Term::Ref {
                sym: req,
                args: wanted_args,
            }),
            false => TermId::ERROR,
        })
    }
    /// Whether a property or subscript has every accessor that a requirement asks for, and none of them changes more than the requirement allows.
    fn has_accessors_of(&self, s: Sym, req: Sym) -> bool {
        self.accessors(req).iter().all(|&r| {
            self.accessor(s, self.kind(r))
                .is_some_and(|a| !self.changes_this(a) || self.changes_this(r))
        })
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
        a == b || self.is_same_part(a, b, &mut Set::new())
    }
    /// The same for two parts of the types. `seen` has the pairs that have been compared, and the first one that differs ends everything, so they are equal.
    fn is_same_part(&self, a: TermId, b: TermId, seen: &mut Set<(TermId, TermId)>) -> bool {
        if a == b || self.terms.is_tall(a) && !seen.insert((a, b)) {
            return true;
        }
        match (self.terms.get(a), self.terms.get(b)) {
            (Term::Ref { sym: s, args: x }, Term::Ref { sym: t, args: y }) if s == t => {
                let (x, y) = (self.terms.list(x), self.terms.list(y));
                x.len() == y.len()
                    && x.iter().zip(y).all(|(&a, &b)| {
                        // The same position holds a proof in both, but a parameter does not show that it is one.
                        self.is_proof(a) || self.is_proof(b) || self.is_same_part(a, b, seen)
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
            (Term::Dyn(x), Term::Dyn(y)) => self.is_same_part(x, y, seen),
            (Term::Pack(x), Term::Pack(y)) => {
                let (x, y) = (self.terms.list(x), self.terms.list(y));
                x.len() == y.len()
                    && x.iter()
                        .zip(y)
                        .all(|(&a, &b)| self.is_same_part(a, b, seen))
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
            ) => self.is_same_part(a, b, seen) && self.is_same_part(x, y, seen),
            (
                Term::End { pack: x, last: a } | Term::Trim { pack: x, last: a },
                Term::End { pack: y, last: b } | Term::Trim { pack: y, last: b },
            ) => {
                let is_end = |t| matches!(self.terms.get(t), Term::End { .. });
                a == b && is_end(x) == is_end(y) && self.is_same_part(x, y, seen)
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
            ) => {
                self.is_same_part(p, q, seen)
                    && self.is_same_part(a, b, seen)
                    && self.is_same_part(x, y, seen)
            }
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
    pub fn is_proof(&self, t: TermId) -> bool {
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
    // Members that fulfil a requirement without being written.

    /// A member that does what a requirement says with whatever the type has under its name.
    ///
    /// `near` is one of the members with that name, or the declaration that claims to conform.
    /// `args` are what the requirement gets, and `cx` has the parameters that the member sees.
    fn forwarder(
        &mut self,
        near: Sym,
        ty: TermId,
        req: Sym,
        args: ListId,
        cx: GenericsId,
    ) -> Res<Sym> {
        let (d, name) = (self.syms[near], self.syms[req].name);
        // Everything that can stop comes before the first declaration.
        let mut parts = List::new();
        for r in [req].into_iter().chain(self.accessors(req)) {
            let sig = self.sig(r)?;
            let mut sig = self.fill_sig(sig, args)?;
            for p in sig.params.iter_mut() {
                // It belongs to the file of the interface.
                p.decl = None;
            }
            parts.push((r, sig));
        }
        // Private members of the type can be meant, so the member stands inside of it.
        let mut parent = match d.kind.has_members() {
            true => near,
            false => d.parent,
        };
        let mut made = Sym::NONE;
        for (r, sig) in parts {
            const PASSED: u32 =
                flag::STATIC | flag::MUTATING | flag::NONMUTATING | flag::CONST_REF | flag::BY_REF;
            let r = self.syms[r];
            let data = SymData {
                kind: match r.kind {
                    Kind::Ctor => Kind::Func,
                    k => k,
                },
                parent,
                flags: d.flags & flag::LIBRARY | r.flags & PASSED | flag::MADE,
                ..d
            };
            let s = match made.is_none() {
                // Nobody can find it under its name, because only the proof leads to it.
                true => self.syms.push(data),
                false => self.add_sym(SymData {
                    name: Name::NONE,
                    ..data
                }),
            };
            if made.is_none() {
                (made, parent) = (s, s);
            }
            let is_promise = self.syms[req].parent == self.known.default_initializable;
            let how = match is_promise {
                true => Made::Promised(ty),
                false => Made::Forward(ty, name),
            };
            self.made.insert(s, how);
            self.generics.insert(s, Some(cx));
            let id = self.sig_table.push(sig);
            self.sigs.insert(s, Fact::Done(id));
        }
        Ok(made)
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
        // A constructor of its type can give a field a value, too.
        if self.kind(owner) == Kind::Field
            && let Some(f) = self.start_function(owner)?
        {
            return Ok(f);
        }
        self.value_function(match self.kind(owner) {
            Kind::Field => Made::Init(owner),
            _ => Made::Default(owner, index),
        })
    }
    /// The function without parameters that gives the default of a parameter or the initial value of a variable.
    ///
    /// A default that uses `this` belongs to the same value as the function whose parameter it is for.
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
        let (mut this, mut this_type) = (None, TermId::ERROR);
        if let Made::Default(f, i) = made
            && self.default_reads_this(f, i)?
        {
            let sig = self.sig(f)?;
            (this, this_type) = (self.sig_table[sig].this, self.sig_table[sig].this_type);
        }
        let alone = if this.is_none() { flag::STATIC } else { 0 };
        // It is no child of its owner, so that no name can mean it.
        let s = self.syms.push(SymData {
            kind: Kind::Func,
            flags: d.flags & (flag::LIBRARY | flag::MUTATING | flag::BY_REF | flag::CONST_REF)
                | flag::MADE
                | alone,
            ..d
        });
        self.made.insert(s, made);
        self.generics.insert(s, Some(g));
        let id = self.sig_table.push(Sig {
            params: List::new(),
            result,
            throws: TermId::VOID,
            this,
            this_type,
            variadic: false,
            gives_place: false,
            place_is_fixed: false,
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
        !self.is_left_open
            && self.open_facets.is_empty()
            && self.open_claims == 0
            && self.open_answers == 0
            && self.unsorted == 0
            && self.looking == 0
            && self.in_use == 0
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
    /// Whether an answer is unfinished only because constraints are still being read. It stays right until the next one is taken in.
    ///
    /// The arguments are what [`World::partial_reads`] and [`Drafts::reads`] were before.
    pub(crate) fn is_draft(&self, reads: u32, drafts: u32) -> bool {
        self.drafts.reads != drafts && self.partial_reads - reads == self.drafts.reads - drafts
    }
    /// Forgets the answers that something new about generic parameters can change.
    pub(crate) fn end_drafts(&mut self) {
        self.drafts.facets.clear();
    }
    /// Whether the constraints of these parameters are still being read.
    pub(crate) fn is_being_filled(&self, g: GenericsId) -> bool {
        let is_it = |s| self.generics.get(s) == Some(&Some(g));
        self.filling.iter().any(is_it)
    }
    /// The places where members of a type are found, the nearest first.
    pub fn facets(&mut self, cx: GenericsId, ty: TermId) -> Res<Shared<List<Facet>>> {
        // What a type claims comes before the question which claim counts in a program.
        if self.is_agreeing() && !self.terms.has_late() {
            return self.seen_as(false, |w| w.facets(cx, ty));
        }
        // Only a type with parameters depends on the constraints around it.
        let place = |w: &World, ty: TermId| match w.terms.has_params(ty) {
            true => cx,
            false => w.root_of(cx),
        };
        let ty = self.canon(place(self, ty), ty)?;
        let cx = place(self, ty);
        let key = (cx, ty);
        let version = |w: &World| match w.is_open(ty) {
            true => w.known_version(cx),
            false => 0,
        };
        let now = version(self);
        if let Some(f) = self.facets.get(&key)
            && f.version == now
        {
            return Ok(f.list.clone());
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
        let is_first = self.is_at_rest();
        if is_first && self.has_grown {
            // In the middle of a search nothing is kept that lacks what is still being looked for.
            // What is in the type would be looked for again and again, and how much is found would depend on how far the search has come.
            for part in self.unknown_inside(cx, ty) {
                // Only a type that has no other name is certain to be smaller. `T.Part == Box<T.Part>` would lead from one to the other without an end.
                if self.canon(place(self, part), part)? == part {
                    self.facets(cx, part)?;
                }
            }
        }
        if self.is_cut(ty) || self.is_lost(FACETS) {
            self.partial_reads += 1;
            return Ok(Shared::new(List::new()));
        }
        self.settle_extensions()?;
        self.meter.work(8);
        let at = self.open_facets.len();
        let (reads, before) = (self.partial_reads, self.drafts.reads);
        self.open_facets.push(OpenFacets {
            is_first,
            ..OpenFacets::new(key)
        });
        let mut r = self.find_facets(cx, ty, at);
        self.open_facets.truncate(at + 1);
        if r.is_ok() && self.open_facets[at].begins_again {
            self.open_facets.pop();
            (self.partial_reads, self.drafts.reads) = (reads, before);
            return self.facets(cx, ty);
        }
        if r.is_ok() && self.open_facets[at].lacks_claims {
            r = self.settle_claims(cx, ty, at);
        }
        let open = self.open_facets.pop();
        r?;
        let (list, own_reads) = open.map_or_else(Default::default, |l| (l.facets, l.reads));
        let drafts = self.drafts.reads - before;
        if self.partial_reads - reads == own_reads + drafts {
            // Nothing but this list was read before it was finished, and now it is.
            self.partial_reads = reads + drafts;
        }
        if own_reads > 0 && at < self.failed_inside {
            self.news += 1;
            self.failed_inside = 0;
        }
        let list = Shared::new(list);
        let is_outermost = self.is_at_rest();
        if is_outermost && !self.unread_claims.is_empty() {
            self.read_last_claims()?;
            return self.facets(cx, ty);
        }
        if version(self) != now {
            // Searching has brought up something that the first part of the search did not know.
            return self.facets(cx, ty);
        }
        // An answer that used something unfinished may lack something. It is kept only when nothing is unfinished any more.
        if self.partial_reads == reads || is_outermost {
            let list = list.clone();
            self.facets.insert(key, Facets { version: now, list });
        } else if self.is_draft(reads, before) {
            self.drafts.facets.insert(key, list.clone());
        }
        Ok(list)
    }
    /// Whether a type has another one in it.
    fn is_made_of(&self, ty: TermId, part: TermId) -> bool {
        let (mut open, mut seen) = (List::from([ty]), Set::new());
        while let Some(t) = open.pop() {
            for x in self.terms.parts(self.terms.get(t)) {
                if x == part {
                    return true;
                }
                if self.terms.height(x) > self.terms.height(part) && seen.insert(x) {
                    open.push(x);
                }
            }
        }
        false
    }
    /// The types in a type for which there is no answer yet, the innermost first.
    fn unknown_inside(&self, cx: GenericsId, ty: TermId) -> List<TermId> {
        let (mut inside, mut seen) = (List::new(), Set::new());
        let (mut next, mut at) = (Some(ty), 0);
        while let Some(t) = next {
            for x in self.terms.parts(self.terms.get(t)) {
                let cx = match self.terms.has_params(x) {
                    true => cx,
                    false => self.root_of(cx),
                };
                let is_type = self.terms.type_of_value(x).is_none() && !self.is_proof(x);
                if is_type && self.facets.get(&(cx, x)).is_none() && seen.insert(x) {
                    inside.push(x);
                }
            }
            next = inside.get(at).copied();
            at += 1;
        }
        inside.retain(|&x| {
            let term = self.terms.get(x);
            matches!(
                term,
                Term::Ref { .. } | Term::Proj { .. } | Term::Param(_) | Term::Scalar(_)
            )
        });
        inside.reverse();
        inside
    }
    /// Whether the search has come so far from the type with which it began that it stops at this one.
    fn is_cut(&mut self, ty: TermId) -> bool {
        if !self.has_grown
            && let Some(asking) = self.open_facets.last().map(|l| l.key.1)
            && self.is_made_of(ty, asking)
        {
            self.has_grown = true;
            let first = &mut self.open_facets[0];
            first.begins_again = first.is_first;
        }
        if self.open_facets.first().is_some_and(|l| l.begins_again) {
            return true;
        }
        let height = |t: TermId| self.terms.height(t) as usize;
        let mut open = self.open_facets.iter().map(|l| height(l.key.1));
        let Some(start) = open.next() else {
            self.cuts = 0;
            return false;
        };
        // What is in a type is never too far away. There is an end to that, and an answer can depend on it that must not change with what was asked before.
        let (mut least, mut steps) = (start, 0);
        for next in open.chain([height(ty)]) {
            (least, steps) = match next < least {
                true => (next, 0),
                false => (least, steps + 1),
            };
        }
        let most = MAX_NESTED >> (self.cuts / MAX_CUTS).min(MAX_NESTED.ilog2());
        // The proof for a type contains the one for the next bigger type, so the proofs need several times as much room as the types.
        let room = (Terms::MAX_HEIGHT as usize).saturating_sub(start) / 4;
        let is_cut = steps > most
            || height(ty) > least + most.min(room)
            || self.open_facets.len() > MAX_NESTED;
        self.cuts += is_cut as u32;
        is_cut
    }
    /// Counts a part of a search that may have been done before, and says whether the search ends here instead.
    fn is_lost(&mut self, work: u32) -> bool {
        if self.is_at_rest() {
            self.again = 0;
            return false;
        }
        // Each search that was given up leaves less for the next one, so that many of them end soon as well.
        let most = MAX_AGAIN >> self.lost.min(MAX_AGAIN.ilog2());
        if self.again > most {
            return true;
        }
        self.again += work;
        if self.again > most {
            self.lost += 1;
            let asked = self.asked.last().map(|a| a.about());
            let place = asked.filter(|_| self.trying.is_none());
            let place = self.syms[place.unwrap_or(self.trying)].span;
            let what = "the search for what the types here conform to does not come to an end";
            let help = "let the constraints of extensions ask about the type itself and about what is in it, and not about types that are made of it";
            self.report_once(Diag::new(Severity::Error, Code::NO_END, place, what).help(help));
        }
        false
    }
    fn found(&self, at: usize) -> &List<Facet> {
        &self.open_facets[at].facets
    }
    pub(crate) fn find_facets(&mut self, cx: GenericsId, ty: TermId, at: usize) -> Res<()> {
        if self.unsorted > 0 {
            self.partial_reads += 1;
        } else if self.is_being_filled(cx) {
            self.read_draft();
        }
        let form = self.form_of(cx, ty).unwrap_or(ty);
        // `IFace.Part` is no type of its own, because each type that conforms to the interface has another one.
        if let Some((sym, args)) = self.head(form)
            && self.kind(sym) != Kind::Assoc
        {
            self.add_type(cx, at, sym, args, form, 0)?;
        }
        // What the constraints around promise, and the interfaces of the types through which this one is named.
        if self.is_open(ty) {
            self.add_promised(cx, at, ty)?;
            if let Some((e, args)) = self.extension_around(cx, ty)? {
                self.add_extension(at, e, args, ty, 0, Part::Around)?;
            }
        }
        if let Term::Each { pack, .. } = self.terms.get(ty) {
            self.add_shared(cx, at, ty, pack)?;
        }
        self.add_general(cx, at, ty)?;
        self.keep_nearest(at);
        Ok(())
    }
    /// Adds the interfaces to which all elements of a pack conform, when it says which types they have.
    fn add_shared(&mut self, cx: GenericsId, at: usize, ty: TermId, pack: TermId) -> Res<()> {
        let first = match self.terms.get(pack) {
            Term::Pack(items) => self.terms.list(items).first().copied(),
            _ => None,
        };
        let Some(first) = first else {
            return Ok(());
        };
        for f in self.facets(cx, first)?.iter() {
            if f.proof.is_some()
                && f.up == 0
                && let Some(proof) = self.find_proof(cx, ty, f.term)?
            {
                let p = Promise {
                    scope: f.scope,
                    args: self.inside(f.term, ty, proof),
                    interface: f.term,
                    proof,
                };
                self.add_promise(at, p, 0);
            }
        }
        Ok(())
    }
    fn add_promised(&mut self, cx: GenericsId, at: usize, ty: TermId) -> Res<()> {
        let all = self.promised(cx, ty)?;
        for &p in &all {
            self.add_promise(at, p, 0);
        }
        let mut given = List::new();
        for (interface, proof) in self.constraints_on(cx, ty)? {
            given.extend(self.sides(interface, proof));
        }
        let mut lines = List::new();
        if given.len() < 2 {
            lines.push(all);
        } else {
            for (interface, proof) in given {
                let mut line = self.inherited(interface, ty, proof)?;
                // Two names of the same interface are one promise.
                line.retain(|p| all.iter().any(|q| q.interface == p.interface));
                lines.push(line);
            }
        }
        for line in lines {
            let line = self.line_of(Part::Claim, &line);
            self.open_facets[at].lines.push(line);
        }
        Ok(())
    }
    /// Adds the extensions of anything that fulfils a constraint. One may need what another one adds.
    ///
    /// As upstream has it, they come in the order in which the type has the interfaces that they ask for, and for each interface in the order of the modules.
    fn add_general(&mut self, cx: GenericsId, at: usize, ty: TermId) -> Res<()> {
        self.read_extensions(Sym::NONE);
        self.settle_extensions()?;
        self.settle_general()?;
        let some = match self.is_proven_elsewhere(ty) {
            true => &self.extensions,
            false => &self.general,
        };
        // What an extension lacks that did not fit can still be added.
        let mut left = List::from(some.get(&Sym::NONE).map_or(&[][..], |l| l));
        self.open_facets[at].lines.sort_by_key(|l| l.part);
        let mut looked_at = 0;
        loop {
            let new = self.look_at_lines(at, looked_at);
            looked_at = self.open_facets[at].lines.len();
            let mut order = List::new();
            for (i, interface) in new.iter().enumerate() {
                let asking = self.general.get(interface).into_iter().flatten();
                order.extend(asking.map(|&e| (i, self.turn_of(cx, e), e)));
            }
            order.extend(left.iter().map(|&e| (new.len(), self.turn_of(cx, e), e)));
            order.sort();
            left.clear();
            let (mut fitting, mut circular) = (List::new(), List::new());
            for (.., e) in order {
                match self.fit_extension(cx, at, e, ty)? {
                    Some(args) if self.uses_claims_elsewhere(at, e, args)? => {
                        circular.push((e, args));
                    }
                    Some(args) => fitting.push((e, args)),
                    None => left.push(e),
                }
            }
            if fitting.is_empty() {
                fitting = core::mem::take(&mut circular);
            }
            if fitting.is_empty() {
                return Ok(());
            }
            left.extend(circular.iter().map(|c| c.0));
            for (e, args) in fitting {
                self.add_extension(at, e, args, ty, 0, Part::Extension)?;
            }
        }
    }
    /// Whether a constraint of an extension about another type only holds because of what the type itself claims.
    ///
    /// Upstream does not know these claims yet while it asks about the other type.
    /// So such an extension must not come before one that upstream finds, or another method would run.
    fn uses_claims_elsewhere(&mut self, at: usize, e: Sym, args: ListId) -> Res<bool> {
        let ty = self.open_facets[at].key.1;
        let g = self.generics(e)?;
        let mut elsewhere = List::new();
        for (k, p) in self.generics_table[g].params.iter().enumerate() {
            if matches!(p.kind, ParamKind::Conforms { .. })
                && self.terms.subst(p.subject, args) != ty
            {
                elsewhere.extend(self.terms.list(args).get(k).copied());
            }
        }
        if elsewhere.is_empty() {
            return Ok(false);
        }
        let own: Set<TermId> = self.found(at).iter().filter_map(|f| f.proof).collect();
        let mut seen = Set::new();
        while let Some(t) = elsewhere.pop() {
            if own.contains(&t) {
                return Ok(true);
            }
            if seen.insert(t) {
                elsewhere.extend(self.terms.parts(self.terms.get(t)));
            }
        }
        Ok(false)
    }
    /// The interfaces that the lines behind the first `from` have and that no line has had before.
    ///
    /// Extensions see the first claim for each of them, whichever counts in the end.
    fn look_at_lines(&mut self, at: usize, from: usize) -> List<Sym> {
        let mut new = List::new();
        for l in from..self.open_facets[at].lines.len() {
            for i in 0..self.open_facets[at].lines[l].claims.len() {
                let open = &mut self.open_facets[at];
                let p = open.lines[l].claims[i].promise;
                match open.seen.insert(p.interface) {
                    true => {
                        new.push(p.scope);
                        self.set_claim(at, p);
                    }
                    false => open.is_twice = true,
                }
            }
        }
        new
    }
    /// Lets that one count of several claims for an interface that is the nearest.
    fn keep_nearest(&mut self, at: usize) {
        if self.open_facets[at].is_twice {
            let lines = core::mem::take(&mut self.open_facets[at].lines);
            for c in self.join_lines(&lines) {
                self.set_claim(at, c.promise);
            }
        }
    }
    fn set_claim(&mut self, at: usize, p: Promise) {
        let open = &mut self.open_facets[at];
        if let Some(&i) = open.claims.get(&p.interface) {
            let f = &mut open.facets[i];
            (f.args, f.proof) = (p.args, Some(p.proof));
        }
    }
    /// The extension in which we are when it extends exactly this parameter, with its own parameters as arguments.
    fn extension_around(&mut self, cx: GenericsId, ty: TermId) -> Res<Option<(Sym, ListId)>> {
        let Term::Param(i) = self.terms.get(ty) else {
            return Ok(None);
        };
        self.read_extensions(Sym::NONE);
        self.settle_extensions()?;
        self.settle_general()?;
        let param = self.generics_table[cx].params.get(i as usize);
        let around = param.and_then(|p| self.extending.get(&p.span).copied());
        let Some(e) = around else {
            return Ok(None);
        };
        let n = self.generics_len(e)?;
        Ok(Some((e, self.terms.identity(n))))
    }
    /// Whether a type can conform to an interface that is not among its facets, because [`World::find_proof`] asks another type.
    fn is_proven_elsewhere(&self, ty: TermId) -> bool {
        let by_kind = match self.terms.get(ty) {
            Term::Pack(_)
            | Term::Expand { .. }
            | Term::Trim { .. }
            | Term::Norm { .. }
            | Term::Dyn(_) => true,
            Term::Each { pack, .. } => self.terms.is_pack_type(pack),
            _ => false,
        };
        by_kind || self.terms.has_error(ty)
    }
    /// Sorts new extensions of anything that fulfils a constraint by the interfaces that they ask for.
    ///
    /// Trying each of them with each type would take a time that grows with the product of both.
    fn settle_general(&mut self) -> Res<()> {
        for e in self.new_general.clone() {
            let target = self.type_of(e)?;
            let g = self.generics(e)?;
            // Reading the constraints can lead here again, and then this one may be sorted already.
            let Some(i) = self.new_general.iter().position(|&n| n == e) else {
                continue;
            };
            if self.is_being_filled(g) {
                self.partial_reads += 1;
                continue;
            }
            self.new_general.remove(i);
            if let Term::Param(i) = self.terms.get(target)
                && let Some(p) = self.generics_table[g].params.get(i as usize)
                && p.span != Span::NONE
            {
                self.extending.insert(p.span, e);
            }
            let params = self.generics_table[g].params.iter();
            let asked = params.filter(|p| {
                p.kind == ParamKind::Conforms { optional: false } && p.subject == target
            });
            let mut todo: List<TermId> = asked.map(|p| p.ty).collect();
            let mut heads: List<Sym> = List::new();
            while let Some(t) = todo.pop() {
                match (self.both_parts(t), self.interface_of(t)) {
                    (Some((a, b)), _) => todo.extend([a, b]),
                    (_, Some(i)) if !heads.contains(&i) => heads.push(i),
                    _ => {}
                }
            }
            if heads.is_empty() {
                heads.push(Sym::NONE);
            }
            for head in heads {
                self.general.get_or_insert_with(head, List::new).push(e);
            }
        }
        Ok(())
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
        for e in self.extensions_of(cx, sym)? {
            if let Some(args) = self.fit_extension(cx, at, e, ty)? {
                self.add_extension(at, e, args, ty, up, Part::Extension)?;
            }
        }
        let mut pairs = Pairs::default();
        for b in List::from(self.children_of(sym)) {
            if self.kind(b) != Kind::Base {
                continue;
            }
            let base = self.type_of(b)?;
            let base = self.fill(base, args)?;
            match self.terms.get(base) {
                Term::Ref { sym: s, args: a } if self.kind(s) != Kind::Interface => {
                    // Every struct on the way here inherits from the one after it.
                    let way = self.found(at).iter().filter(|f| f.proof.is_none());
                    let way: List<Sym> = way.map(|f| f.scope).collect();
                    if let Some(start) = way.iter().position(|&p| p == s) {
                        self.cycle_in_bases(&way[start..]);
                        continue;
                    }
                    if up + 1 == MAX_BASES {
                        self.has_too_many_bases = true;
                        continue;
                    }
                    self.add_type(cx, at, s, a, base, up + 1)?;
                }
                Term::Ref { .. } => {
                    let proof = self.terms.add(Term::Ref { sym: b, args });
                    let (side, proof) = self.first_side(base, proof, &mut pairs);
                    self.add_interface(at, side, ty, proof, up)?;
                }
                _ => {}
            }
        }
        for (side, proof) in pairs.further {
            self.add_interface(at, side, ty, proof, up)?;
        }
        self.add_pairs(at, &pairs.whole, ty, up)
    }
    fn add_interface(
        &mut self,
        at: usize,
        interface: TermId,
        ty: TermId,
        proof: TermId,
        up: u32,
    ) -> Res<()> {
        let claims = self.inherited(interface, ty, proof)?;
        for &p in &claims {
            self.add_promise(at, p, up);
        }
        if up == 0 {
            let line = self.line_of(Part::Claim, &claims);
            self.open_facets[at].lines.push(line);
        }
        Ok(())
    }
    /// Adds each `A & B` itself after its sides, for whoever asks for both at once.
    fn add_pairs(&mut self, at: usize, pairs: &[(TermId, TermId)], ty: TermId, up: u32) -> Res<()> {
        for &(interface, proof) in pairs {
            for &p in &self.inherited(interface, ty, proof)? {
                self.add_promise(at, p, up);
            }
        }
        Ok(())
    }
    /// Adds one interface. The first claim stays until all are known, but what a type claims itself hides what its base claims.
    fn add_promise(&mut self, at: usize, p: Promise, up: u32) {
        let new = Facet {
            scope: p.scope,
            args: p.args,
            term: p.interface,
            proof: Some(p.proof),
            up,
        };
        let open = &mut self.open_facets[at];
        match open.claims.get(&p.interface) {
            Some(&i) if open.facets[i].up > up => open.facets[i] = new,
            Some(_) => {}
            None => {
                open.claims.insert(p.interface, open.facets.len());
                open.facets.push(new);
            }
        }
    }
    /// The arguments for an extension if it applies to the type and is not there yet.
    fn fit_extension(
        &mut self,
        cx: GenericsId,
        at: usize,
        e: Sym,
        ty: TermId,
    ) -> Res<Option<ListId>> {
        if self.open_facets[at].extensions.contains(&e) {
            return Ok(None);
        }
        if !self.open_facets[at].sees_all && !self.sees_extension(cx, e) {
            let mut members = self.children_of(e).iter();
            self.open_facets[at].lacks_claims |= members.any(|&m| self.kind(m) == Kind::Base);
            return Ok(None);
        }
        let outer = core::mem::replace(&mut self.trying, e);
        let r = self.match_extension(cx, e, ty);
        self.trying = outer;
        r
    }
    fn add_extension(
        &mut self,
        at: usize,
        e: Sym,
        args: ListId,
        ty: TermId,
        up: u32,
        part: Part,
    ) -> Res<()> {
        // An extension that asks for two interfaces can fit twice.
        if !self.open_facets[at].extensions.insert(e) {
            return Ok(());
        }
        self.open_facets[at].facets.push(Facet {
            scope: e,
            args,
            term: ty,
            proof: None,
            up,
        });
        let mut pairs = Pairs::default();
        let mut claimed = List::new();
        for b in List::from(self.children_of(e)) {
            if self.kind(b) != Kind::Base {
                continue;
            }
            let base = self.type_of(b)?;
            let base = self.fill(base, args)?;
            let proof = self.terms.add(Term::Ref { sym: b, args });
            claimed.push(self.first_side(base, proof, &mut pairs));
        }
        claimed.extend(pairs.further);
        let mut lines = List::new();
        for (side, proof) in claimed {
            let claims = self.inherited(side, ty, proof)?;
            let mut line = self.line_of(part, &claims);
            if part == Part::Extension {
                self.follow_constraints(e, args, ty, &mut line)?;
            }
            for c in &line.claims {
                self.add_promise(at, c.promise, up);
            }
            lines.push(line);
        }
        self.add_pairs(at, &pairs.whole, ty, up)?;
        if up == 0 {
            let claims = self.join_lines(&lines);
            self.open_facets[at].lines.push(Line { part, claims });
        }
        Ok(())
    }
    /// Whether an extension is one for all types that fulfil its constraints.
    pub fn is_general(&self, e: Sym) -> bool {
        let general = self.extensions.get(&Sym::NONE);
        general.is_some_and(|l| {
            l.binary_search_by_key(&self.age(e), |&o| self.age(o))
                .is_ok()
        })
    }
    /// The arguments with which an extension extends exactly this type.
    fn match_extension(&mut self, cx: GenericsId, e: Sym, ty: TermId) -> Res<Option<ListId>> {
        let known = self.types.get(&e).copied();
        match known {
            Some(Fact::Done(_)) => {}
            _ if !self.may_extend(e, ty)? => return Ok(None),
            // Something in what it extends leads to this type.
            Some(Fact::Busy) => {
                self.partial_reads += 1;
                return Ok(None);
            }
            _ => {}
        }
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
        let Ok(solved) = infer.solve(self, cx)? else {
            return Ok(None);
        };
        Ok(self
            .keeps_values(cx, g, &[(target, ty)], solved.args)?
            .then_some(solved.args))
    }
    /// Whether these terms with parameters mean what they were compared with, now that the parameters are known.
    ///
    /// A value can change when it becomes one of its parameter: as a `bool`, 2 is the same as 1.
    /// What was found belongs to another type then.
    pub(crate) fn keeps_values(
        &mut self,
        cx: GenericsId,
        g: GenericsId,
        pairs: &[(TermId, TermId)],
        args: ListId,
    ) -> Res<bool> {
        let mut params = self.generics_table[g].params.iter();
        if !params.any(|p| matches!(p.kind, ParamKind::Value | ParamKind::ValuePack)) {
            return Ok(true);
        }
        for &(known, wanted) in pairs {
            let known = self.fill(known, args)?;
            if !self.equal(cx, known, wanted)? {
                return Ok(false);
            }
        }
        Ok(true)
    }
    /// The extensions of a type, in the order in which the module that asks looks at them.
    fn extensions_of(&mut self, cx: GenericsId, sym: Sym) -> Res<List<Sym>> {
        self.read_extensions(sym);
        self.settle_extensions()?;
        let mut all = List::from(self.extensions.get(&sym).map_or(&[][..], |l| l));
        // Those of the library stand first and have their order.
        if all.last().is_some_and(|&e| !self.has(e, flag::LIBRARY)) {
            all.sort_by_key(|&e| self.turn_of(cx, e));
        }
        Ok(all)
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
            let old = self.extensions.get(&head).map_or(&[][..], |l| l);
            let at = old.partition_point(|&o| self.age(o) < self.age(e));
            let l = self.extensions.get_or_insert_with(head, List::new);
            l.insert(at, e);
            if head.is_none() {
                let at = self
                    .new_general
                    .partition_point(|&o| self.age(o) < self.age(e));
                self.new_general.insert(at, e);
            }
        }
        Ok(())
    }
    /// The order of declaration decides between extensions, not the order in which they were read or sorted.
    /// Those of the library come first, although they may be read later.
    fn age(&self, e: Sym) -> (bool, Sym) {
        (!self.has(e, flag::LIBRARY), e)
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
            // Who claims `A & B` makes two claims, and for each of them another one can count.
            let is_claim = matches!(self.terms.get(p), Term::Ref { .. });
            let pair = match is_claim && self.both_parts(interface).is_some() {
                true => self.prove_both(cx, ty, interface)?,
                false => None,
            };
            return Ok(Some(pair.unwrap_or(p)));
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
