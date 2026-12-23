//! The operands of a `spirv_asm` block.

use super::Lower;
use slag_base::{Diag, List, Range};
use slag_ir::{Op, TermId, Val};
use slag_sema::{NodeId, NodeKind, RefId, Res};

impl Lower<'_> {
    /// Appends the block as one instruction. Its arguments are types, values and addresses.
    pub(super) fn asm(&mut self, data: u32, args: Range<RefId>, ty: TermId) -> Res<Val> {
        let mut vals = List::new();
        for &n in self.t.args(args) {
            vals.push(match self.t.nodes[n].kind {
                NodeKind::Type(t) => Val::constant(t),
                NodeKind::PlaceOf(of) => self.address_for_asm(of)?,
                _ => self.value(n)?,
            });
        }
        if ty == TermId::VOID {
            self.b.emit(Op::Asm, data, &vals, &[]);
            return Ok(Val::constant(ty));
        }
        Ok(self.b.val(Op::Asm, data, &vals, ty))
    }
    fn address_for_asm(&mut self, of: NodeId) -> Res<Val> {
        let node = self.t.nodes[of];
        let mut place = self.place(of)?;
        self.name_component(&mut place, node.at);
        Ok(self.address(&place).unwrap_or_else(|| {
            let what = "this has no address that SPIR-V could use";
            let d = Diag::error(29103, node.span, what);
            self.w
                .diags
                .push(d.help("store it in a variable, and copy that back after the block"));
            Val::constant(TermId::ERROR)
        }))
    }
}
