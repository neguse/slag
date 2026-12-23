//! Errors that leave a function early: `throw`, `try` and `catch`.
//!
//! The type of an error decides where it goes, and no conversion happens on the way.
//! So for every `throw` and `try` it is known here which handler gets the error.

use crate::check::{Catches, Fx};
use crate::convert::Site;
use crate::tree::*;
use crate::world::*;
use slag_base::{Diag, Span, Text, text};
use slag_ir::{Sym, Term, TermId};
use slag_syntax::{DeclId, Expr, ExprId, StmtId, UnaryOp};

/// Which handler around takes an error.
enum Way {
    To(JumpId),
    /// A `defer` lies between the error and its handler.
    Blocked,
    /// No handler takes it, so it is up to the function.
    Out,
}

impl World {
    /// What a function returns after lowering, when an error can take the place of its result.
    pub fn returned(&mut self, result: TermId, throws: TermId) -> TermId {
        if throws == TermId::VOID {
            return result;
        }
        let r = self.library_type("result", |k| k.result);
        self.terms.reference(r, &[result, throws])
    }
}

impl Fx<'_> {
    fn way_of(&mut self, error: TermId) -> Res<Way> {
        for i in (0..self.jumps.len()).rev() {
            let j = self.jumps[i];
            let takes = match j.catches {
                Catches::Nothing => false,
                Catches::Everything => true,
                Catches::Type(t) => t.is_error() || self.w.equal(self.cx, t, error)?,
            };
            if takes {
                return Ok(if j.blocked {
                    Way::Blocked
                } else {
                    Way::To(j.id)
                });
            }
        }
        Ok(Way::Out)
    }
    /// How to make room for an error that nothing takes.
    fn how_to_take(&self, error: TermId) -> Text {
        let t = self.show(error);
        let mut how = text!("put it into 'do {{ ... }} catch (e : {t}) {{ ... }}'");
        // A lambda has no place for such a word.
        if self.lambdas.is_empty() {
            how.push_str(&text!(", or declare the function with 'throws {t}'"));
        }
        how
    }
    /// Checks something of which only the result is looked at. The same code is checked again when it is used.
    pub(crate) fn aside<T>(&mut self, check: impl FnOnce(&mut Self) -> Res<T>) -> Res<T> {
        let quiet = core::mem::replace(&mut self.quiet, true);
        let uncovered = self.uncovered.len();
        let r = check(self);
        self.uncovered.truncate(uncovered);
        self.quiet = quiet;
        r
    }

    pub(crate) fn throw(&mut self, e: ExprId, span: Span) -> Res<StepId> {
        let value = self.value(e)?;
        if self.is_error(value) {
            return Ok(self.nothing());
        }
        let error = self.natural_type(value)?;
        let value = self.convert(value, error, Site::Implicit)?;
        let to = match self.way_of(error)? {
            Way::To(id) => Some(id),
            Way::Blocked => {
                self.error_leaves_defer(span);
                return Ok(self.nothing());
            }
            Way::Out if self.throws == TermId::VOID => {
                let how = self.how_to_take(error);
                let what =
                    "nothing catches this error, and the function does not say that it throws";
                self.report(Diag::error(30115, span, what).help(how));
                return Ok(self.nothing());
            }
            Way::Out => {
                let fits = self.throws.is_error() || self.w.equal(self.cx, self.throws, error)?;
                if !fits {
                    let (t, own) = (self.show(error), self.show(self.throws));
                    let what =
                        text!("this is an error of type '{t}', but the function throws '{own}'");
                    self.report(
                        Diag::error(30116, self.span(value), what)
                            .help(text!("throw a value of exactly the type '{own}', because errors are not converted")),
                    );
                }
                if self.in_defer {
                    self.error_leaves_defer(span);
                }
                if !fits || self.in_defer {
                    return Ok(self.nothing());
                }
                None
            }
        };
        Ok(self.step(Step::Throw { value, to }))
    }
    fn error_leaves_defer(&mut self, span: Span) {
        self.report(
            Diag::error(30113, span, "this error would leave a 'defer'")
                .help("catch it with 'do' and 'catch' inside of the 'defer'"),
        );
    }

    /// `do body catch (param) handler`
    pub(crate) fn catch(
        &mut self,
        body: StmtId,
        param: Option<DeclId>,
        handler: StmtId,
    ) -> Res<StepId> {
        let param = param.map(|d| self.ast.decls[d]);
        let error = match param.and_then(|d| d.ty) {
            Some(t) => self.value_type(t)?,
            None => TermId::ERROR,
        };
        let catches = match param {
            Some(_) => Catches::Type(error),
            None => Catches::Everything,
        };
        let id = self.push_jump(slag_base::Name::NONE, false, false);
        if let Some(j) = self.jumps.last_mut() {
            j.catches = catches;
        }
        let body = self.scoped(body)?;
        self.jumps.pop();
        let names = self.names.len();
        let param =
            param.map(|d| self.declare_local(d.name, error, d.name_span, Place::Fixed, None));
        let handler = self.scoped(handler)?;
        self.names.truncate(names);
        Ok(self.step(Step::Catch {
            id,
            param,
            body,
            handler,
        }))
    }

    /// `try f()`
    pub(crate) fn try_call(&mut self, e: ExprId, span: Span) -> Res<NodeId> {
        let call = self.expr(e)?;
        if self.is_error(call) {
            return Ok(self.error_node(span));
        }
        let found = match self.ast.exprs[e] {
            Expr::Paren(_) => None,
            _ => self.uncovered.iter().position(|(n, _)| *n == call),
        };
        let Some(at) = found else {
            self.nothing_to_try(e, call, span);
            // What is around it is checked as if there were no `try`.
            let n = self.t.nodes[call];
            return Ok(self.placed(n.kind, n.ty, span, n.place));
        };
        let (_, throws) = self.uncovered.remove(at);
        let ty = self.ty(call);
        if throws.is_error() {
            return Ok(self.error_node(span));
        }
        let to = match self.way_of(throws)? {
            Way::To(id) => Some(id),
            Way::Out if self.throws == TermId::VOID => {
                let (t, how) = (self.show(throws), self.how_to_take(throws));
                let what = text!(
                    "nothing catches an error of type '{t}' from this call, and the code around does not say that it throws"
                );
                self.report(Diag::error(30093, span, what).help(how));
                return Ok(self.error_node(span));
            }
            Way::Blocked | Way::Out if self.in_defer => {
                self.report(
                    Diag::error(30114, span, "an error of this call would leave a 'defer'")
                        .help("catch it with 'do' and 'catch' inside of the 'defer'"),
                );
                return Ok(self.error_node(span));
            }
            _ if self.throws.is_error() => return Ok(self.error_node(span)),
            _ if self.w.equal(self.cx, self.throws, throws)? => None,
            _ => {
                let (name, own) = (self.name_of_call(call), self.show(self.throws));
                let t = self.show(throws);
                let what = text!("'{name}' throws '{t}', but the function around throws '{own}'");
                self.report(
                    Diag::error(30095, span, what)
                        .help(text!("catch the error with 'catch (e : {t})'")),
                );
                return Ok(self.error_node(span));
            }
        };
        Ok(self.tried(call, throws, to, ty, span))
    }
    /// The `try` for a call in a function that was made for a requirement. An error when the call throws something that the requirement does not.
    pub(crate) fn pass_on(&mut self, call: NodeId) -> Res<NodeId> {
        let Some((_, throws)) = self.uncovered.pop() else {
            return Ok(call);
        };
        let (ty, span) = (self.ty(call), self.span(call));
        if !self.w.equal(self.cx, self.throws, throws)? {
            return Ok(self.error_node(span));
        }
        let to = None;
        Ok(self.tried(call, throws, to, ty, span))
    }
    fn tried(
        &mut self,
        call: NodeId,
        throws: TermId,
        to: Option<JumpId>,
        ty: TermId,
        span: Span,
    ) -> NodeId {
        let kind = match self.t.nodes[call].kind {
            // The value that a static method was found through comes first, and only the call can throw.
            NodeKind::Comma(before, call) => {
                let call = self.node(NodeKind::Try { call, throws, to }, ty, span);
                NodeKind::Comma(before, call)
            }
            _ => NodeKind::Try { call, throws, to },
        };
        self.node(kind, ty, span)
    }
    /// Reports a `try` before something that is no call or that cannot throw.
    fn nothing_to_try(&mut self, e: ExprId, value: NodeId, span: Span) {
        let is_call = match self.ast.exprs[e] {
            Expr::Call { .. } | Expr::Cast { .. } => true,
            Expr::Unary { op, .. } => matches!(
                op,
                UnaryOp::PreInc | UnaryOp::PreDec | UnaryOp::PostInc | UnaryOp::PostDec
            ),
            Expr::Index { .. } => matches!(self.t.nodes[value].kind, NodeKind::Access { .. }),
            _ => false,
        };
        if is_call {
            let name = self.name_of_call(value);
            let what = text!("'{name}' cannot throw, so there is nothing to 'try'");
            self.report(Diag::error(30091, span, what).help("remove 'try'"));
            return;
        }
        // The call may stand right before a member or inside of parentheses. One message is enough for it.
        let mut inner = value;
        while let NodeKind::Field { base, .. }
        | NodeKind::Swizzle { base, .. }
        | NodeKind::Retype(base) = self.t.nodes[inner].kind
        {
            inner = base;
        }
        self.uncovered.retain(|(n, _)| *n != inner);
        self.report(
            Diag::error(30090, span, "'try' needs a call right behind it")
                .help("write it before the call that can throw, as in 'try f()'"),
        );
    }
    fn name_of_call(&self, n: NodeId) -> Text {
        let n = match self.t.nodes[n].kind {
            NodeKind::Comma(_, call) => call,
            _ => n,
        };
        let func = match self.t.nodes[n].kind {
            NodeKind::Call { func, .. } | NodeKind::Access { member: func, .. } => func,
            _ => return self.show(self.ty(n)),
        };
        let sym = match self.w.terms.get(func) {
            Term::Ref { sym, .. } => sym,
            Term::Proj { req, .. } => req,
            _ => Sym::NONE,
        };
        match self.w.kind(sym) {
            Kind::Ctor => self.show(self.ty(n)),
            Kind::Subscript => Text::from("operator[]"),
            _ => text!("{}", self.w.sym_name(sym)),
        }
    }
    /// Reports the calls whose errors nobody has thought of. Only after everything around a call has been read, it is known whether a `try` belongs to it.
    pub(crate) fn report_uncovered(&mut self) {
        for (call, throws) in core::mem::take(&mut self.uncovered) {
            let (name, t) = (self.name_of_call(call), self.show(throws));
            let span = self.span(call);
            self.report(
                Diag::error(
                    30094,
                    span,
                    text!("'{name}' can throw an error of type '{t}', which needs a 'try'"),
                )
                .help("write 'try' before the call"),
            );
        }
    }
}
