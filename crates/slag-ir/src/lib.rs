//! The intermediate representation of slag.
//!
//! See `docs/architecture.md` for why control flow is nested and why there are three phases.
#![no_std]
#![forbid(unsafe_code)]
#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

pub mod body;
pub mod borders;
pub mod caps;
mod caps_table;
pub mod coop;
mod denormals;
pub mod fold;
pub mod index;
pub mod module;
pub mod native;
pub mod nodes;
pub mod note;
pub mod op;
pub mod parse;
pub mod print;
pub mod printf;
pub mod rays;
mod room;
pub mod setup;
pub mod spirv;
pub mod target;
pub mod term;
pub mod types;
pub mod verify;
pub mod verify_target;

pub use body::*;
pub use borders::seen_by_others;
pub use caps::{Cap, Lack, Need, Offer, Rule, listed};
pub use coop::{
    Component, MatrixOrder, MatrixPlace, MatrixUse, TENSOR_DIMS, TensorClamp, TensorPart,
};
pub use denormals::{Denormal, Denormals};
pub use module::*;
pub use native::{Header, Native};
pub use nodes::{Grid, Launch, Node, NodeId, NodeKind, Port};
pub use note::*;
pub use op::{
    Atomic, Attribute, Barrier, Combination, Effect, Level, MemoryUse, Op, Order, Packing, Part,
    Precision, Sample, Scope, Swizzle, TessFactors, Wave, string_hash,
};
pub use parse::{parse, parse_ok};
pub use print::{print, print_all};
pub use rays::{HitEnd, HitStep, PayloadAccess, RayStep, RayValue};
pub use room::Room;
pub use setup::*;
pub use target::{Filler, Jumps, Lang, Platform};
pub use term::{BadShape, Calc, ListId, Pass, Shape, Sym, Term, TermId, Terms};
pub use types::*;
pub use verify::{assert_valid, check, check_operands, used_constants, verify};
pub use verify_target::{unstructured_jump, verify_target};
