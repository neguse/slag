//! Where fields without data begin.
//!
//! Their layouts do not say it, because no byte is there.
//! But a program can take the address of such a field and go on from it, so the code of a target and the interpreter have to agree on it, and both ask here.

use crate::{LayoutId, Layouts, Shape, Size};
use slag_base::{List, Map};

/// Remembers the alignments that types have when their parts without data count too.
#[derive(Clone, Debug, Default)]
pub struct Starts(Map<LayoutId, u32>);

impl Starts {
    /// The first byte of each field of a struct, which come in the order of the source with their layouts and the places that these have.
    ///
    /// A field without data is where C puts an array without elements at the end of a struct.
    /// `None` when the place of another field is not a number.
    pub fn of(&mut self, layouts: &Layouts, fields: &[(LayoutId, Size)]) -> Option<List<u64>> {
        let mut end = 0u64;
        let mut all = List::new();
        for &(field, place) in fields {
            let size = match layouts.types[field].size() {
                // Nothing comes after it.
                Size::UNBOUNDED => 1,
                size => size.finite()?,
            };
            let start = match size {
                0 => end.checked_next_multiple_of(self.alignment(layouts, field).max(1) as u64)?,
                _ => place.finite()?,
            };
            all.push(start);
            end = end.max(start.checked_add(size)?);
        }
        Some(all)
    }
    fn alignment(&mut self, layouts: &Layouts, at: LayoutId) -> u32 {
        if let Some(&known) = self.0.get(&at) {
            return known;
        }
        let t = &layouts.types[at];
        let align = match &t.shape {
            Shape::Array { elem, .. } => t.align.max(self.alignment(layouts, *elem)),
            Shape::Struct(fields) => fields.iter().fold(t.align, |align, f| {
                align.max(self.alignment(layouts, f.layout))
            }),
            _ => t.align,
        };
        self.0.insert(at, align);
        align
    }
}
