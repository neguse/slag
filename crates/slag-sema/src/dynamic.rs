//! Values whose type is an interface.
//!
//! Such a value is a box with something of any type that conforms.
//! Using a member opens the box: the content gets a type of its own, [`Term::Opened`], of which only the interface is known.

use crate::check::Fx;
use crate::convert::Site;
use crate::tree::*;
use crate::world::*;
use slag_base::{Diag, Span, text};
use slag_ir::{Calc, Op, Scalar, Sym, Term, TermId};

/// The largest number that `[anyValueSize]` takes.
const MAX_SIZE: u64 = 0x7fff;

impl World {
    /// How many bytes an interface says that its values may have.
    pub fn value_size(&mut self, interface: Sym) -> Res<Option<u64>> {
        let ast = self.ast_of(interface);
        let Some(m) = ast.attr(self.syms[interface].decl, self.attrs.value_size) else {
            return Ok(None);
        };
        let &[size] = ast.args(m.args) else {
            return Ok(None);
        };
        let int = TermId::scalar(Scalar::I32);
        let v = Fx::for_decl(self, interface)?.constant(size, int)?;
        Ok(self.terms.as_int(v).and_then(|n| u64::try_from(n).ok()))
    }
    pub(crate) fn check_value_size(&mut self, interface: Sym) -> Res<()> {
        let size = self.value_size(interface)?;
        if size.is_some_and(|n| n > MAX_SIZE) {
            let at = self.syms[interface].span;
            self.error(
                31121,
                at,
                text!("'anyValueSize' cannot be larger than {MAX_SIZE}"),
            );
        }
        Ok(())
    }
}

