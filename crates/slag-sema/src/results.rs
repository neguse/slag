//! What a function says about its result: `[NoDiscard]`, which forbids to drop it, and `__return_val`, which names it before the function ends.

use crate::check::Fx;
use crate::tree::*;
use crate::world::*;
use slag_base::{Diag, List, Name, Span, text};
use slag_ir::{Sym, Term, TermId};
use slag_syntax::ModKind;

impl World {
    /// Reports `[NoDiscard]` at a function without a result.
    pub(crate) fn check_no_discard(&mut self, s: Sym) -> Res<()> {
        let d = self.syms[s];
        let ast = self.ast_of(s);
        let name = self.attrs.no_discard;
        let mut mods = ast.mods(d.decl).iter();
        let is_said = mods.any(|m| m.kind == ModKind::Attribute && m.name == name);
        if !is_said || !matches!(d.kind, Kind::Func | Kind::Ctor) && !d.kind.is_accessor() {
            return Ok(());
        }
        let sig = self.sig(s)?;
        // Nobody can drop the result of a constructor, because its call makes a value and nothing else.
        if d.kind != Kind::Ctor && self.sig_table[sig].result == TermId::VOID {
            let what = text!(
                "'{}' has no result that a caller could drop",
                self.sym_name(s)
            );
            // Upstream overlooks that no `set` has one.
            let d = match d.kind {
                Kind::Set => Diag::warning(30069, d.span, what),
                _ => Diag::error(30069, d.span, what),
            };
            self.diags.push(d.help("remove '[NoDiscard]'"));
        }
        Ok(())
    }
}

impl Fx<'_> {
    /// Reports calls whose result nobody uses, although the function says that somebody has to.
    ///
    /// The value of the node is dropped. Some nodes only pass on the value of others, so these are dropped with it.
    pub(crate) fn check_dropped(&mut self, n: NodeId) {
        let mut dropped = List::new();
        dropped.push(n);
        while let Some(n) = dropped.pop() {
            self.w.meter.work(1);
            match self.t.nodes[n].kind {
                NodeKind::Comma(a, b) => {
                    dropped.push(b);
                    dropped.push(a);
                }
                NodeKind::Select { yes, no, .. } => {
                    dropped.push(no);
                    dropped.push(yes);
                }
                // The left side decides whether the right one is computed.
                NodeKind::And(_, b) | NodeKind::Or(_, b) => dropped.push(b),
                // Upstream asks nothing of calls for a value of an interface.
                NodeKind::Call { func, .. } if !self.w.terms.has_opened(func) => {
                    self.check_dropped_call(func, n);
                }
                _ => {}
            }
        }
    }
    fn check_dropped_call(&mut self, func: TermId, n: NodeId) {
        let (Term::Ref { sym, .. } | Term::Proj { req: sym, .. }) = self.w.terms.get(func) else {
            return;
        };
        // An error has been reported at a function that has nothing to drop.
        let is_wrong = self.w.kind(sym) == Kind::Ctor
            || !self.w.has_attr(sym, self.w.attrs.no_discard)
            || self
                .w
                .sig(sym)
                .is_ok_and(|s| self.w.sig_table[s].result == TermId::VOID);
        if is_wrong {
            return;
        }
        let name = text!("{}", self.w.sym_name(sym));
        let d = Diag::error(
            30059,
            self.span(n),
            text!(
                "the result of '{name}' is dropped, but the function says that it has to be used"
            ),
        );
        self.report(
            d.token(self.w.sources.word_at(self.t.nodes[n].at)).help(
                "use the value, or write '(void)' before the call to say that nobody needs it",
            ),
        );
    }

    /// `__return_val`, the place of the result. Only a value that cannot be copied has one, because it is made where the caller wants it.
    pub(crate) fn result_place(&mut self, span: Span) -> Res<NodeId> {
        if !self.lambdas.is_empty() {
            return Ok(self.unsupported(
                span,
                "'__return_val' inside of a lambda",
                "keep the result in a variable of the function, and use that in the lambda",
            ));
        }
        let is_ctor = self.w.kind(self.scope) == Kind::Ctor;
        let ty = match self.w.owner(self.scope) {
            Some(owner) if is_ctor => self.w.this_type(owner)?,
            _ => self.result,
        };
        let head = self.w.head(ty).map(|(s, _)| s);
        if !head.is_some_and(|s| self.w.has_attr(s, self.w.attrs.unique)) {
            if !ty.is_error() {
                let d = Diag::error(
                    38104,
                    span,
                    "'__return_val' only exists in functions whose result cannot be copied",
                );
                self.report(d.help(
                    "return the value, or mark the struct of the result with '[__NonCopyableType]'",
                ));
            }
            return Ok(self.error_node(span));
        }
        if is_ctor {
            return self.this_node(span);
        }
        // `return` reads the result before what is deferred runs, so a change there would be lost.
        if self.in_defer {
            return Ok(self.unsupported(
                span,
                "'__return_val' inside of 'defer'",
                "change the result before the 'return'",
            ));
        }
        let l = match self.own_result {
            Some(l) => l,
            None => {
                let l = self.declare_local(Name::NONE, ty, span, Place::Var, None);
                // No name in the source means it, and another name may be looked up right now.
                self.names.pop();
                self.own_result = Some(l);
                l
            }
        };
        Ok(self.local_node(l, span))
    }
    /// The body of a function together with the place of its result, which is what the function gives when it ends without `return`.
    pub(crate) fn with_result(&mut self, body: StepId, span: Span) -> StepId {
        let Some(local) = self.own_result else {
            return body;
        };
        let value = self.local_node(local, span);
        let var = self.step(Step::Var { local, init: None });
        let end = self.step(Step::Return(Some(value)));
        self.sequence(&[var, body, end])
    }
}
