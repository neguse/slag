//! How many threads a group of an entry point has.

use crate::check::Fx;
use crate::tree::NodeKind;
use crate::world::*;
use slag_base::{Diag, Span, text};
use slag_ir::{Scalar, Sym, Term, TermId};
use slag_syntax::{Ast, DeclId, ExprId, ModKind};

/// The number of threads in one direction of a group.
#[derive(Clone, Copy, Debug)]
pub enum ThreadCount {
    Value(TermId),
    /// The host decides with this specialization constant.
    Constant(TermId),
    /// The same for a constant that only the host knows, by its number.
    Number(u32),
}

/// Reports a number of threads that is not positive. The attribute is the place, and the number is shown.
pub fn wrong_thread_count(attribute: Span, number: Span, n: i64) -> Diag {
    too_few(attribute, number, n).help(
        "write how many threads run together in each direction, such as [numthreads(8, 8, 1)]",
    )
}
fn too_few(at: Span, number: Span, n: i64) -> Diag {
    let what = text!("a thread group cannot have {n} threads in one direction");
    Diag::error(31102, at, what).label(number, "this has to be 1 or more")
}

impl World {
    /// What an argument of `[numthreads(...)]` says. `s` is the function.
    ///
    /// A specialization constant has to stand there alone, because targets take only its number and no calculation.
    pub fn thread_count(&mut self, s: Sym, e: ExprId) -> Res<ThreadCount> {
        self.fact(|w| {
            let mut fx = Fx::for_decl(w, s)?;
            let n = fx.value(e)?;
            let node = fx.t.nodes[n];
            if let NodeKind::Global(t) = node.kind
                && let Term::Ref { sym, .. } = fx.w.terms.get(t)
                && fx.w.is_specialized(sym)
                && fx.w.is_countable(node.ty)
                && node.ty != TermId::scalar(Scalar::Bool)
            {
                return Ok(ThreadCount::Constant(t));
            }
            let v = fx.constant_of(n, TermId::scalar(Scalar::I32))?;
            Ok(ThreadCount::Value(v))
        })
    }
    /// Looks at the size of the groups in which a function runs, as far as it is known without a program.
    pub(crate) fn check_threads(&mut self, s: Sym, ast: &Ast, d: DeclId) -> Res<()> {
        let Some(m) = ast.attr(d, self.attrs.numthreads) else {
            return Ok(());
        };
        for &e in ast.args(m.args) {
            if let ThreadCount::Value(v) = self.thread_count(s, e)?
                && let Some(n) = self.terms.as_int(v).filter(|&n| n < 1)
            {
                let at = self.sources.first_word(m.span);
                self.diags
                    .push(wrong_thread_count(at, ast.expr_spans[e], n));
                break;
            }
        }
        Ok(())
    }
    /// The same for `layout(local_size_x = 8) in;`.
    pub(crate) fn check_layout_threads(&mut self, s: Sym, ast: &Ast, d: DeclId) -> Res<()> {
        for m in ast.mods(d).iter().filter(|m| m.kind == ModKind::Layout) {
            let word = self.name(m.name);
            if !word.starts_with("local_size_") || word.ends_with("_id") {
                continue;
            }
            let at = Span::at(m.span.start, word.len());
            if let Some(&e) = ast.args(m.args).first()
                && let ThreadCount::Value(v) = self.thread_count(s, e)?
                && let Some(n) = self.terms.as_int(v).filter(|&n| n < 1)
            {
                let d = too_few(at, ast.expr_spans[e], n);
                self.diags
                    .push(d.help("write a number from 1 on, such as 'local_size_x = 8'"));
            }
        }
        Ok(())
    }
}
