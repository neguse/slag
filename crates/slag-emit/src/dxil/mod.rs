//! DXIL: the binary that Direct3D 12 takes, and its text form.
//!
//! DXIL is LLVM 3.7 bitcode in a container. Everything here is written for the part of LLVM that DXIL allows.

mod ahead;
mod algebra;
mod arith;
mod bits;
mod buffer;
mod build;
mod check;
mod compose;
pub mod container;
mod debug;
mod depend;
mod emit;
mod exports;
mod flags;
mod flow;
mod hash;
mod hits;
mod io;
pub mod ir;
mod library;
mod limits;
mod linalg;
mod linked;
mod matrix;
mod memory;
mod mesh;
mod module;
mod nodes;
mod ops;
mod parts;
mod primitives;
mod print;
mod rays;
mod read;
mod resource;
mod runtime;
mod signature;
mod source;
mod table;
mod texture;
mod threads;
mod tidy;
mod write;

pub(crate) use ahead::look_ahead;
pub use emit::{NEWEST, Options, Program, emit};
pub use print::print;
pub use read::{Fault, read};
pub use write::write;
