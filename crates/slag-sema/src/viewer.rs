//! Which extensions a module sees.
//!
//! A module sees its own extensions and those of the modules that it imports, but neither what these import for themselves nor what else the program has.
//! Otherwise the members of a type would depend on modules that a module knows nothing about.
//! The question for the conformances of a type names the generic parameters around the place that asks, and those know their module.
//! Most modules have no extensions, so many modules see the same ones. They ask the same question, and one answer is enough for them.
//! The finished program sees everything, because one module can supply a type for another one with all that is said about it.

use crate::world::*;
use slag_base::List;
use slag_ir::Sym;

impl World {
    /// The generic parameters around everything in a module: none, but they say who asks.
    pub(crate) fn root_generics(&mut self, s: Sym) -> GenericsId {
        if s.is_none() {
            return GenericsId(0);
        }
        let m = self.module_of(s);
        if let Some(&g) = self.roots.get(&m) {
            return g;
        }
        let mut hidden = List::new();
        if !self.modules[m].library {
            let seen = self.imported(m);
            for (i, other) in self.modules.iter() {
                let is_own = other.library || i == m;
                if other.has_extensions && !is_own && !seen.contains(&i) {
                    hidden.push(i);
                }
            }
        }
        let same = self.hidden.iter().find(|(_, h)| **h == hidden);
        let g = match same.map(|(other, _)| *other) {
            _ if hidden.is_empty() => GenericsId(0),
            Some(other) => self.roots[&other],
            None => {
                self.hidden.insert(m, hidden);
                self.generics_table.push(Generics {
                    viewer: Some(m),
                    ..Generics::default()
                })
            }
        };
        self.roots.insert(m, g);
        g
    }
    /// Where the same module asks about something that no generic parameter has a part in.
    pub(crate) fn root_of(&self, cx: GenericsId) -> GenericsId {
        let viewer = self.generics_table[cx].viewer;
        viewer.map_or(GenericsId(0), |m| self.roots[&m])
    }
    /// Whether the module that asks has imported the one with an extension.
    pub(crate) fn sees_extension(&self, cx: GenericsId, e: Sym) -> bool {
        let viewer = self.generics_table[cx].viewer.filter(|_| !self.is_linked);
        let hidden = viewer.map(|m| &self.hidden[&m]);
        !hidden.is_some_and(|h| h.binary_search(&self.module_of(e)).is_ok())
    }
}
