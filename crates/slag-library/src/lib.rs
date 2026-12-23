//! The source of the core library, which every program can use without importing it.
//!
//! It is written in the language itself. Two attributes connect it with the compiler:
//! `[__magic("vector")]` marks the declaration that the compiler means when it speaks of a vector, and
//! `[__op("add")]` marks a function that stands for one instruction.
//! Everything else is an ordinary declaration, so a new function needs no change to the compiler.
#![no_std]
#![forbid(unsafe_code)]

/// One file of the library.
#[derive(Clone, Copy, Debug)]
pub struct File {
    pub name: &'static str,
    pub text: &'static str,
}

macro_rules! files {
    ($($name:literal),* $(,)?) => {
        &[$(File { name: $name, text: include_str!(concat!("../slang/", $name)) }),*]
    };
}

/// The files that make up the module `core`. Each is read on its own, so macros of one do not reach another.
pub const CORE: &[File] = files![
    "core.slang",
    "math.slang",
    "buffer.slang",
    "texture.slang",
    "wave.slang",
];
