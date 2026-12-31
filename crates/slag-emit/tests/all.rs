//! The tests of this crate in one program, because each file as a program of its own takes long to link.

mod common;
mod compare;
mod dxil_run;

mod details;
mod dxil_bitcode;
mod dxil_random;
mod gpu_random;
mod ops;
mod promises;
mod spirv_emit;
mod spirv_text;
mod texts;
mod textures;
