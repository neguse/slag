//! What interfaces promise about their associated types, and types that are equal because something says so.
//!
//! `where T == U`, and `__constraint A == B` in an interface, make different terms mean one type.
//! [`World::canon`] gives the term that stands for all of them. It depends on the declaration around, because the same parameter means something else elsewhere.

use crate::world::*;
use slag_base::{List, Set};
use slag_ir::{ListId, Sym, Term, TermId};

/// How many terms may be equal before the search for more ends.
const MAX_CLASS: usize = 64;

/// What a [`Kind::Base`] or a [`Kind::Constraint`] of an interface says, with the parameters that the members of the interface see.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Claim {
    pub subject: TermId,
    /// The interface, or the equal type.
    pub bound: TermId,
    pub equal: bool,
}

impl World {
    /// Reads a constraint. `None` while it is being read, so that a constraint can only build on those before it.
    pub(crate) fn claim(&mut self, c: Sym) -> Res<Option<Claim>> {
        match self.claims.get(&c) {
            Some(&Fact::Done(k)) => return Ok(Some(k)),
            _ if matches!(self.claims.get(&c), Some(Fact::Busy))
                || matches!(self.types.get(&c), Some(Fact::Busy)) =>
            {
                self.partial_reads += 1;
                return Ok(None);
            }
            _ => {}
        }
        let is_inner = !self.is_at_rest();
        let reads = self.partial_reads;
        self.claims.insert(c, Fact::Busy);
        self.open_claims += 1;
        let outer = core::mem::take(&mut self.diags);
        let r = self.seen_as(false, |w| w.read_claim(c));
        let mut found = core::mem::replace(&mut self.diags, outer);
        self.open_claims -= 1;
        if is_inner && r.is_ok() && found.has_errors() && self.partial_reads != reads {
            // What it could not find may be promised by something that is being read. It is asked again when nothing is.
            self.claims.insert(c, Fact::Open);
            self.unread_claims.push(c);
            self.partial_reads += 1;
            return Ok(None);
        }
        if r.is_ok() {
            self.settled.append(&mut found);
        }
        self.claims.insert(c, r.map_or(Fact::Open, Fact::Done));
        r.map(Some)
    }
    fn read_claim(&mut self, c: Sym) -> Res<Claim> {
        let parent = self.syms[c].parent;
        if self.kind(c) != Kind::Constraint {
            let bound = self.type_of(c)?;
            let (interface, assoc) = match self.kind(parent) {
                Kind::Assoc => (self.syms[parent].parent, Some(parent)),
                _ => (parent, None),
            };
            let n = self.generics_len(interface)?;
            let subject = match assoc {
                Some(req) => {
                    let witness = self.terms.param(n + 1);
                    let args = ListId::EMPTY;
                    self.terms.add(Term::Proj { witness, req, args })
                }
                None => self.terms.param(n),
            };
            return Ok(Claim {
                subject,
                bound,
                equal: false,
            });
        }
        let ast = self.ast_of(c);
        let data = self.syms[c];
        let Some((w, right)) = constraint_at(&ast, data.decl, data.index) else {
            return Ok(Claim {
                subject: TermId::ERROR,
                bound: TermId::ERROR,
                equal: false,
            });
        };
        let equal = w.kind == slag_syntax::WhereKind::Equal;
        let subject = crate::check::Fx::for_decl(self, c)?.value_type(w.left)?;
        let mut fx = crate::check::Fx::for_decl(self, c)?;
        let bound = match equal {
            true => fx.value_type(right)?,
            false => fx.type_expr(right)?,
        };
        Ok(Claim {
            subject,
            bound,
            equal,
        })
    }
    /// The constraints that an interface has itself, on its associated types and in general.
    pub(crate) fn constraints_of(&self, interface: Sym) -> List<Sym> {
        let mut out = List::new();
        for &c in self.children_of(interface) {
            match self.kind(c) {
                Kind::Constraint => out.push(c),
                Kind::Assoc => {
                    let inner = self.children_of(c).iter().copied();
                    out.extend(inner.filter(|&b| self.kind(b) == Kind::Base));
                }
                _ => {}
            }
        }
        out
    }

