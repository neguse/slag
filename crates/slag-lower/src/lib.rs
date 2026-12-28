//! From checked trees to generic IR.
//!
//! [`Bodies::get`] turns one function into instructions, which happens once however often the function is used and for whatever arguments.
#![no_std]
#![forbid(unsafe_code)]
#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

mod assigned;
mod body;
mod demand;
mod elements;
pub mod flow;
pub mod known;
mod lost;
mod native;
mod precise;
mod references;
mod uniform;
mod unset;

use body::lower_function;
pub use body::{BORROWED, GenericFunc, GenericParam, STRICT, callee_of, passes};

pub use uniform::check_uniformity;

pub use native::{Written, add_text, written};

use lost::Write;
use slag_base::{Holder, List, Map, Name, Range, Set, Shared};
use slag_ir::{Op, Sym};
use slag_sema::{ModuleId, Res, World};
use unset::Globals;

/// Whether a message is about a mistake that leaves a hole in a function. An index outside of its array leaves everything in place.
pub fn leaves_hole(d: &slag_base::Diag) -> bool {
    d.severity == slag_base::Severity::Error && d.code != slag_base::Code::upstream(30029)
}

/// The warnings about the ways through a function.
///
/// They are worth nothing while the program has errors, because a wrong statement is missing on its way.
pub const WARNINGS_ABOUT_WAYS: [u32; 9] = [
    41000, 41010, 41015, 41016, 41017, 41018, 41020, 41021, 41035,
];

/// The generic forms of functions.
///
/// Every function is lowered once, whoever asks for it first, so the mistakes in its body are reported once.
#[derive(Clone, Default, Debug)]
pub struct Bodies {
    known: Map<Sym, Option<Shared<GenericFunc>>>,
    globals: Globals,
    /// The shader parameters that some function changes.
    assigned: Set<Sym>,
    /// What [`Bodies::check_writes`] still has to judge, with the function that does it.
    writes: List<(Sym, Write)>,
    /// Every variable of the program is a `var` with [`slag_ir::flags::SHOWN`], for outputs that describe variables.
    shows_variables: bool,
}

impl Bodies {
    pub fn bytes(&self) -> usize {
        let Bodies {
            known,
            globals,
            assigned,
            writes,
            shows_variables: _,
        } = self;
        let funcs = known
            .values()
            .flatten()
            .map(|f| f.bytes(GenericFunc::bytes));
        let tables = known.bytes() + globals.bytes() + assigned.bytes() + writes.bytes();
        funcs.sum::<usize>() + tables
    }
    pub fn new(shows_variables: bool) -> Bodies {
        Bodies {
            shows_variables,
            ..Bodies::default()
        }
    }
    /// `None` for a function without a body, and for one with mistakes in it.
    pub fn get(&mut self, w: &mut World, s: Sym) -> Res<Option<Shared<GenericFunc>>> {
        if let Some(f) = self.known.get(&s) {
            return Ok(f.clone());
        }
        // Nobody looks for the variables of the library.
        let shows = self.shows_variables && !w.has(s, slag_sema::flag::LIBRARY);
        let f = w
            .fact(|w| lower_function(w, s, shows, &mut self.globals, &mut self.writes))?
            .map(Shared::new);
        if let Some(f) = &f {
            assigned::find(w, f, &mut self.assigned)?;
        }
        self.known.insert(s, f.clone());
        if w.meter.is_due() {
            let [sources, world] = w.held();
            let now = [(Holder::Bodies, self.bytes()), sources, world];
            w.meter.hold(&now);
        }
        w.meter.check()?;
        Ok(f)
    }
    /// How many things were found so far that more than the function itself has to know: parameters of the shader that it changes, and writes that a later module can turn into a mistake.
    pub fn told_others(&self) -> usize {
        self.assigned.len() + self.writes.len()
    }
    /// Whether some function changes this parameter of the shader, so that each run needs a copy of its own.
    ///
    /// All functions of the program that can do so have to be lowered before.
    pub fn is_assigned(&self, s: Sym) -> bool {
        self.assigned.contains(&s)
    }
    /// The same as [`Bodies::get`], but every place that a call borrows is copied into a variable.
    ///
    /// Whoever only asks what a function calculates has fewer forms to know then.
    pub fn copying(&mut self, w: &mut World, s: Sym) -> Res<Option<Shared<GenericFunc>>> {
        let Some(f) = self.get(w, s)? else {
            return Ok(None);
        };
        let is_borrowed = |i: &slag_ir::Inst| i.op == Op::PtrCast && i.data == BORROWED;
        if !f.body.insts.iter().any(|(_, i)| is_borrowed(i)) {
            return Ok(Some(f));
        }
        let mut f = GenericFunc::clone(&f);
        for (_, i) in f.body.insts.iter_mut() {
            if is_borrowed(i) {
                (i.op, i.data, i.args) = (Op::Var, Name::NONE.0, Range::EMPTY);
            }
        }
        Ok(Some(Shared::new(f)))
    }
    /// Reports the variables of a module that its functions read and never set.
    ///
    /// All of these functions have to be lowered before.
    pub fn check_globals(&self, w: &mut World, m: ModuleId) -> Res<()> {
        self.globals.check(w, m)
    }
}
