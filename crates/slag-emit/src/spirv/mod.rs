//! SPIR-V: the binary that Vulkan takes, and its text form.

mod arith;
mod asm;
mod block;
mod buffer;
mod coop;
mod debug;
mod dis;
mod emit;
mod fit;
mod func;
mod handed;
mod heap;
mod hits;
mod late;
mod matrix;
mod memory;
mod module;
mod names;
mod rays;
mod read;
mod rules;
mod separate;
mod shapes;
mod special;
mod stage;
mod system;
mod texture;
mod types;
mod wave;

pub use asm::assemble;
pub use debug::Debug;
pub use dis::{TextOptions, disassemble};
pub use emit::{Options, emit};
pub(crate) use handed::Handed;
pub use heap::{HeapStride, HeapStrides};
pub(crate) use rules::{AGAINST_VULKAN, ELSEWHERE, MISFIT, OWN_MEMORY, OWN_MEMORY_HELP};
pub use separate::separate;
pub(crate) use shapes::wrong_call;

/// The first word of a module.
const MAGIC: u32 = 0x0723_0203;
/// Words before the first instruction.
const HEADER: usize = 5;