    /// Whether a constraint says that two types are equal.
    fn is_equation(&self, c: Sym) -> bool {
        let d = &self.syms[c];
        d.kind == Kind::Constraint
            && constraint_at(&self.units[d.unit].ast, d.decl, d.index)
                .is_some_and(|(w, _)| w.kind == slag_syntax::WhereKind::Equal)
    }
    /// The types from which an associated type is reached, the nearest first: `T.A` and `T` for `T.A.B`.
    fn owners(&mut self, cx: GenericsId, mut t: TermId) -> Res<List<TermId>> {
        let mut out = List::new();
        while let Term::Proj { witness, req, .. } = self.terms.get(t)
            && self.kind(req) == Kind::Assoc
            && let Some((owner, _)) = self.proven(cx, witness)?
        {
            out.push(owner);
            t = owner;
        }
        Ok(out)
    }
    /// Gives the constraints that hold for the types around `t`, with their arguments filled in, and the proof of each.
    ///
    /// `take` gets each one before the next is read, because the next may build on it.
    pub(crate) fn claims_about(
        &mut self,
        cx: GenericsId,
        t: TermId,
        equal: bool,
        take: &mut dyn FnMut(&mut World, Claim, TermId) -> Res<()>,
    ) -> Res<()> {
        for owner in self.owners(cx, t)? {
            // An interface can build on what the ones that it inherits from promise.
            for f in self.facets(cx, owner)?.iter().rev() {
                let Some(witness) = f.proof else { continue };
                for req in self.constraints_of(f.scope) {
                    if self.is_equation(req) != equal {
                        continue;
                    }
                    let Some(c) = self.claim(req)? else {
                        continue;
                    };
                    let c = Claim {
                        subject: self.fill(c.subject, f.args)?,
                        bound: self.fill(c.bound, f.args)?,
                        equal,
                    };
                    let args = ListId::EMPTY;
                    let proof = self.terms.add(Term::Proj { witness, req, args });
                    take(self, c, proof)?;
                }
            }
        }
        Ok(())
    }

