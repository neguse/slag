//! Reports functions of which nobody knows which ones they are.
//!
//! The generic arguments of a call name the functions that it passes, and `void` stands there for a value that could be any function.

use crate::Expansion;
use crate::func::{Copying, Replace};
use slag_base::{Diag, Span};
use slag_ir::*;
use slag_sema::{Res, World};

impl Expansion {
    fn unknown_function(&mut self, w: &mut World, at: Span) {
        self.has_unknown_function = true;
        w.diags.push(
            Diag::error(
                55216,
                at,
                "which function this is would only be known at run time",
            )
            .help("name the function where it is given to the one that calls it"),
        );
    }
    /// Reports the parameters of a function that get such a value.
    pub(crate) fn check_functions(&mut self, w: &mut World, sym: Sym, args: ListId) -> Res<()> {
        // It comes from a variable outside of all functions, which has been reported.
        if self.has_unknown_function {
            return Ok(());
        }
        if !w.has_function_type(sym) {
            return Ok(());
        }
        let g = w.generics(sym)?;
        let sig = w.sig(sym)?;
        // The places that come from the code around do not count.
        // For a lambda in the default of a parameter, they include the one that this lambda is going to fill.
        let given = w.terms.list(args);
        let unknown = w.sig_table[sig]
            .params
            .iter()
            .find(|p| {
                w.function_of_param(g, p)
                    .is_some_and(|k| given.get(k as usize) == Some(&TermId::VOID))
            })
            .map(|p| p.span);
        if let Some(at) = unknown {
            self.unknown_function(w, at);
        }
        Ok(())
    }
    /// Reports a variable outside of all functions that holds functions.
    pub(crate) fn check_global(&mut self, w: &mut World, ty: TermId, at: Span) {
        let mut t = ty;
        while let Some((elem, _)) = w.as_array(t) {
            t = elem;
        }
        if w.is_function(t) {
            self.unknown_function(w, at);
        }
    }
}

impl Replace<'_> {
    /// Reports a choice between functions.
    pub(crate) fn check_choice(&mut self, c: &Copying<'_>, id: InstId) {
        let i = c.src.insts[id];
        if i.op == Op::Select && self.w.is_function(c.src.values[i.results.at(0)]) {
            self.x.unknown_function(self.w, Span::at(i.loc, 1));
            // The function that gets the value is another place to look at.
            self.x.has_unknown_function = false;
        }
    }
}
