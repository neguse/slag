//! Which extensions a module sees.
//!
//! A module sees its own extensions and those of the modules that it imports, but neither what these import for themselves nor what else the program has.
//! Otherwise the members of a type would depend on modules that a module knows nothing about.
//! The question for the conformances of a type names the generic parameters around the place that asks, and those know their module.
//! It looks at its own extensions first, and then at those of its imports in their order. Of two that are as good as each other, the first one counts.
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
        let mut sight = Sight::default();
        if !self.modules[m].library {
            let seen = self.imported(m);
            for (i, other) in self.modules.iter() {
                let is_own = other.library || i == m;
                if other.has_extensions && !is_own && !seen.contains(&i) {
                    sight.hidden.push(i);
                }
            }
            let mut order: List<ModuleId> = [m].into_iter().chain(seen).collect();
            order.retain(|&i| self.modules[i].has_extensions && !self.modules[i].library);
            // Without extensions for many types, the order says nothing about which claim counts.
            let has_general = order.iter().any(|&i| self.modules[i].has_general);
            if has_general && !order.is_sorted_by_key(|&i| self.modules[i].turn) {
                sight.order = order;
            }
        }
        let same = self.sights.iter().find(|(_, s)| **s == sight);
        let g = match same.map(|(other, _)| *other) {
            _ if sight == Sight::default() => GenericsId(0),
            Some(other) => self.roots[&other],
            None => {
                self.sights.insert(m, sight);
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
        let hidden = viewer.map(|m| &self.sights[&m].hidden);
        !hidden.is_some_and(|h| h.binary_search(&self.module_of(e)).is_ok())
    }
    /// Which one comes first of the extensions that extend the same type or ask for the same interface.
    pub(crate) fn turn_of(&self, cx: GenericsId, e: Sym) -> (bool, usize, Turn) {
        let m = self.module_of(e);
        let viewer = self.generics_table[cx].viewer;
        let order = viewer.map_or(&[][..], |v| &self.sights[&v].order);
        let at = order.iter().position(|&x| x == m).unwrap_or(order.len());
        (!self.has(e, flag::LIBRARY), at, self.modules[m].turn)
    }
}