    /// The term that stands for all terms which mean the same type here.
    pub fn canon(&mut self, cx: GenericsId, t: TermId) -> Res<TermId> {
        if !self.may_be_equal(cx, t) {
            return Ok(t);
        }
        if let Some(&r) = self.drafts.canons.get(&(cx, t)) {
            self.read_draft();
            return Ok(r);
        }
        match self.canons.get(&(cx, t)) {
            Some(&Fact::Done(r)) => return Ok(r),
            Some(Fact::Busy) => {
                self.partial_reads += 1;
                return Ok(t);
            }
            _ => {}
        }
        let (reads, before) = (self.partial_reads, self.drafts.reads);
        self.canons.insert((cx, t), Fact::Busy);
        let r = self.find_canon(cx, t);
        if let Ok(r) = r
            && self.is_draft(reads, before)
        {
            self.drafts.canons.insert((cx, t), r);
        }
        let fact = match r {
            Ok(r) if self.partial_reads == reads => Fact::Done(r),
            _ => Fact::Open,
        };
        self.canons.insert((cx, t), fact);
        r
    }
    /// Most programs have no such constraints, and then nothing has to be compared.
    fn may_be_equal(&self, cx: GenericsId, t: TermId) -> bool {
        // Constraints compare the elements of a pack, and never the pack.
        if let Term::Param(i) = self.terms.get(t)
            && let Some(p) = self.generics_table[cx].params.get(i as usize)
            && p.kind.is_pack()
        {
            return false;
        }
        self.is_open(t)
            && (self.asks_for_equal(cx)
                || self.terms.has_proj(t)
                    && (self.equal_constraints > 0 || self.promises_twice(cx)))
    }
    fn asks_for_equal(&self, cx: GenericsId) -> bool {
        let mut params = self.generics_table[cx].params.iter();
        params.any(|p| matches!(p.kind, ParamKind::Equal { .. }))
    }
    /// Whether something can say here that two types are equal.
    fn has_equations(&self, cx: GenericsId) -> bool {
        self.equal_constraints > 0 || self.asks_for_equal(cx)
    }
    /// Whether two promises may be about the same type, as in `T : IA & IB`, or in `T.A : IA` when the interface of `T` says something about `A` too.
    ///
    /// Both can lead to the same interface, and then an associated type has two terms.
    fn promises_twice(&self, cx: GenericsId) -> bool {
        let params = &self.generics_table[cx].params;
        let mut subjects = params.iter().enumerate().filter(|(_, p)| is_promise(p));
        subjects.any(|(i, p)| {
            matches!(self.terms.get(p.subject), Term::Proj { .. })
                || params[..i]
                    .iter()
                    .any(|q| is_promise(q) && q.subject == p.subject)
        })
    }
    /// The same for one type. It can say yes for a type that only looks similar.
    fn is_promised_twice(&self, cx: GenericsId, t: TermId) -> bool {
        let member = |t: TermId| match self.terms.get(t) {
            Term::Proj { req, args, .. } => Some((req, args)),
            _ => None,
        };
        let promises = self.generics_table[cx]
            .params
            .iter()
            .filter(|p| is_promise(p));
        match member(t) {
            Some(m) => promises.clone().any(|p| member(p.subject) == Some(m)),
            None => promises.filter(|p| p.subject == t).count() > 1,
        }
    }
    fn find_canon(&mut self, cx: GenericsId, t: TermId) -> Res<TermId> {
        if let Some(known) = self.canon_of_end(cx, t)? {
            return Ok(known);
        }
        let class = self.class_of(cx, t)?;
        let mut best = class[0];
        for &m in &class[1..] {
            if self.weight(m) < self.weight(best) {
                best = m;
            }
        }
        if best == class[0] {
            return Ok(best);
        }
        // The better term may have parts for which there is something better still.
        self.canon_parts(cx, best)
    }
    /// All terms that are known to mean the same as this one, starting with itself in its best form.
    pub(crate) fn class_of(&mut self, cx: GenericsId, t: TermId) -> Res<List<TermId>> {
        let mut class = List::from([self.canon_parts(cx, t)?]);
        if !self.has_equations(cx) || !self.may_be_equal(cx, t) {
            return Ok(class);
        }
        let mut given = List::new();
        for i in 0..self.generics_table[cx].params.len() {
            let p = self.generics_table[cx].params[i];
            // The right side of the constraint that is being read is not known yet, and an error in its place would be equal to everything.
            let is_read = !p.ty.is_error();
            if is_read && matches!(p.kind, ParamKind::Equal { optional: false }) {
                let a = self.canon_parts(cx, p.subject)?;
                let b = self.canon_parts(cx, p.ty)?;
                if !self.is_never_equal(a, b) {
                    given.push((a, b));
                }
            }
        }
        let mut at = 0;
        while at < class.len() && class.len() < MAX_CLASS {
            let m = class[at];
            at += 1;
            let mut pairs = given.clone();
            self.claims_about(cx, m, true, &mut |w, c, _| {
                let a = w.canon_parts(cx, c.subject)?;
                let b = w.canon_parts(cx, c.bound)?;
                if !w.is_never_equal(a, b) {
                    pairs.push((a, b));
                }
                Ok(())
            })?;
            for (a, b) in pairs {
                for (from, to) in [(a, b), (b, a)] {
                    if from == m && !class.contains(&to) {
                        class.push(to);
                    }
                }
            }
        }
        Ok(class)
    }
    /// Whether no arguments can make two terms mean one type: `Box` and a type inside of it, or `T` and `Box<T>`.
    ///
    /// Nobody can use a declaration that asks for this, and each use is reported.
    /// Inside of the declaration nothing follows from it, because a type that contains itself would have no end.
    fn is_never_equal(&self, a: TermId, b: TermId) -> bool {
        let declared = |t| match self.terms.get(t) {
            Term::Ref { sym, .. } => {
                (self.kind(sym) == Kind::Struct && !self.has(sym, flag::EXTERN)).then_some(sym)
            }
            _ => None,
        };
        match (declared(a), declared(b)) {
            (Some(x), Some(y)) if x != y => true,
            _ => a != b && (self.is_part(a, b) || self.is_part(b, a)),
        }
    }
    /// Whether a type is somewhere in the arguments of another one.
    fn is_part(&self, part: TermId, whole: TermId) -> bool {
        // Arguments can share the same types on every level, so each one is looked at once.
        let (mut open, mut seen) = (List::from([whole]), Set::default());
        while let Some(t) = open.pop() {
            let (Term::Ref { args: inside, .. } | Term::Pack(inside)) = self.terms.get(t) else {
                continue;
            };
            for &t in self.terms.list(inside) {
                if t == part {
                    return true;
                }
                if seen.insert(t) {
                    open.push(t);
                }
            }
        }
        false
    }
    /// The term with the best form of each part, but not of itself.
    fn canon_parts(&mut self, cx: GenericsId, t: TermId) -> Res<TermId> {
        if !self.is_open(t) {
            return Ok(t);
        }
        let Term::Proj { witness, req, args } = self.terms.get(t) else {
            return self.with_parts(t, |w, x| match w.is_proof(x) {
                true => Ok(x),
                false => w.canon(cx, x),
            });
        };
        let Some((owner, interface)) = self.proven(cx, witness)? else {
            return Ok(t);
        };
        let better = self.canon(cx, owner)?;
        if better == owner && !self.is_promised_twice(cx, owner) {
            return Ok(t);
        }
        let interface = self.canon(cx, interface)?;
        // Of several proofs the first one stands for all.
        let Some(witness) = self.find_proof(cx, better, interface)? else {
            return Ok(t);
        };
        let t = self.terms.add(Term::Proj { witness, req, args });
        self.norm(t)
    }
    /// Orders equal terms: what is known best comes first.
    fn weight(&self, t: TermId) -> (u32, u32, TermId) {
        if !self.is_open(t) {
            return (0, 0, t);
        }
        match self.terms.get(t) {
            Term::Param(i) => (2, i, t),
            Term::Proj { .. } => {
                let (mut depth, mut p) = (0, t);
                while let Term::Proj { witness, .. } = self.terms.get(p) {
                    depth += 1;
                    p = witness;
                }
                (3, depth, t)
            }
            _ => (1, 0, t),
        }
    }
    /// Whether two terms mean the same type in the declaration that has these parameters.
    pub fn equal(&mut self, cx: GenericsId, a: TermId, b: TermId) -> Res<bool> {
        if self.same_type(a, b) {
            return Ok(true);
        }
        if !self.may_be_equal(cx, a) && !self.may_be_equal(cx, b) {
            return Ok(false);
        }
        if !self.has_equations(cx)
            && let (Term::Proj { .. }, _) | (_, Term::Proj { .. }) =
                (self.terms.get(a), self.terms.get(b))
        {
            return self.equal_members(cx, a, b);
        }
        let (a, b) = (self.canon(cx, a)?, self.canon(cx, b)?);
        Ok(self.same_type(a, b))
    }
    /// The same for associated types where nothing says that types are equal.
    ///
    /// They are equal when they are the same member of the same type. The best form of a term asks for all promises about its parts, and those would be compared here again.
    fn equal_members(&mut self, cx: GenericsId, a: TermId, b: TermId) -> Res<bool> {
        let (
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
        ) = (self.terms.get(a), self.terms.get(b))
        else {
            return Ok(false);
        };
        if s != t || x != y || !self.is_proof(v) || !self.is_proof(w) {
            return Ok(false);
        }
        let (Some((of_a, in_a)), Some((of_b, in_b))) = (self.proven(cx, v)?, self.proven(cx, w)?)
        else {
            return Ok(false);
        };
        Ok(self.equal(cx, of_a, of_b)? && self.equal(cx, in_a, in_b)?)
    }
}

