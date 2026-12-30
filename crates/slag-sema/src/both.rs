//! `A & B`, the interface that is fulfilled by whatever fulfils both.
//!
//! It is an interface of the library that inherits from both sides, so everything that holds for interfaces with bases holds for it.
//! Only its proof is special: nobody declares it, it is made of the proofs for the sides.

use crate::world::*;
use slag_base::{Diag, List, Name, Span, text};
use slag_ir::{Sym, Term, TermId};

impl World {
    pub(crate) fn both(&mut self, sides: [(TermId, Span); 2]) -> TermId {
        let [a, b] = sides.map(|(t, span)| self.as_constraint(Sym::NONE, t, span, None));
        if a.is_error() || b.is_error() {
            return TermId::ERROR;
        }
        let args = self.terms.add_list(&[a, b]);
        let sym = self.library_type("both", |k| k.both);
        self.terms.add(Term::Ref { sym, args })
    }
    /// The two sides of `A & B`.
    pub(crate) fn both_parts(&self, t: TermId) -> Option<(TermId, TermId)> {
        match self.terms.get(t) {
            Term::Ref { sym, args } if sym == self.known.both => {
                let args = self.terms.list(args);
                Some((*args.first()?, *args.get(1)?))
            }
            _ => None,
        }
    }
    /// What a type has to fulfil, if it is something that a type can fulfil. The library also asks for what its parameters stand for.
    ///
    /// `about` is the generic parameter in front of the colon, and whether it is a pack.
    pub(crate) fn as_constraint(
        &mut self,
        user: Sym,
        bound: TermId,
        at: Span,
        about: Option<(Name, bool)>,
    ) -> TermId {
        let is_library = !user.is_none() && self.has(user, flag::LIBRARY);
        if bound.is_error() || is_library || self.interface_of(bound).is_some() {
            return bound;
        }
        // The parameters that it uses have no names yet, so it is shown as the source has it.
        let t = match self.sources.text(at) {
            "" => self.show(bound),
            written => written.into(),
        };
        let what = text!("the type '{t}' cannot be used as a constraint");
        let token = self.sources.first_word(at);
        let mut d = Diag::error(30401, at, what).token(token);
        // Somebody who writes a number there most likely wants to give the parameter a number.
        if let Some((name, is_pack)) = about.filter(|_| self.is_countable(bound)) {
            let name = self.name(name);
            let what = "write 'let' in front of the name for a parameter that is a value";
            d = match is_pack {
                true => d.note_code(30509, token, text!("{what}: 'let each {name} : {t}'")),
                false => d.note_code(30499, token, text!("{what}: 'let {name} : {t}'")),
            };
        }
        self.diags
            .push(d.help("name an interface that the type has to conform to"));
        TermId::ERROR
    }
    /// The proof that a type fulfils `A & B`, from the proofs for `A` and `B`.
    pub(crate) fn prove_both(
        &mut self,
        cx: GenericsId,
        ty: TermId,
        interface: TermId,
    ) -> Res<Option<TermId>> {
        let Some((a, b)) = self.both_parts(interface) else {
            return Ok(None);
        };
        let (Some(first), Some(second)) =
            (self.find_proof(cx, ty, a)?, self.find_proof(cx, ty, b)?)
        else {
            return Ok(None);
        };
        let extension = self.library_type("both_proof", |k| k.both_proof);
        let bases = self.children_of(extension);
        let Some(sym) = bases.iter().copied().find(|&s| self.kind(s) == Kind::Base) else {
            return Ok(None);
        };
        let args = self.terms.add_list(&[ty, a, b, first, second]);
        Ok(Some(self.terms.add(Term::Ref { sym, args })))
    }
    /// The proof for both sides, when this one is for one side and only follows from it.
    pub fn whole_of_side(&self, proof: TermId) -> Option<TermId> {
        match self.terms.get(proof) {
            Term::Proj { witness, req, .. } if self.syms[req].parent == self.known.both => {
                Some(witness)
            }
            _ => None,
        }
    }
    /// The proof for one side, when a proof for both is known to be made of two.
    pub(crate) fn half_of_both(&self, proof: TermId, base: Sym) -> Option<TermId> {
        let Term::Ref { sym, args } = self.terms.get(proof) else {
            return None;
        };
        if self.syms[sym].parent != self.known.both_proof {
            return None;
        }
        let bases = self.children_of(self.known.both).iter().copied();
        let bases: List<Sym> = bases.filter(|&s| self.kind(s) == Kind::Base).collect();
        let side = bases.iter().position(|&s| s == base)?;
        self.terms.list(args).get(3 + side).copied()
    }
}
