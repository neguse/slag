//! The core library, which every program can use without importing it.
//!
//! It is written in the language itself. Two attributes connect it with the compiler:
//! `[__magic("vector")]` marks the declaration that the compiler means when it speaks of a vector, and
//! `[__op("add")]` marks a function that stands for one instruction.
//! Everything else is an ordinary declaration, so a new function needs no change to the compiler.
//!
//! The source is read when the compiler is built. Sessions use the image that comes out of it.
#![no_std]
#![forbid(unsafe_code)]
#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

// The build script needs the same list.
include!("files.rs");

/// The module `core`, then all of [`MODULES`], in the form that `slag-image` reads.
pub static IMAGE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/library.image"));
