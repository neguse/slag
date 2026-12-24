//! Resources that a constant buffer cannot hold, although the program declares them in one.

use super::{Leaf, Splitter};
use slag_base::{Diag, List, Loc, Span, Text, text};
use slag_ir::*;

impl Splitter<'_> {
    /// Warns about a constant buffer from which resources move to bindings of their own.
    ///
    /// The host has to bind more than the one buffer that the declaration shows.
    /// Direct3D has registers for each kind of resource, so there nobody expects them in the buffer.
    pub(super) fn warn_moved(&mut self, m: &Module<Mono>, g: GlobalId, found: &[Leaf]) {
        let global = &m.globals[g];
        let mut ty = global.ty;
        while let Type::Array { elem, .. } = m.types.get(ty) {
            ty = elem;
        }
        let Type::ConstantBuffer { elem, .. } = m.types.get(ty) else {
            return;
        };
        let Type::Struct(s) = m.types.get(elem) else {
            return;
        };
        let holds_data = found.iter().any(|l| l.path.is_empty());
        let is_binding_each = self.platform.lang.is_khronos() || self.platform.lang == Lang::Wgsl;
        if !is_binding_each || !holds_data || global.span.is_none() {
            return;
        }
        let mut moved: List<u32> = found
            .iter()
            .filter_map(|l| l.path.first().copied())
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
        let name = Text::from(self.names.get(global.name));
        let what = "is not completely in the constant buffer, because resources need bindings of their own";
        let help = "use a 'ParameterBlock', or declare the resources outside of the buffer";
        let d = Diag::warning(31106, global.span, text!("'{name}' {what}")).help(help);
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
