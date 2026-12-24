//! Buffers without a length, which on a CPU are nothing but the address of their first element.
//!
//! Hosts write such addresses into their own structs, so a value of this type has to have the size of one.

use crate::Expansion;
use crate::func::{Copying, Replace};
use slag_ir::*;
use slag_sema::World;

impl Expansion {
    /// The type of a buffer without a length, if it is an address. `elem` is `None` for a raw buffer.
    pub(crate) fn bare_buffer(
        &mut self,
        w: &mut World,
        elem: Option<TypeId>,
        rules: Rules,
    ) -> Option<Type> {
        // The interpreter also runs programs as if it were a target where this is a resource, and those can use atomics on it.
        if !self.is_for_cpu() || self.program.target.stands_for.is_some() {
            return None;
        }
        Some(match elem {
            Some(to) => Type::Ptr {
                to,
                space: self.named_memory(w, rules),
            },
            None => Type::Ptr {
                to: self.module.types.scalar(Scalar::U8),
                space: Space::Device,
            },
        })
    }
}

impl Replace<'_> {
    /// The address of the first element of a buffer, for a buffer without a length. `None` for other types.
    pub(crate) fn first_element(&mut self, c: &mut Copying<'_>, v: Val, to: TypeId) -> Option<Val> {
        let from = self.type_at(c, v);
        let Type::Ptr { to: elem, .. } = self.x.module.types.get(to) else {
            return None;
        };
        let op = match from {
            Type::StructuredBuffer { .. } => Op::BufPtr,
            Type::ByteBuffer { .. } => Op::BytePtr,
            _ => return None,
        };
        let zero = self.x.module.consts.add(Const::Scalar(Scalar::U32, 0));
        let ty = self.x.module.types.ptr(elem, Space::Storage);
        let first = c.out.val(op, 0, &[v, Val::constant(zero)], ty);
        Some(c.out.val(Op::PtrCast, 0, &[first], to))
    }
    /// Reads or writes a buffer that is only an address. `false` when the instruction does something else.
    pub(crate) fn uses_bare_buffer(&mut self, c: &mut Copying<'_>, id: InstId) -> bool {
        let op = c.src.insts[id].op;
        let args = c.vals(c.src.args(id), self);
        let Some(Type::Ptr { .. }) = args.first().map(|&a| self.type_at(c, a)) else {
            return false;
        };
        let base = self.val_type(c, args[0]);
        let place = c.out.val(Op::PtrOffset, 0, &[args[0], args[1]], base);
        if op == Op::BufPtr {
            self.instead(c, id, place);
            return true;
        }
        self.x.uses_target = true;
        // Raw buffers have rules of their own, which other pointers do not follow.
        let rules = self.x.program.target.platform.storage_rules;
        let space = Space::device(rules.unwrap_or(Rules::Scalar)).unwrap_or(Space::Device);
        let to = match op {
            Op::ByteStore => self.val_type(c, args[2]),
            _ => self.result_type(c, id),
        };
        let ty = self.x.module.types.ptr(to, space);
        let place = c.out.val(Op::PtrCast, 0, &[place], ty);
        if op == Op::ByteStore {
            c.out.emit(Op::Store, 0, &[place, args[2]], &[]);
        } else {
            let v = c.out.val(Op::Load, 0, &[place], to);
            self.instead(c, id, v);
        }
        true
    }
}
