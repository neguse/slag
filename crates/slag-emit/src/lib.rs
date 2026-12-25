//! Writes the IR of a target as SPIR-V or as text of a shading language.
#![no_std]
#![forbid(unsafe_code)]
#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

pub mod dxil;
pub mod spirv;
pub mod text;

mod exported;
mod flags;
mod formats;
mod hits;
mod limits;
mod pushed;
mod sizes;

use slag_base::Set;
use slag_ir::*;

/// How many elements an array has.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Length {
    Known(u32),
    /// The host sets it together with the specialization constants.
    Late(ConstId),
    /// As many as the host binds, or as its memory has room for.
    Open,
}

impl Length {
    /// The element and the length of an array.
    pub fn of(t: Type) -> Option<(TypeId, Length)> {
        Some(match t {
            Type::Array { elem, len, .. } => (elem, Length::Known(len)),
            Type::LateArray { elem, len, .. } => (elem, Length::Late(len)),
            Type::RuntimeArray { elem, .. } => (elem, Length::Open),
            _ => return None,
        })
    }
}

/// The functions that code comes to from these, which belong to them, and the globals that all of them name.
pub(crate) fn reached(
    m: &Module<Target>,
    starts: impl IntoIterator<Item = FuncId>,
) -> (Set<FuncId>, Set<GlobalId>) {
    let mut funcs: Set<FuncId> = starts.into_iter().collect();
    let mut globals = Set::new();
    let mut next = 0;
    while next < funcs.len() {
        let body = &m.funcs[*funcs.at(next)].body;
        next += 1;
        for &i in body.order.as_slice() {
            for c in body.args(i).iter().filter_map(|a| a.as_const()) {
                if let Const::Global(g) = m.consts.get(c) {
                    globals.insert(*g);
                }
            }
            if body.insts[i].op.names_function() {
                funcs.insert(FuncId(body.insts[i].data));
            }
        }
    }
    (funcs, globals)
}

/// Whether the size of the clusters is a constant, as every language wants it, or there are no clusters.
pub(crate) fn size_is_known(w: Wave, args: &[Val], second: Type) -> bool {
    let size = match w {
        Wave::Rotate => args.get(2),
        _ if w.combination().is_some() && second.width() == Some(1) => args.get(1),
        _ => None,
    };
    size.is_none_or(|v| v.as_const::<ConstId>().is_some())
}
