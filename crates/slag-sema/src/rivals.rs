//! Modules that say in different ways how one type conforms to one interface.
//!
//! A module sees only the extensions that it has imported, see [`crate::viewer`]. They decide which members a type has for it and which interfaces the type conforms to.
//! But the code of all modules becomes one program, and there a type conforms to an interface in one way, as upstream has it.
//! So what a module means can depend on another module that it knows nothing about.

use crate::world::*;
use slag_base::Shared;
use slag_ir::TermId;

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
        let own = self.open_facets[at].facets.iter_mut();
        for f in own.filter(|f| f.proof.is_some()) {
            let mut all = all.iter().filter(|g| g.proof.is_some());
            if let Some(g) = all.find(|g| (g.term, g.up) == (f.term, f.up)) {
                *f = *g;
            }
        }
        Ok(())
    }
}
