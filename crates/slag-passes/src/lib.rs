//! Turns an expanded program into what one target can express.
//!
//! Each pass has one job and a condition that holds when it has finished. [`slag_ir::target`] lists what holds at the end.
#![no_std]
#![forbid(unsafe_code)]

pub mod calls;
pub mod cases;
pub mod compact;
pub mod draft;
pub mod entry;
pub mod facts;
pub mod fold;
pub mod memory;
pub mod placement;
pub mod promote;
pub mod reduce;
pub mod resources;
pub mod structure;
pub mod systems;
pub mod tidy;

pub use facts::{Facts, Shape, Tables, split};

use slag_ir::*;

/// Brings the body of one function into its simplest form: variables are values, and nothing is left that has no effect.
pub fn clean<P: Phase, F: Facts<P>>(body: &mut Body<P>, facts: &mut F) {
    cases::join_cases(body, facts);
    tidy::tidy(body, facts, false);
    if promote::promote(body, facts) {
        tidy::tidy(body, facts, false);
    }
}
