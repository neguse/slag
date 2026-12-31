//! Turns an expanded program into what one target can express.
//!
//! Each pass has one job and a condition that holds when it has finished. [`slag_ir::target`] lists what holds at the end.
//! [`prepare()`] runs them in their order.
#![no_std]
#![forbid(unsafe_code)]
#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

pub mod abilities;
pub mod alike;
pub mod arrivals;
pub mod asm;
pub mod assertions;
pub mod atomics;
pub mod attributes;
pub mod blocks;
pub mod borders;
pub mod called;
pub mod calls;
pub mod carriers;
pub mod cases;
pub mod coherence;
pub mod compact;
pub mod constants;
pub mod counters;
mod denormals;
pub mod descriptors;
mod differing;
mod doubles;
pub mod draft;
mod elements;
pub mod entry;
pub mod exchange;
pub mod facts;
pub mod immediate;
pub mod inside;
pub mod integers;
pub mod interlock;
pub mod kept;
pub mod late;
pub mod late_writes;
mod legalize;
pub mod lists;
pub mod literals;
pub mod lone;
pub mod matrices;
mod matrix_places;
pub mod memory;
pub mod narrow;
pub mod neighbours;
mod nodes;
mod numbered;
mod numbers;
pub mod obfuscate;
pub mod objects;
pub mod once;
pub mod ops;
pub mod orders;
pub mod outside;
pub mod pairs;
pub mod partial;
pub mod payload;
pub mod pieces;
pub mod placement;
pub mod pointers;
pub mod precise;
mod prepare;
pub mod printed;
pub mod promote;
pub mod ranges;
pub mod rays;
pub mod reduce;
mod repeat;
pub mod resources;
pub mod sampling;
mod screen;
pub mod searched;
pub mod shown;
pub mod statics;
pub mod strings;
pub mod structure;
pub mod subpass;
pub mod systems;
pub mod tables;
pub mod taken;
pub mod texels;
pub mod tidy;
pub mod unread;
pub mod unroll;
pub mod untyped;
pub mod unwritten;
pub mod values;
mod versions;
pub mod waves;
pub mod wrapped;

pub use denormals::flush;
pub use facts::{Facts, Shape, Tables, split};
pub use legalize::{Calls, Wishes, drop_unused, legalize};
pub use prepare::{Prepared, prepare, reflect};

use slag_ir::*;

/// Brings the body of one function into its simplest form: variables are values, and nothing is left that has no effect.
pub fn clean<P: Phase, F: Facts<P>>(body: &mut Body<P>, facts: &mut F) {
    cases::join_cases(body, facts);
    tidy::tidy(body, facts, false);
    if promote::promote(body, facts) {
        tidy::tidy(body, facts, false);
    }
}
