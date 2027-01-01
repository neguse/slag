//! How many threads a group of an entry point has.

use crate::check::Fx;
use crate::tree::{NodeId, NodeKind};
use crate::world::*;
use slag_base::{Diag, Severity, Span, text};
use slag_ir::{Scalar, Sym, Term, TermId};
use slag_syntax::{Ast, DeclId, ExprId, ModKind};

/// The number of threads in one direction of a group.
///
/// Targets have 32 bits without a sign for it, and so does a value beyond them, as in upstream.
#[derive(Clone, Copy, Debug)]
pub enum ThreadCount {
    Value(TermId),
    /// The host decides with this specialization constant.
    Constant(TermId),
    /// The same for a constant that only the host knows, by its number.
    Number(u32),
}

/// What the source says about the number of threads in one direction.
#[derive(Clone, Copy, Debug)]
pub struct Threads {
    pub count: ThreadCount,
    /// The place of the number.
    pub number: Span,
    /// The attribute that has the number.
    /// In GLSL that is the number itself.
    pub by: Span,
}

/// Reports a number of threads that is not positive. The attribute is the place, and the number is shown.
pub fn wrong_thread_count(attribute: Span, number: Span, n: i64) -> Diag {
    too_few(attribute, number, n).help(SIZE)
}
const SIZE: &str =
    "write how many threads run together in each direction, such as [numthreads(8, 8, 1)]";
fn too_few(at: Span, number: Span, n: i64) -> Diag {
    let what = text!("a thread group cannot have {n} threads in one direction");
    Diag::error(31102, at, what).label(number, "this has to be 1 or more")
}

/// What is wrong with a number of threads on its own.
fn misfit(at: Span, number: Span, n: i64) -> Option<Diag> {
    if n < 1 {
        return Some(too_few(at, number, n));
    }
    // An entry point without threads is reported when somebody asks for it.
    (n > i64::from(u32::MAX)).then(|| beyond_32_bits(number, n, i64::from(n as u32)))
}
/// Says that only the lower 32 bits of a number count.
pub(crate) fn beyond_32_bits(number: Span, n: i64, rest: i64) -> Diag {
    let what = text!("{n} does not fit into 32 bits, so this is {rest} here");
    Diag::warning(40016, number, what)
}

impl Fx<'_> {
    /// The value of a constant integer in the type that it has where it stands.
    ///
    /// Who converts it to `int` first takes `3000000000` for a negative number.
    pub(crate) fn constant_as_written(&mut self, n: NodeId) -> Res<TermId> {
        let own = self.t.nodes[n].ty.as_scalar().filter(|s| s.is_int());
        self.constant_of(n, TermId::scalar(own.unwrap_or(Scalar::I32)))
    }
}

impl World {
    /// What an argument of `[numthreads(...)]` says. `s` is the function.
    ///
    /// A specialization constant has to stand there alone, because targets take only its number and no calculation.
    pub(crate) fn thread_count(&mut self, s: Sym, e: ExprId) -> Res<ThreadCount> {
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
            Ok(ThreadCount::Value(fx.constant_as_written(n)?))
        })
    }
    /// How many threads a group of a function has in one direction, from `[numthreads(...)]` or the words of GLSL beside the function.
    pub fn threads_along(&mut self, s: Sym, axis: usize) -> Res<Option<Threads>> {
        let ast = self.ast_of(s);
        let Some(m) = ast.attr(self.syms[s].decl, self.attrs.numthreads) else {
            return Ok(self.local_size(s, axis)?.map(|(count, e, around)| {
                let number = self.ast_of(around).expr_spans[e];
                Threads {
                    count,
                    number,
                    by: number,
                }
            }));
        };
        let Some(&e) = ast.args(m.args).get(axis) else {
            return Ok(None);
        };
        Ok(Some(Threads {
            count: self.thread_count(s, e)?,
            number: ast.expr_spans[e],
            by: self.sources.first_word(m.span),
        }))
    }
    /// Looks at the size of the groups in which a function runs, as far as it is known without a program.
    pub(crate) fn check_threads(&mut self, s: Sym, ast: &Ast, d: DeclId) -> Res<()> {
        let Some(m) = ast.attr(d, self.attrs.numthreads) else {
            return Ok(());
        };
        for &e in ast.args(m.args).iter().take(3) {
            let at = self.sources.first_word(m.span);
            if let ThreadCount::Value(v) = self.thread_count(s, e)?
                && let Some(n) = self.terms.as_int(v)
                && let Some(d) = misfit(at, ast.expr_spans[e], n)
            {
                let is_error = d.severity == Severity::Error;
                self.diags.push(d.help(SIZE));
                if is_error {
                    break;
                }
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
                && let Some(n) = self.terms.as_int(v)
                && let Some(d) = misfit(at, ast.expr_spans[e], n)
            {
                self.diags
                    .push(d.help("write a number from 1 on, such as 'local_size_x = 8'"));
            }
        }
        Ok(())
    }
}
