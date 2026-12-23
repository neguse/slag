//! Constraints that need not hold: `where optional T : IFoo`.
//!
//! A body can only use such a constraint where a test has shown that it holds.
//! There the checker works with a copy of the parameters in which the constraint is an ordinary one.

use crate::check::Fx;
use crate::tree::{NodeId, NodeKind};
use crate::world::{GenericsId, ParamKind, Res, World};
use slag_base::{List, Map, Name};
use slag_ir::{Calc, Term, TermId};

/// The copies of parameter lists in which one constraint is known to hold.
pub(crate) type Kept = Map<(GenericsId, u32), GenericsId>;

impl World {
    /// The optional constraint that says this about a type.
    pub(crate) fn optional_promise(
        &mut self,
        cx: GenericsId,
        subject: TermId,
        bound: TermId,
    ) -> Res<Option<u32>> {
        for j in 0..self.generics_table[cx].params.len() {
            let p = self.generics_table[cx].params[j];
            let is_optional = matches!(
                p.kind,
                ParamKind::Conforms { optional: true } | ParamKind::Equal { optional: true }
            );
            if is_optional && self.equal(cx, p.ty, bound)? && self.equal(cx, p.subject, subject)? {
                return Ok(Some(j as u32));
            }
        }
        Ok(None)
    }
    /// The same parameters, for code that only runs when an optional constraint holds.
    pub(crate) fn when_kept(&mut self, cx: GenericsId, promise: u32) -> GenericsId {
        if let Some(&known) = self.kept.get(&(cx, promise)) {
            return known;
        }
        let mut g = self.generics_table[cx].clone();
        let kind = &mut g.params[promise as usize].kind;
        *kind = match *kind {
            ParamKind::Equal { .. } => ParamKind::Equal { optional: false },
            _ => ParamKind::Conforms { optional: false },
        };
        let new = self.generics_table.push(g);
        self.kept.insert((cx, promise), new);
        new
    }
    /// Looks again for what an optional constraint asks for.
    ///
    /// The type behind an alias was checked without knowing the arguments of the alias, which can fulfil more.
    pub(crate) fn keep_promises(&mut self, cx: GenericsId, t: TermId) -> Res<TermId> {
        self.keep_seen(cx, t, &mut Map::new())
    }
    /// The same type can be in another one on 2^n ways, so each is looked at once.
    fn keep_seen(
        &mut self,
        cx: GenericsId,
        t: TermId,
        seen: &mut Map<TermId, TermId>,
    ) -> Res<TermId> {
        if let Some(&known) = seen.get(&t) {
            return Ok(known);
        }
        let new = self.with_parts(t, |w, part| w.keep_seen(cx, part, seen))?;
        let new = self.keep_own(cx, new)?;
        seen.insert(t, new);
        Ok(new)
    }
    fn keep_own(&mut self, cx: GenericsId, t: TermId) -> Res<TermId> {
        let Term::Ref { sym, args } = self.terms.get(t) else {
            return Ok(t);
        };
        if !self.terms.list(args).contains(&TermId::NONE) {
            return Ok(t);
        }
        let g = self.generics(sym)?;
        let mut all = List::from(self.terms.list(args));
        for (j, p) in self.generics_table[g].params.clone().iter().enumerate() {
            if all[j] != TermId::NONE {
                continue;
            }
            let (subject, bound) = (self.fill(p.subject, args)?, self.fill(p.ty, args)?);
            let proof = match p.kind {
                ParamKind::Conforms { .. } => self.find_proof(cx, subject, bound)?,
                ParamKind::Equal { .. } if self.equal(cx, subject, bound)? => Some(TermId::REFL),
                _ => None,
            };
            let proof = match proof {
                None => self
                    .optional_promise(cx, subject, bound)?
                    .map(|j| self.terms.param(j)),
                p => p,
            };
            all[j] = proof.unwrap_or(TermId::NONE);
        }
        let args = self.terms.add_list(&all);
        Ok(self.terms.add(Term::Ref { sym, args }))
    }
}

impl Fx<'_> {
    /// The optional constraint that is known to hold when this condition is true.
    pub(crate) fn shown_by(&mut self, cond: NodeId) -> Res<Option<u32>> {
        let NodeKind::Const(t) = self.t.nodes[cond].kind else {
            return Ok(None);
        };
        let Term::Calc { op, args, .. } = self.w.terms.get(t) else {
            return Ok(None);
        };
        match (op, self.w.terms.list(args)) {
            (Calc::Holds, &[proof]) => Ok(match self.w.terms.get(proof) {
                Term::Param(j) => Some(j),
                _ => None,
            }),
            (Calc::Same, &[a, b]) => self.w.optional_promise(self.cx, a, b),
            _ => Ok(None),
        }
    }
    /// The interface with which a type would have a member with this name, if an optional constraint held.
    pub(crate) fn untested(&mut self, ty: TermId, name: Name) -> Res<Option<TermId>> {
        for j in 0..self.w.generics_table[self.cx].params.len() as u32 {
            let p = self.w.generics_table[self.cx].params[j as usize];
            if p.kind != (ParamKind::Conforms { optional: true })
                || !self.w.equal(self.cx, p.subject, ty)?
            {
                continue;
            }
            let kept = self.w.when_kept(self.cx, j);
            let facets = self.w.facets(kept, ty)?;
            if facets
                .iter()
                .any(|f| !self.w.named_in(f.scope, name).is_empty())
            {
                return Ok(Some(p.ty));
            }
        }
        Ok(None)
    }
}
