//! What SPIR-V and GLSL have in common about hit objects and about what the stages of ray tracing exchange.

use slag_ir::*;

/// Whose extension a module has its hit objects from. Their types differ, so a module can have only one.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Vendor {
    Nv,
    Ext,
}

impl Vendor {
    /// `offers_nv` tells whether the host has named the extension of the vendor.
    ///
    /// Without that, the extension for all devices is used as long as it has everything that the program needs.
    pub fn of(m: &Module<Target>, offers_nv: bool) -> Vendor {
        let mut all = m.funcs.iter().flat_map(|(_, f)| f.body.insts.iter());
        if offers_nv || all.any(|(_, i)| is_only_nv(i)) {
            Vendor::Nv
        } else {
            Vendor::Ext
        }
    }
    /// The end of the names.
    pub fn suffix(self) -> &'static str {
        match self {
            Vendor::Nv => "NV",
            Vendor::Ext => "EXT",
        }
    }
}

fn is_only_nv(i: &Inst) -> bool {
    use RayValue::*;
    match i.op {
        Op::HitObject => matches!(HitStep::from_bits(i.data), HitStep::Make | HitStep::MakeAt),
        Op::HitObjectGet => matches!(
            RayValue::from_bits(i.data),
            ClusterId
                | SpherePosition
                | SphereRadius
                | SweptPositions
                | SweptRadii
                | IsSphere
                | IsSwept
        ),
        _ => false,
    }
}

/// Whether an operand is a constant without any bits.
pub(crate) fn is_zero(m: &Module<Target>, v: Val) -> bool {
    let c = v.as_const().map(|c| m.consts.get(c));
    matches!(c, Some(Const::Zero(_) | Const::Scalar(_, 0)))
}

/// The number by which an instruction names a variable that stages exchange: its place among those of the same memory.
///
/// A shader has only one variable for what it receives, so that needs no number.
pub(crate) fn location(m: &Module<Target>, g: GlobalId) -> Option<u32> {
    let space = m.globals[g].space;
    if !matches!(
        space,
        Space::RayPayload | Space::CallableData | Space::HitObjectAttribute
    ) {
        return None;
    }
    let mut all = m.globals.iter().filter(|(_, o)| o.space == space);
    all.position(|(id, _)| id == g).map(|n| n as u32)
}