/// Whether a parameter promises something. One that has not been read yet does not, and all of those would look as if they were about one type.
fn is_promise(p: &GenericParam) -> bool {
    matches!(p.kind, ParamKind::Conforms { .. }) && !p.ty.is_error()
}

/// One step from a type to one that is named through it.
#[derive(PartialEq)]
enum Step {
    /// An associated type with its arguments.
    Member(Sym, ListId),
    Type(TermId),
    /// A constraint that nobody has read yet, about some type.
    Claim(Sym),
}

/// How many constraints may build on each other before their types count as different.
const MAX_STEPS: usize = 64;

impl World {
    /// Whether two derived proofs start from the same promise and are about the same type.
    ///
    /// `T.A` and `T.B.A` have the same member and the same promise about `T`, and only the way between them tells them apart.
    pub(crate) fn same_owner(&self, a: TermId, b: TermId) -> bool {
        let (mut x, mut y) = (List::new(), List::new());
        self.owner_of(a, 0, &mut x) == self.owner_of(b, 0, &mut y) && x == y
    }
    /// Collects the way to the type that a proof is about, and gives the promise from which it starts.
    fn owner_of(&self, mut proof: TermId, depth: usize, way: &mut List<Step>) -> TermId {
        let mut claims = List::new();
        while let Term::Proj { witness, req, .. } = self.terms.get(proof) {
            claims.push(req);
            proof = witness;
        }
        for &c in claims.iter().rev() {
            let parent = self.syms[c].parent;
            if self.kind(c) == Kind::Base {
                // Where it stands says what it is about, so it need not have been read.
                if self.kind(parent) == Kind::Assoc {
                    way.push(Step::Member(parent, ListId::EMPTY));
                }
                continue;
            }
            match self.claims.get(&c) {
                Some(Fact::Done(claim)) => match self.terms.get(claim.subject) {
                    // What an interface says about all types that conform to it.
                    Term::Param(_) => {}
                    Term::Proj { witness, req, args } if depth < MAX_STEPS => {
                        self.owner_of(witness, depth + 1, way);
                        way.push(Step::Member(req, args));
                    }
                    _ => way.push(Step::Type(claim.subject)),
                },
                _ => way.push(Step::Claim(c)),
            }
        }
        proof
    }
}

/// The constraint with this number among those that a declaration of an interface makes, and what is on its right side.
pub(crate) fn constraint_at(
    ast: &slag_syntax::Ast,
    d: slag_syntax::DeclId,
    index: u32,
) -> Option<(slag_syntax::Where, slag_syntax::ExprId)> {
    constraints_in(ast, d).get(index as usize).copied()
}
/// All of them. The order gives them their numbers.
pub(crate) fn constraints_in(
    ast: &slag_syntax::Ast,
    d: slag_syntax::DeclId,
) -> List<(slag_syntax::Where, slag_syntax::ExprId)> {
    let mut out = List::new();
    for w in ast.wheres.slice(ast.decls[d].wheres) {
        for &r in ast.args(w.right) {
            for r in crate::query::conjuncts(ast, r) {
                out.push((*w, r));
            }
        }
    }
    out
}
