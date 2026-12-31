//! Resources that a constant buffer cannot hold, although the program declares them in one.

use super::{Leaf, Splitter, Walk};
use slag_base::{Diag, List, Loc, Span, Text, text};
use slag_ir::*;

impl Splitter<'_> {
    /// Warns about a constant buffer from which resources move to bindings of their own.
    ///
    /// The host has to bind more than the one buffer that the declaration shows.
    /// Direct3D has registers for each kind of resource, so there nobody expects them in the buffer.
    ///
    /// `w` is at the buffer, which has data besides the resources in `found`.
    pub(super) fn warn_moved(&mut self, m: &Module<Mono>, w: &Walk, elem: TypeId, found: &[Leaf]) {
        let Type::Struct(s) = m.types.get(elem) else {
            return;
        };
        let (name, at) = w.declared;
        let is_binding_each = self.platform.lang.is_khronos() || self.platform.lang == Lang::Wgsl;
        if !is_binding_each || at.is_unknown() {
            return;
        }
        let mut moved: List<u32> = found
            .iter()
            .filter_map(|l| l.path.get(w.path.len()).copied())
            .collect();
        moved.dedup();
        let fields = &m.structs[s].fields;
        // One warning says enough about all buffers with the same content.
        let Some(&first) = moved.first() else {
            return;
        };
        if !self.warned.insert((fields[first as usize].loc, 31106)) {
            return;
        }
        let name = Text::from(self.names.get(name));
        let what = "is not completely in the constant buffer, because resources need bindings of their own";
        let help = "use a 'ParameterBlock', or declare the resources outside of the buffer";
        let d = Diag::warning(31106, at, text!("'{name}' {what}")).help(help);
        self.diags.push(d);
        for k in moved {
            let f = &fields[k as usize];
            let what = text!(
                "'{}' gets a binding outside of '{name}'",
                self.names.get(f.name)
            );
            if f.loc != Loc::NONE {
                let d = Diag::warning(31107, Span::at(f.loc, 1), what);
                self.diags.push(d);
            }
        }
    }
}
