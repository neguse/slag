//! The arguments of a `spirv_asm` block.

use crate::func::{Copying, Replace};
use slag_base::{List, Name};
use slag_ir::spirv::Block;
use slag_ir::*;

impl Replace<'_> {
    /// Copies a block. A type among its arguments becomes the undefined value of that type, so that whoever changes types later changes it too.
    pub(crate) fn asm(&mut self, c: &mut Copying<'_>, id: InstId) {
        let i = c.src.insts[id];
        let code = Block::read(self.w.names.get(Name(i.data))).unwrap_or_default();
        let mut args = List::new();
        for (n, &a) in c.src.args(id).iter().enumerate() {
            let is_type = code.takes_type(n as u32);
            args.push(match a.as_const().filter(|_| is_type) {
                Some(t) => {
                    let t = Edit::<Generic, Mono>::ty(self, t);
                    Val::constant(self.x.module.consts.add(Const::Undef(t)))
                }
                None => c.val(a, self),
            });
        }
        let results: List<TypeId> = i
            .results
            .iter()
            .map(|r| Edit::<Generic, Mono>::ty(self, c.src.values[r]))
            .collect();
        let new = c.out.emit(Op::Asm, i.data, &args, &results);
        for (old, new) in i.results.iter().zip(c.out.results(new).iter()) {
            c.map(old, Val::value(new));
        }
    }
}
