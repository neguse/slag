//! How much room values have in memory that the host sees.

use slag_ir::*;

/// Bytes of a type that describes memory.
pub(crate) fn size_of(m: &Module<Target>, t: TypeId) -> u32 {
    match m.ty(t) {
        Type::Array { elem, len, stride } => {
            // The last element does not need the space behind it.
            len.saturating_sub(1)
                .saturating_mul(stride)
                .saturating_add(size_of(m, elem))
        }
        Type::Struct(s) => m.structs[s].memory.map_or(0, |m| m.size),
        t => t.scalar().map_or(0, Scalar::bits) / 8 * t.width().unwrap_or(0),
    }
}

/// The size and the alignment of a type that describes memory.
fn size_align(m: &Module<Target>, t: TypeId, rules: Rules) -> (u32, u32) {
    match m.ty(t) {
        Type::Vector(s, n) => {
            let (base, n) = (s.bits() / 8, n as u32);
            // Only the rules of GLSL round the alignment of a vector up to its size.
            let parts = match rules {
                Rules::Std140 | Rules::Std430 if n == 3 => 4,
                Rules::Std140 | Rules::Std430 => n,
                _ => 1,
            };
            (base * n, base * parts)
        }
        Type::Struct(s) => m.structs[s].memory.map_or((0, 1), |m| (m.size, m.align)),
        Type::Array { elem, len, stride } => {
            (stride.saturating_mul(len), size_align(m, elem, rules).1)
        }
        t => t.scalar().map_or((4, 4), |s| (s.bits() / 8, s.bits() / 8)),
    }
}

/// The bytes from one element of a structured buffer to the next, and the alignment of an element.
pub(crate) fn stride_of(m: &Module<Target>, elem: TypeId, rules: Rules) -> (u32, u32) {
    let (size, align) = size_align(m, elem, rules);
    let step = if rules == Rules::Std140 {
        align.max(16)
    } else {
        align.max(1)
    };
    (size.max(1).div_ceil(step).saturating_mul(step), align)
}
