//! From checked trees to generic IR.
//!
//! [`lower_function`] turns one function into instructions, which happens once however often the function is used and for whatever arguments.
#![no_std]
#![forbid(unsafe_code)]

mod body;

pub use body::{GenericFunc, GenericParam, callee_of, lower_function, passes};
