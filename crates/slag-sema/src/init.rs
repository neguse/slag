//! Initial values: `{ ... }`, and what a variable gets when nothing is written.
//!
//! A list is read like in C: braces inside may be left out, and what is missing becomes the default of its field, or zero.

use crate::check::Fx;
use crate::convert::{EXPLICIT, Site};
use crate::tree::*;
use crate::world::*;
use slag_base::{Diag, List, Range, Span, text};
use slag_ir::{Scalar, Sym, Term, TermId};
use slag_syntax::{Expr, ExprId};

/// How many elements a list may be extended to. A longer array would only consist of zeros written out.
const MAX_FILLED: i64 = 1 << 16;

/// The parts of a type that `{ ... }` fills one after the other.
enum Parts {
    /// The same type a number of times.
    Same(TermId, i64),
    /// The struct that this one inherits from, and the fields with their types.
    Fields(Option<TermId>, List<(Sym, TermId)>),
    /// The type has no parts that a list could fill.
    None,
}

impl Fx<'_> {
    fn parts(&mut self, ty: TermId) -> Res<Parts> {
        if let Some((e, n)) = self.w.as_vector(ty) {
            return Ok(match self.w.terms.as_int(n) {
                Some(n) => Parts::Same(e, n),
                None => Parts::None,
            });
        }
        if let Some([e, r, c, _]) = self.w.as_matrix(ty) {
            let row = self.w.vector(e, c);
            return Ok(match self.w.terms.as_int(r) {
                Some(n) => Parts::Same(row, n),
                None => Parts::None,
            });
        }
        if let Some((e, n)) = self.w.as_array(ty) {
            return Ok(match self.w.terms.as_int(n) {
                Some(n) => Parts::Same(e, n),
                None => Parts::None,
            });
        }
        let Some((sym, args)) = self.w.head(ty) else {
            return Ok(Parts::None);
        };
        // What the library calls a struct may be a buffer or a texture, which has no parts.
        if self.w.kind(sym) != Kind::Struct || self.w.magic.contains_key(&sym) {
            return Ok(Parts::None);
        }
        let base = self.base_struct(ty)?;
        let mut fields = List::new();
        for f in self.w.fields_of(sym) {
            let t = self.w.type_of(f)?;
            fields.push((f, self.w.fill(t, args)?));
        }
        Ok(Parts::Fields(base, fields))
    }

    /// Makes a value of a type from the elements of a list. `None` when this type cannot be made from a list.
    pub(crate) fn fill_from_list(
        &mut self,
        items: Range<RefId>,
        to: TermId,
        span: Span,
    ) -> Res<Option<NodeId>> {
        let args = List::from(self.t.args(items));
        if args.iter().any(|&n| self.is_error(n)) {
            return Ok(Some(self.error_node(span)));
        }
        if let Some((sym, _)) = self.w.head(to)
            && self.w.shape(to).is_none()
            && self.w.as_array(to).is_none()
        {
            let ctors: List<Cand> = self
                .members(to, None, self.w.attrs.ctor)?
                .into_iter()
                .filter(|c| c.proof.is_none() && !self.w.has(c.sym, flag::LIBRARY))
                .collect();
            let library = self.w.has(sym, flag::LIBRARY);
            if !ctors.is_empty() || library && !args.is_empty() {
                return self.list_to_constructor(to, &args, span);
            }
        }
        if args.is_empty() {
            return self.default_value(to, span).map(Some);
        }
        let mut at = 0;
        let made = match self.parts(to)? {
            Parts::None => {
                if let &[n] = &args[..] {
                    let n = self.convert(n, to, Site::Implicit)?;
                    return Ok(Some(n));
                }
                if to.as_scalar().is_none() {
                    let t = self.show(to);
                    self.error(
                        30019,
                        span,
                        text!("a value of type '{t}' cannot be made from a list"),
                    );
                    return Ok(Some(self.error_node(span)));
                }
                at = 1;
                self.convert(args[0], to, Site::Implicit)?
            }
            parts => self.read_parts(to, parts, &args, &mut at, span)?,
        };
        if at < args.len() && !self.is_error(made) {
            let (t, extra) = (self.show(to), self.span(args[at]));
            self.report(
                Diag::error(
                    30523,
                    span,
                    text!(
                        "the list has {} values, but '{t}' takes only {at}",
                        args.len()
                    ),
                )
                .label(extra, "this value is left over"),
            );
            return Ok(Some(self.error_node(span)));
        }
        Ok(Some(made))
    }
    fn list_to_constructor(
        &mut self,
        to: TermId,
        args: &[NodeId],
        span: Span,
    ) -> Res<Option<NodeId>> {
        if args.is_empty() {
            return self.default_value(to, span).map(Some);
        }
        if self.quiet {
            return self.try_construct(to, args, span);
        }
        let cands = self
            .members(to, None, self.w.attrs.ctor)?
            .into_iter()
            .filter(|c| c.proof.is_none())
            .collect::<List<Cand>>();
        if cands.is_empty() {
            let t = self.show(to);
            self.error(
                30019,
                span,
                text!("a value of type '{t}' cannot be made from a list"),
            );
            return Ok(Some(self.error_node(span)));
        }
        self.resolve(cands, args, span, span).map(Some)
    }
    /// Reads the parts of a type from a list whose braces may enclose more than this type.
    fn read_parts(
        &mut self,
        ty: TermId,
        parts: Parts,
        args: &[NodeId],
        at: &mut usize,
        span: Span,
    ) -> Res<NodeId> {
        let mut out = List::new();
        match parts {
            Parts::Same(elem, n) => {
                for i in 0..n {
                    if *at >= args.len() && i >= MAX_FILLED {
                        self.unsupported(span, "a list for an array of this length");
                        return Ok(self.error_node(span));
                    }
                    out.push(self.read_value(elem, args, at, span)?);
                }
            }
            Parts::Fields(base, fields) => {
                if let Some(base) = base {
                    out.push(self.read_value(base, args, at, span)?);
                }
                for (f, t) in fields {
                    out.push(if *at < args.len() {
                        self.read_value(t, args, at, span)?
                    } else {
                        self.field_default(ty, f, t, span)?
                    });
                }
            }
            Parts::None => return Ok(self.error_node(span)),
        }
        if out.iter().any(|&n| self.is_error(n)) {
            return Ok(self.error_node(span));
        }
        let parts = self.refs(&out);
        Ok(self.node(NodeKind::Make(parts), ty, span))
    }
    fn read_value(
        &mut self,
        ty: TermId,
        args: &[NodeId],
        at: &mut usize,
        span: Span,
    ) -> Res<NodeId> {
        let Some(&next) = args.get(*at) else {
            return self.default_value(ty, span);
        };
        let whole = matches!(self.t.nodes[next].kind, NodeKind::List(_))
            || ty.as_scalar().is_some()
            || self.w.is_enum(ty).is_some()
            || self
                .cost_of(next, ty, Site::Implicit)?
                .is_some_and(|c| c < EXPLICIT);
        if !whole {
            let parts = self.parts(ty)?;
            if !matches!(parts, Parts::None) {
                return self.read_parts(ty, parts, args, at, span);
            }
        }
        *at += 1;
        self.convert(next, ty, Site::Implicit)
    }
    /// What a field gets when a list does not mention it.
    fn field_default(&mut self, owner: TermId, field: Sym, ty: TermId, span: Span) -> Res<NodeId> {
        if self.w.decl(field).init.is_none() {
            return self.default_value(ty, span);
        }
        let Some((_, args)) = self.w.head(owner) else {
            return Ok(self.error_node(span));
        };
        let func = self.w.terms.add(Term::Ref { sym: field, args });
        Ok(self.node(NodeKind::DefaultArg { func, index: 0 }, ty, span))
    }
    /// The value of `T()` and `{}`.
    pub(crate) fn default_value(&mut self, ty: TermId, span: Span) -> Res<NodeId> {
        if self.w.terms.has_error(ty) {
            return Ok(self.error_node(span));
        }
        if let Some(n) = self.call_empty_ctor(ty, span)? {
            return Ok(n);
        }
        if !self.has_defaults(ty)? {
            return Ok(self.node(NodeKind::Zero, ty, span));
        }
        let parts = self.parts(ty)?;
        self.read_parts(ty, parts, &[], &mut 0, span)
    }
    /// Calls the constructor without parameters that a program declares for a type.
    fn call_empty_ctor(&mut self, ty: TermId, span: Span) -> Res<Option<NodeId>> {
        if self.w.shape(ty).is_some() || self.w.as_array(ty).is_some() {
            return Ok(None);
        }
        let cands = self.members(ty, None, self.w.attrs.ctor)?;
        for c in cands {
            let sig = self.w.sig(c.sym)?;
            if self.w.sig_table[sig].params.iter().all(|p| p.has_default) {
                return self.try_construct(ty, &[], span);
            }
        }
        Ok(None)
    }
    /// Whether some part of the type has an initial value of its own.
    fn has_defaults(&mut self, ty: TermId) -> Res<bool> {
        Ok(match self.parts(ty)? {
            Parts::None => false,
            Parts::Same(e, _) => {
                if self.w.shape(e).is_some() {
                    return Ok(false);
                }
                self.has_defaults(e)?
                    || !self
                        .members(e, None, self.w.attrs.ctor)?
                        .iter()
                        .all(|c| c.proof.is_some())
            }
            Parts::Fields(base, fields) => {
                if let Some(b) = base
                    && self.has_defaults(b)?
                {
                    return Ok(true);
                }
                for (f, t) in fields {
                    if self.w.decl(f).init.is_some() || self.has_defaults(t)? {
                        return Ok(true);
                    }
                }
                false
            }
        })
    }
    /// What a variable without an initial value starts with. `None` leaves it undefined.
    pub(crate) fn implicit_value(&mut self, ty: TermId, span: Span) -> Res<Option<NodeId>> {
        if self.w.terms.has_error(ty) || self.w.head(ty).is_none() {
            return Ok(None);
        }
        self.call_empty_ctor(ty, span)
    }

    /// Takes the length of `T a[] = { ... }` from the list.
    pub(crate) fn complete_array(&mut self, ty: TermId, e: ExprId) -> Res<TermId> {
        let Some((elem, TermId::UNSIZED)) = self.w.as_array(ty) else {
            return Ok(ty);
        };
        let n = match self.ast.exprs[e] {
            Expr::List { .. } => {
                let quiet = core::mem::replace(&mut self.quiet, true);
                let n = self.expr(e)?;
                self.quiet = quiet;
                let NodeKind::List(items) = self.t.nodes[n].kind else {
                    return Ok(ty);
                };
                let args = List::from(self.t.args(items));
                let (mut at, mut count) = (0, 0);
                let quiet = core::mem::replace(&mut self.quiet, true);
                while at < args.len() {
                    let before = at;
                    self.read_value(elem, &args, &mut at, Span::NONE)?;
                    if at == before {
                        break;
                    }
                    count += 1;
                }
                self.quiet = quiet;
                count
            }
            _ => {
                let quiet = core::mem::replace(&mut self.quiet, true);
                let n = self.value(e)?;
                self.quiet = quiet;
                return Ok(match self.w.as_array(self.ty(n)) {
                    Some((_, len)) => self.w.array(elem, len),
                    None => ty,
                });
            }
        };
        let n = self.w.terms.value(TermId::scalar(Scalar::I32), n);
        Ok(self.w.array(elem, n))
    }
}
