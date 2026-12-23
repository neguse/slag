//! From checked trees to the program that a request asks for.
//!
//! [`lower_function`] turns one function into generic IR, which happens once however often the function is used.
//! Expansion then follows the calls from the entry points and makes a copy for each set of generic arguments.
#![no_std]
#![forbid(unsafe_code)]

mod body;

pub use body::{GenericFunc, GenericParam, lower_function};
