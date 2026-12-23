//! DXIL: the binary that Direct3D 12 takes, and its text form.
//!
//! DXIL is LLVM 3.7 bitcode in a container. Everything here is written for the part of LLVM that DXIL allows.

mod bits;
pub mod container;
mod debug;
mod hash;
pub mod ir;
mod print;
mod read;
mod table;
mod write;

pub use print::print;
pub use read::{Fault, read};
pub use write::write;
