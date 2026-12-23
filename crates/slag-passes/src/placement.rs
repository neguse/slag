//! The questions that passes ask about places, answered by the layouts of the module.

use crate::entry::Locations;
use crate::resources::Bindings;
use slag_base::List;
use slag_ir::*;
use slag_layout::{Class, LayoutId, Layouts, Offset, Shape, Var};

impl Locations for Layouts {
    fn location(&self, entry: EntryId, param: Option<u32>, path: &[u32]) -> Option<u32> {
        let e = self.entries.get(entry)?;
        let var = match param {
            Some(k) => e.params.iter().find(|p| p.var == Var::Param(entry, k))?,
            None => e.result.as_ref()?,
        };
        let mut at = var.location()?;
        let class = [Class::Input, Class::Output]
            .into_iter()
            .find(|c| var.offset(*c).is_some())?;
        let mut layout = var.layout;
        for &step in path {
            let t = &self.types[layout];
            match &t.shape {
                Shape::Struct(_) => {
                    let f = self.field(layout, step)?;
                    at = at.checked_add(f.offset(class)?.index.small()?)?;
                    layout = f.layout;
                }
                Shape::Array { elem, .. } => {
                    let each = self.types[*elem].count(class).small()?;
                    at = at.checked_add(each.checked_mul(step)?)?;
                    layout = *elem;
                }
                // Each row has a location of its own.
                Shape::Matrix { .. } => at = at.checked_add(step)?,
                _ => return None,
            }
        }
        Some(at)
    }
}

impl Bindings for Layouts {
    fn binding(&self, global: GlobalId, path: &[u32]) -> List<Binding> {
        Layouts::binding(self, global, path)
    }
    fn scope(&self, entry: Option<EntryId>) -> List<Binding> {
        let scope = match entry {
            None => &self.scope,
            Some(e) => match self.entries.get(e) {
                Some(e) => &e.scope,
                None => return List::new(),
            },
        };
        let Some(buffer) = scope.buffer else {
            return List::new();
        };
        let Shape::Container { own, .. } = &self.types[buffer].shape else {
            return List::new();
        };
        let mut out = List::new();
        for u in &self.types[own.layout].uses {
            let Class::Bind(class) = u.class else {
                continue;
            };
            let base = scope.offsets.iter().find(|o| o.class == u.class);
            let inner = own.offset(u.class);
            let of = |o: Option<Offset>| {
                let index = o.and_then(|o| o.index.small());
                (o.map_or(0, |o| o.set), index.unwrap_or(0))
            };
            let (base, inner) = (of(base.copied()), of(inner));
            out.push(Binding {
                class,
                // The source may ask for the last number that there is.
                set: base.0.saturating_add(inner.0),
                index: base.1.saturating_add(inner.1),
            });
        }
        out
    }
    fn is_loose(&self, global: GlobalId) -> bool {
        let var = self.globals.get(global);
        var.is_some_and(|v| v.offset(Class::Specialization).is_none())
    }
}

/// The layout of what is reached from a global through these fields. Arrays and buffers do not count as steps.
pub fn layout_at(layouts: &Layouts, global: GlobalId, path: &[u32]) -> Option<LayoutId> {
    let mut at = layouts.globals.get(global)?.layout;
    for &step in path {
        at = layouts.field(at, step)?.layout;
    }
    Some(at)
}
