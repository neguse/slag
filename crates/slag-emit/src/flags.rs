//! What the flags of a ray ask of a device.
//!
//! Some flags belong to features of their own, which a module has to name.
//! No compiler can know the flags that a program computes. This finds those that are set whatever happens, as validators do.

use slag_ir::*;

/// `RAY_FLAG_SKIP_TRIANGLES` and `RAY_FLAG_SKIP_PROCEDURAL_PRIMITIVES`.
pub(crate) const SKIPS: u32 = 0x300;
/// `RAY_FLAG_FORCE_OMM_2_STATE`.
pub(crate) const MICROMAPS: u32 = 0x400;

/// The flags that are set for certain when an instruction starts a ray. Other instructions have none.
pub(crate) fn of(m: &Module<Target>, b: &Body<Target>, id: InstId) -> u32 {
    let i = &b.insts[id];
    let at = match i.op {
        Op::TraceRay => 1,
        Op::RayQuery if RayStep::from_bits(i.data) == RayStep::Trace => 2,
        Op::HitObject => match HitStep::from_bits(i.data) {
            HitStep::Trace => 2,
            HitStep::Miss => 1,
            _ => return 0,
        },
        _ => return 0,
    };
    certain(m, b, b.args(id)[at])
}

fn certain(m: &Module<Target>, b: &Body<Target>, v: Val) -> u32 {
    let (mut found, mut defs) = (0, None);
    let mut waiting = slag_base::List::from([v]);
    while let Some(v) = waiting.pop() {
        if let Some(c) = v.as_const() {
            if let Const::Scalar(_, bits) = m.consts.get(c) {
                found |= *bits as u32;
            }
        } else if let Some(v) = v.as_value() {
            let defs = defs.get_or_insert_with(|| b.definitions());
            if let Some(d) = defs[v].filter(|d| b.insts[*d].op == Op::BitOr) {
                waiting.extend(b.args(d).iter().copied());
            }
        }
    }
    found
}
