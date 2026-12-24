//! What the attributes of a function that starts groups of threads ask of it.

use crate::diff::Role;
use crate::threads::ThreadCount;
use crate::world::*;
use slag_base::{Diag, Span, text};
use slag_ir::{Fours, Sym, TermId};
use slag_syntax::{Ast, DeclId, DeclKind};

/// A word that says which threads of a group are compared for derivatives.
struct Division {
    fours: Fours,
    place: Span,
    /// The declaration of GLSL that has the word, by its end.
    around: Option<Span>,
}

impl World {
    /// Reports groups that cannot be divided as the attributes say.
    ///
    /// Sizes that only the host knows are left to the passes for the target, and so are shaders whose size stands in a `layout`.
    pub(crate) fn check_group(&mut self, s: Sym, ast: &Ast, d: DeclId) -> Res<()> {
        let Some(m) = ast.attr(d, self.attrs.numthreads) else {
            return Ok(());
        };
        let find = |w: &World, name, word, fours| {
            if let Some(m) = ast.attr(d, name) {
                let place = w.mark_span(m);
                return Some(Division {
                    fours,
                    place,
                    around: None,
                });
            }
            let (o, m) = w.stage_words(s, |_, m| w.name(m.name) == word)?;
            Some(Division {
                fours,
                place: m.span,
                around: Some(w.decl(o).name_span),
            })
        };
        let a = self.attrs;
        let quads = find(
            self,
            a.slope_quads,
            "derivative_group_quadsNV",
            Fours::Quads,
        );
        let rows = find(self, a.slope_rows, "derivative_group_linearNV", Fours::Rows);
        let at = self.syms[s].span;
        if let (Some(q), Some(r)) = (&quads, &rows) {
            self.diags.push(
                Diag::error(
                    31212,
                    at,
                    "a thread group cannot be divided for derivatives in two ways",
                )
                .label(q.place, "this compares the threads of quads")
                .label(r.place, "this compares four threads in a row")
                .help("remove one of the two"),
            );
            return Ok(());
        }
        let Some(by) = quads.or(rows) else {
            return Ok(());
        };
        let mut threads = [None; 3];
        for (n, &e) in threads.iter_mut().zip(ast.args(m.args)) {
            if let ThreadCount::Value(v) = self.thread_count(s, e)? {
                *n = self.terms.as_int(v).and_then(|n| u32::try_from(n).ok());
            }
        }
        if let Some(d) = by.fours.misfit(threads, at) {
            let d = d.label(by.place, "this divides the group");
            self.diags.push(match by.around {
                Some(end) => d.token(end),
                None => d,
            });
        }
        Ok(())
    }
    /// Reports what a function cannot have that a host starts on CUDA.
    pub(crate) fn check_kernel(&mut self, s: Sym, ast: &Ast, d: DeclId) -> Res<()> {
        let is_kernel = ast.attr(d, self.attrs.cuda_kernel).is_some();
        if !is_kernel || ast.decls[d].kind != DeclKind::Func {
            return Ok(());
        }
        let (cx, sig) = (self.generics(s)?, self.sig(s)?);
        let result = self.sig_table[sig].result;
        if result != TermId::VOID && !result.is_error() {
            let (at, name, t) = (
                self.syms[s].span,
                text!("{}", self.sym_name(s)),
                self.show_there(cx, result),
            );
            let what =
                text!("the host starts '{name}' and gets nothing back, so it cannot return '{t}'");
            let help = "return 'void', and write the result to a buffer or a 'TensorView'";
            self.diags.push(Diag::error(31213, at, what).help(help));
        }
        if !self.is_differentiable(s)? {
            return Ok(());
        }
        for p in self.sig_table[sig].params.clone() {
            if !matches!(self.role(cx, p.ty, p.no_diff)?, Role::Value { .. }) {
                continue;
            }
            let name = text!("{}", self.name(p.name));
            let what = text!(
                "the host gives '{name}' to this differentiable kernel, and there is no place for its derivative"
            );
            let help =
                text!("write 'no_diff' before '{name}', or pass the data in a 'DiffTensorView'");
            self.diags.push(Diag::error(31214, p.span, what).help(help));
        }
        Ok(())
    }
}
