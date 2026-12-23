//! From checked trees to generic IR.
//!
//! [`lower_function`] turns one function into instructions, which happens once however often the function is used and for whatever arguments.
#![no_std]
#![forbid(unsafe_code)]

mod body;
mod precise;
mod references;

pub use body::{BORROWED, GenericFunc, GenericParam, STRICT, callee_of, lower_function, passes};

use slag_base::{Map, Shared};
use slag_ir::Sym;
use slag_sema::{Res, World};

/// The generic forms of functions.
///
/// Every function is lowered once, whoever asks for it first, so the mistakes in its body are reported once.
#[derive(Clone, Default, Debug)]
pub struct Bodies {
    known: Map<Sym, Option<Shared<GenericFunc>>>,
}

impl Bodies {
    /// `None` for a function without a body, and for one with mistakes in it.
    pub fn get(&mut self, w: &mut World, s: Sym) -> Res<Option<Shared<GenericFunc>>> {
        if let Some(f) = self.known.get(&s) {
            return Ok(f.clone());
        }
        let f = w.fact(|w| lower_function(w, s))?.map(Shared::new);
        self.known.insert(s, f.clone());
        w.meter.cut()?;
        Ok(f)
    }
}
