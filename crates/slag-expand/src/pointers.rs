//! Pointers to memory that is not reached through another pointer.
//!
//! On a CPU everything has an address of the same kind.
//! On a GPU each kind of memory has its own, and most have none that a program could keep.

use crate::Expansion;
use crate::func::{Copying, Replace};
use slag_base::{Diag, List, Name, Span};
use slag_ir::*;
use slag_lower::{BORROWED, STRICT};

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
        if i.data == BORROWED {
            self.borrow(c, id, args[0]);
            return;
        }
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
        if old == Space::Local && i.data == STRICT {
            let word = Span::at(self.x.at.start, "__getAddress".len());
            let at = match self.w.sources.text(word) == "__getAddress" {
                true => word,
                false => self.x.at,
            };
            let d = Diag::error(
                31160,
                at,
                "a variable of a function has no address on this target",
            )
            .token(at);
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

    fn borrow(&mut self, c: &mut Copying<'_>, id: InstId, place: Val) {
        if self.x.is_for_cpu() {
            self.instead(c, id, place);
            return;
        }
        let to = self.pointee(c.src.values[c.src.insts[id].results.at(0)]);
        let ty = self.x.module.types.ptr(to, Space::Local);
        let v = c.out.val(Op::Var, Name::NONE.0, &[], ty);
        self.instead(c, id, v);
    }

    /// The type of the pointer in an optional that has nothing but a pointer.
    pub(crate) fn optional_pointer(&mut self, t: TypeId) -> Option<TypeId> {
        let Type::Struct(s) = self.x.module.types.get(t) else {
            return None;
        };
        if !self.x.optionals.contains(&s) {
            return None;
        }
        let r = self.x.finish_structs(self.w);
        self.caught(r)?;
        match &self.x.module.structs[s].fields[..] {
            [one] => Some(one.ty),
            _ => None,
        }
    }
    /// Whether such an optional has a value.
    pub(crate) fn has_pointer(&mut self, c: &mut Copying<'_>, v: Val, content: TypeId) -> Val {
        let types = &mut self.x.module.types;
        let (word, flag) = (types.scalar(Scalar::U64), types.scalar(Scalar::Bool));
        let zero = Val::constant(self.x.module.consts.add(Const::Scalar(Scalar::U64, 0)));
        let p = c.out.val(Op::Field, 0, &[v], content);
        let address = c.out.val(Op::PtrToInt, 0, &[p], word);
        c.out.val(Op::Ne, 0, &[address, zero], flag)
    }
    /// The only part of such an optional, which is null when it has no value.
    pub(crate) fn pointer_if(
        &mut self,
        c: &mut Copying<'_>,
        v: Val,
        has: Val,
        content: TypeId,
    ) -> List<Val> {
        let known = has.as_const().map(|k| self.x.module.consts.get(k).clone());
        if let Some(Const::Scalar(_, 1)) = known {
            return List::from([v]);
        }
        let null = Val::constant(self.x.zero(content));
        List::from([c.out.val(Op::Select, 0, &[has, v, null], content)])
    }
}
