//! Finds out what names mean, gives every expression a type, and chooses between functions.
//!
//! The result of a body is a [`Checked`] tree, in which nothing is left to decide.
//! Generic code is checked once, before its arguments are known.
#![no_std]
#![forbid(unsafe_code)]

mod call;
mod check;
mod conform;
mod convert;
mod fold;
mod infer;
mod init;
mod ops;
mod query;
mod show;
mod stmt;
pub mod tree;
pub mod world;

pub use check::Fx;
pub use tree::*;
pub use world::*;
