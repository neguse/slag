//! Which extensions a module sees.
//!
//! A module sees its own extensions and those of the modules that it imports, but not what these import for themselves.
//! The question for the conformances of a type names the generic parameters around the place that asks, and those know their module.
//! Most programs hide nothing from any of their modules. Then all modules ask the same question, and one answer is enough for them.

use crate::world::*;
use slag_base::{List, Set};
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
        let mut seen: Set<ModuleId> = self.imported(m).into_iter().collect();
        seen.insert(m);
        let mut all = List::from([m]);
        let mut known = Set::from_iter([m]);
        while let Some(m) = all.pop() {
            for &i in &self.modules[m].imports {
                if known.insert(i) {
                    all.push(i);
                }
            }
        }
        let is_hidden = |i: &&ModuleId| !self.modules[**i].library && !seen.contains(*i);
        let hides = !self.modules[m].library && known.iter().any(|i| is_hidden(&i));
        let g = match hides {
            true => {
                self.hidden
                    .insert(m, known.iter().filter(is_hidden).copied().collect());
                self.generics_table.push(Generics {
                    viewer: Some(m),
                    ..Generics::default()
                })
            }
            false => GenericsId(0),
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
        let hidden = self.generics_table[cx].viewer.map(|m| &self.hidden[&m]);
        !hidden.is_some_and(|h| h.contains(&self.module_of(e)))
    }
}