impl Fx<'_> {
    /// The value inside when an expression has an interface as its type, otherwise the expression itself.
    pub(crate) fn open(&mut self, n: NodeId) -> NodeId {
        let node = self.t.nodes[n];
        let Term::Dyn(interface) = self.w.terms.get(node.ty) else {
            return n;
        };
        // A variable that never changes always has the same thing inside, so what one use gives fits into the next one.
        // Any other expression can have something else the next time.
        let id = match node.kind {
            NodeKind::Local(l) if node.place == Place::Fixed => l.0 * 2,
            _ => n.0 * 2 + 1,
        };
        let ty = self.w.terms.add(Term::Opened {
            id,
            interface,
            proof: false,
        });
        if let NodeKind::Local(l) = node.kind
            && node.place == Place::Fixed
        {
            self.t.locals[l].opened = Some(ty);
        }
        self.placed(NodeKind::Open(n), ty, node.span, node.place)
    }
    /// Puts a value into a box, or takes it as it is when it was only opened. `None` when its type does not conform.
    pub(crate) fn make_dyn(&mut self, n: NodeId, to: TermId) -> Res<Option<NodeId>> {
        let Term::Dyn(interface) = self.w.terms.get(to) else {
            return Ok(None);
        };
        let n = self.open(n);
        if let NodeKind::Open(b) = self.t.nodes[n].kind
            && self.w.same_type(self.ty(b), to)
        {
            return Ok(Some(b));
        }
        let from = self.ty(n);
        let Some(proof) = self.w.find_proof(self.cx, from, interface)? else {
            return Ok(None);
        };
        let span = self.span(n);
        let args = self.refs(&[n]);
        let kind = NodeKind::Op {
            op: Op::MakeDyn,
            data: proof.0,
            args,
        };
        Ok(Some(self.node(kind, to, span)))
    }
    /// The box around an opened value, when a function wants to write to the box itself.
    pub(crate) fn boxed(&self, n: NodeId, wanted: TermId) -> NodeId {
        match self.t.nodes[n].kind {
            NodeKind::Open(b) if self.w.same_type(self.ty(b), wanted) => b,
            _ => n,
        }
    }

    /// `value is wanted`
    pub(crate) fn value_is(&mut self, v: NodeId, wanted: TermId, span: Span) -> Res<NodeId> {
        let from = self.ty(v);
        if self.w.terms.has_error(from) || self.w.terms.has_error(wanted) {
            return Ok(self.error_node(span));
        }
        if !self.is_interface(wanted) {
            return self.test(v, wanted, span);
        }
        let inside = self.open(v);
        if let Some(proof) = self.w.find_proof(self.cx, self.ty(inside), wanted)? {
            let yes = match self.is_optional(proof) {
                true => self.w.terms.calc(Calc::Holds, TermId::BOOL, &[proof]),
                false => self.w.terms.bool(true),
            };
            return Ok(self.constant_node(yes, TermId::BOOL, span));
        }
        let t = self.show(wanted);
        self.report(
            Diag::error(
                30301,
                span,
                text!("'is' cannot test for the interface '{t}'"),
            )
            .help("test for a type that conforms, or give the type parameter a constraint with 'where optional'"),
        );
        Ok(self.error_node(span))
    }
    /// `value as wanted`, which gives an optional.
    pub(crate) fn value_as(&mut self, v: NodeId, wanted: TermId, span: Span) -> Res<NodeId> {
        if self.w.terms.has_error(self.ty(v)) || self.w.terms.has_error(wanted) {
            return Ok(self.error_node(span));
        }
        if self.is_interface(wanted) {
            let t = self.show(wanted);
            self.report(
                Diag::error(
                    30302,
                    span,
                    text!("'as' cannot turn a value into the interface '{t}'"),
                )
                .help("name a type that conforms, or test 'T is ...' for a type parameter with an optional constraint"),
            );
            return Ok(self.error_node(span));
        }
        let to = self.w.terms.reference(self.w.known.optional, &[wanted]);
        if self.base_steps(self.ty(v), wanted)?.is_some() {
            return self.convert(v, to, Site::Explicit);
        }
        let (l, once) = self.hidden_local(v);
        let cond = self.test(once, wanted, span)?;
        if self.is_error(cond) {
            return Ok(cond);
        }
        let args = self.refs(&[once]);
        let kind = NodeKind::Op {
            op: Op::AsType,
            data: 0,
            args,
        };
        let value = self.node(kind, wanted, span);
        let yes = self.w.terms.bool(true);
        let yes = self.constant_node(yes, TermId::BOOL, span);
        let parts = self.refs(&[value, yes]);
        let yes = self.node(NodeKind::Make(parts), to, span);
        let no = self.node(NodeKind::Zero, to, span);
        let r = self.node(NodeKind::Select { cond, yes, no }, to, span);
        Ok(self.node(NodeKind::Bind(l, v, r), to, span))
    }
    fn is_interface(&self, t: TermId) -> bool {
        self.w
            .head(t)
            .is_some_and(|(s, _)| self.w.kind(s) == Kind::Interface)
    }
    /// Whether the value has a type that is no interface.
    fn test(&mut self, v: NodeId, wanted: TermId, span: Span) -> Res<NodeId> {
        let from = self.ty(v);
        if let Term::Dyn(interface) = self.w.terms.get(from) {
            if self.w.find_proof(self.cx, wanted, interface)?.is_none() {
                let no = self.w.terms.bool(false);
                return Ok(self.constant_node(no, TermId::BOOL, span));
            }
            let args = self.refs(&[v]);
            let kind = NodeKind::Op {
                op: Op::IsDyn,
                data: wanted.0,
                args,
            };
            return Ok(self.node(kind, TermId::BOOL, span));
        }
        let (a, b) = (self.w.without_proofs(from), self.w.without_proofs(wanted));
        if !self.w.terms.is_open(a) && !self.w.terms.is_open(b) && !self.w.same_type(a, b) {
            let (a, b) = (self.show(from), self.show(wanted));
            self.report(
                Diag::error(30304, span, text!("a value of type '{a}' is never a '{b}'"))
                    .help("test a value whose type is an interface"),
            );
            return Ok(self.error_node(span));
        }
        let same = self.w.terms.calc(Calc::Same, TermId::BOOL, &[a, b]);
        Ok(self.constant_node(same, TermId::BOOL, span))
    }
}
