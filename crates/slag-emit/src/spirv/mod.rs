//! SPIR-V: the binary that Vulkan takes, and its text form.

mod asm;
mod dis;
mod grammar;
mod names;
mod read;

pub use asm::assemble;
pub use dis::{TextOptions, disassemble};

/// The first word of a module.
const MAGIC: u32 = 0x0723_0203;
/// Words before the first instruction.
const HEADER: usize = 5;
