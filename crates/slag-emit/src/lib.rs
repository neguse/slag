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
mod instead;
mod limits;
mod pushed;
mod sizes;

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

/// Whether the size of the clusters is a constant, as every language wants it, or there are no clusters.
pub(crate) fn size_is_known(w: Wave, args: &[Val], second: Type) -> bool {
    let size = match w {
        Wave::Rotate => args.get(2),
        _ if w.combination().is_some() && second.width() == Some(1) => args.get(1),
        _ => None,
    };
    size.is_none_or(|v| v.as_const::<ConstId>().is_some())
}
