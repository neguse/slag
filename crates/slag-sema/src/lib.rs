//! Finds out what names mean, gives every expression a type, and chooses between functions.
//!
//! The result of a body is a [`Checked`] tree, in which nothing is left to decide.
//! Generic code is checked once, before its arguments are known.
#![no_std]
#![forbid(unsafe_code)]
#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

mod access;
pub mod attributes;
mod bases;
mod bits;
mod blocks;
mod both;
mod bound;
mod call;
mod check;
mod choice;
mod classes;
mod conform;
mod contents;
mod convert;
mod counters;
mod custom;
pub mod describe;
mod diff;
mod dyn_rules;
mod dynamic;
mod ends;
mod entry;
mod equal;
mod errors;
mod exposed;
mod fold;
mod functions;
mod glsl;
mod groups;
mod hidden;
mod infer;
mod init;
mod instruction;
mod lambda;
mod layouts;
mod library;
mod link;
mod marks;
mod meaning;
mod modifiers;
mod need;
mod nest;
pub mod notes;
mod ops;
mod own_attributes;
mod packs;
mod payload;
mod pointers;
mod promise;
mod qualifiers;
mod query;
mod registers;
mod repeat;
mod results;
mod semantics;
mod shader_types;
mod shared;
mod show;
mod size;
mod specialized;
mod spirv_asm;
mod stages;
mod stmt;
mod targets;
mod textures;
mod threads;
pub mod tree;
mod unknown;
mod unreached;
mod uses;
mod walk;
mod words;
pub mod world;

pub use check::Fx;
pub use custom::Custom;
pub use diff::{Derived, Level, Role, View};
pub use entry::{EntryPoint, Inside};
pub use instruction::Instruction;
pub use link::Links;
pub use need::{options_for, shortage};
pub use query::too_long;
pub use spirv_asm::REFUSED;
pub use targets::Meaning;
pub use threads::{ThreadCount, wrong_thread_count};
pub use tree::*;
pub use unreached::Unreached;
pub use world::*;
