//! What SPIR-V and GLSL have in common about hit objects and about what the stages of ray tracing exchange.

use slag_base::Set;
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

/// The number by which an instruction names a variable that stages exchange.
///
/// A source of GLSL has chosen it. Other variables get the next number that is free among those that the instruction can name.
/// A shader has only one variable for what it receives, so that needs no number of its own.
pub(crate) fn location(m: &Module<Target>, g: GlobalId) -> Option<u32> {
    let kind = |g: &Global| match g.space {
        Space::RayPayload | Space::RayPayloadIn => Some(0),
        Space::CallableData | Space::CallableDataIn => Some(1),
        Space::HitObjectAttribute => Some(2),
        _ => None,
    };
    let chosen = |g: &Global| g.io.and_then(|io| io.location);
    let own = &m.globals[g];
    let mine = kind(own)?;
    if chosen(own).is_some() {
        return chosen(own);
    }
    if own.space.is_received() {
        return None;
    }
    let alike = || m.globals.iter().filter(|(_, o)| kind(o) == Some(mine));
    let taken: Set<u32> = alike().filter_map(|(_, o)| chosen(o)).collect();
    let mut open = alike().filter(|(_, o)| o.space == own.space && chosen(o).is_none());
    let place = open.position(|(id, _)| id == g)?;
    (0..).filter(|n| !taken.contains(n)).nth(place)
}
