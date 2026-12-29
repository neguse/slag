//! What several emitters say in place of something that their target does not have.

/// For functions that no graphics device has for `double`.
pub const ROUNDED: &str = "convert the operands to 'float', which gives fewer digits";
/// For hits, which only a search can find in Direct3D.
pub const TRACED: &str = "trace a ray that finds the hit, or take the hit of a ray query";
/// For what only the devices of one maker know, and only through a library of their own.
pub const NOTHING: &str = "leave it out for this target, for example with '__target_switch'";
