//! Pointers to memory that is not reached through another pointer.
//!
//! On a CPU everything has an address of the same kind.
//! On a GPU each kind of memory has its own, and most have none that a program could keep.

use crate::Expansion;
use crate::func::{Copying, Replace};
use slag_base::Diag;
use slag_ir::*;

impl Expansion {
    /// Whether the program runs on a CPU, where the memory of a function has an address like any other.
    pub(crate) fn is_for_cpu(&mut self) -> bool {
        self.uses_target = true;
        self.program.target.has.only_target() == Cap::find("cpu_kernel_cpp")
    }
}

impl Replace<'_> {
    /// Makes the address of a place, or a pointer to another type, into a pointer of the source language.
    pub(crate) fn point(&mut self, c: &mut Copying<'_>, id: InstId) {
        let i = c.src.insts[id];
        let args = c.vals(c.src.args(id), self);
        let to = self.result_type(c, id);
        let from = self.val_type(c, args[0]);
        let space_of = |t: Type| match t {
            Type::Ptr { space, .. } => Some(space),
            _ => None,
        };
        let types = &self.x.module.types;
        let (Some(old), Some(new)) = (space_of(types.get(from)), space_of(types.get(to))) else {
            self.give_nothing(c, id);
            return;
        };
        if from == to && old == Space::Device {
            self.instead(c, id, args[0]);
            return;
        }
        if old == Space::Device && new == Space::Device || self.x.is_for_cpu() {
            self.emit(c, id, &args, to);
            return;
        }
        if from == to {
            self.instead(c, id, args[0]);
            return;
        }
        if old == Space::Local && i.data == 1 {
            let d = Diag::error(
                31160,
                self.x.at,
                "a variable of a function has no address on this target",
            );
            self.w.diags.push(d.help(
                "pass the variable as 'inout' instead, or keep the value in a buffer or in 'groupshared' memory",
            ));
        } else {
            self.x.unsupported(
                self.w,
                "the address of something that is not behind a pointer",
            );
        }
        self.give_nothing(c, id);
    }
}
