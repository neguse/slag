//! Modules that say in different ways how one type conforms to one interface.
//!
//! A module sees only the extensions that it has imported, see [`crate::viewer`]. They decide which members a type has for it and which interfaces the type conforms to.
//! But the code of all modules becomes one program, and there a type conforms to an interface in one way, as upstream has it.
//! So what a module means can depend on another module that it knows nothing about.

use crate::world::*;
use slag_base::{List, Map, Set, Shared};
use slag_ir::{Sym, Term, TermId};

/// Somebody says that a type conforms to an interface.
struct Claim {
    interface: Sym,
    /// The declaration of the type. It is [`Sym::NONE`] for an extension of everything that fulfils a constraint.
    head: Sym,
    by: ModuleId,
}

impl World {
    /// Puts the proofs that count in the whole program in the place of those that a module sees.
    ///
    /// Every module gets the same ones, or a function of one module could not take what another one has made.
    pub(crate) fn settle_claims(&mut self, cx: GenericsId, ty: TermId, at: usize) -> Res<()> {
        let all = if self.terms.has_params(ty) {
            self.open_facets.push(OpenFacets {
                sees_all: true,
                ..OpenFacets::new((cx, ty))
            });
            let r = self.find_facets(cx, ty, at + 1);
            self.open_facets.truncate(at + 2);
            let open = self.open_facets.pop();
            r?;
            Shared::new(open.map(|o| o.facets).unwrap_or_default())
        } else {
            self.facets(GenericsId(0), ty)?
        };
        for i in 0..self.open_facets[at].facets.len() {
            let f = self.open_facets[at].facets[i];
            let mut all = all.iter().filter(|g| g.proof.is_some());
            if let Some(&g) = all.find(|g| (g.term, g.up) == (f.term, f.up))
                && !self.is_agreed_later(&f)
                && !self.is_agreed_later(&g)
            {
                self.open_facets[at].facets[i] = g;
            }
        }
        Ok(())
    }
    /// Whether the claim is one of an extension for many types. Which of these count is known only when the program is put together, see [`World::agreed`].
    fn is_agreed_later(&self, f: &Facet) -> bool {
        f.proof.is_none_or(|proof| {
            let by = self.claimant(proof).1;
            !by.is_none() && self.is_general(by) && !self.has(by, flag::LIBRARY)
        })
    }
    /// Whether a module can mean something else because of another one that it does not import.
    ///
    /// Only what they declare counts here, and not whether anybody asks for it.
    pub fn has_rivals(&mut self) -> Res<bool> {
        let extends = |(_, m): (_, &Module)| m.has_extensions && !m.library;
        if !self.modules.iter().any(extends) {
            return Ok(false);
        }
        self.settle_extensions()?;
        let all = self.extensions.iter();
        let all = all.flat_map(|(head, l)| l.iter().map(|e| (*head, *e)));
        let own = all.filter(|(_, e)| !self.has(*e, flag::LIBRARY));
        let own: List<(Sym, Sym)> = own.collect();
        let mut claims = List::new();
        for &(head, e) in &own {
            self.add_claims(e, head, 0, &mut claims)?;
        }
        if claims.is_empty() {
            return Ok(false);
        }
        let mut types: Set<Sym> = own.iter().map(|(head, _)| *head).collect();
        if types.contains(&Sym::NONE) {
            for (_, d) in self.syms.iter() {
                if d.kind == Kind::Base && d.flags & flag::LIBRARY == 0 {
                    types.insert(d.parent);
                }
            }
        }
        for &t in types.iter() {
            // What a type says itself about an interface goes before every extension, but not what only follows from that.
            if !t.is_none() && !matches!(self.kind(t), Kind::Extension | Kind::Interface) {
                self.add_claims(t, t, 1, &mut claims)?;
            }
        }
        self.meter.work(claims.len());
        let mut by_type = Map::new();
        let mut by_interface: Map<Sym, List<ModuleId>> = Map::new();
        for c in &claims {
            if *by_type.get_or_insert_with((c.interface, c.head), || c.by) != c.by {
                return Ok(true);
            }
            let by = by_interface.get_or_insert_with(c.interface, List::new);
            // Two different ones are enough to know that there is another one than any given one.
            if by.len() < 2 && !by.contains(&c.by) {
                by.push(c.by);
            }
        }
        let mut general = claims.iter().filter(|c| c.head.is_none());
        Ok(general.any(|c| by_interface[&c.interface].iter().any(|m| *m != c.by)))
    }
    /// Adds what a declaration says about a type, with everything that follows from it over at least `from` steps.
    fn add_claims(&mut self, s: Sym, head: Sym, from: u32, claims: &mut List<Claim>) -> Res<()> {
        let ty = self.this_type(s)?;
        let args = self.generics_len(s)?;
        let args = self.terms.identity(args);
        let by = self.module_of(s);
        for b in List::from(self.children_of(s)) {
            if self.kind(b) != Kind::Base {
                continue;
            }
            let interface = self.type_of(b)?;
            let proof = self.terms.add(Term::Ref { sym: b, args });
            for p in self.inherited(interface, ty, proof)? {
                if self.claimant(p.proof).0 >= from {
                    claims.push(Claim {
                        interface: p.scope,
                        head,
                        by,
                    });
                }
            }
        }
        Ok(())
    }
}
