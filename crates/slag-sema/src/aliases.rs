//! Calls that hand over the same variable twice, although the function writes to it.
//!
//! The language describes such parameters as copies, and targets may pass the variable itself.
//! What the function then computes depends on the target, so this is worth a warning.

use crate::check::Fx;
use crate::tree::*;
use crate::world::*;
use slag_base::{Diag, text};
use slag_ir::{Pass, Sym};

impl Fx<'_> {
    pub(crate) fn check_aliases(&mut self, f: Sym, params: &[Param], args: &[NodeId]) {
        for (i, (p, &a)) in params.iter().zip(args).enumerate() {
            for (q, &b) in params.iter().zip(args).skip(i + 1) {
                if !self.may_interfere(f, p, q) || !self.is_same_place(a, b) {
                    continue;
                }
                let ((p, a), (q, b)) = match p.pass.writes() {
                    true => ((p, a), (q, b)),
                    false => ((q, b), (p, a)),
                };
                let (name, other) = (self.w.name(p.name), self.w.name(q.name));
                let what = text!(
                    "the parameters '{name}' and '{other}' get the same variable, so the result depends on whether the target copies it"
                );
                let span = self.span(a);
                let d = Diag::warning(30051, span, what)
                    .token(self.token_of(span))
                    .here(text!("the function writes to this as '{name}'"))
                    .label(self.span(b), text!("and sees it as '{other}'"))
                    .help("copy the value to a variable of its own, and pass that for one of them");
                self.report(d);
                // One warning for each argument is enough to find all of them.
                break;
            }
        }
    }
    /// Whether what a function does to one parameter can show in the other when both are the same variable.
    fn may_interfere(&self, f: Sym, p: &Param, q: &Param) -> bool {
        // A copy is made before the call.
        if p.pass == Pass::In || q.pass == Pass::In || !p.pass.writes() && !q.pass.writes() {
            return false;
        }
        // A function with two references is written for the case that they meet.
        !(self.w.is_reference(f, p) && self.w.is_reference(f, q))
    }
    /// Whether two expressions certainly name the same place. Only indices that are written as numbers are compared.
    fn is_same_place(&self, a: NodeId, b: NodeId) -> bool {
        let (mut a, mut b) = (a, b);
        loop {
            let (x, y) = (self.t.nodes[a], self.t.nodes[b]);
            (a, b) =
                match (x.kind, y.kind) {
                    (NodeKind::Local(x), NodeKind::Local(y)) => return x == y,
                    (NodeKind::Global(x), NodeKind::Global(y)) => return x == y,
                    (NodeKind::This, NodeKind::This) => return true,
                    (NodeKind::Super(x), NodeKind::Super(y)) => (x, y),
                    (
                        NodeKind::Field { base: x, field: f },
                        NodeKind::Field { base: y, field: g },
                    ) if f == g => (x, y),
                    (
                        NodeKind::Index { base: x, index: i },
                        NodeKind::Index { base: y, index: j },
                    ) if self.is_same_number(i, j) => (x, y),
                    _ => return false,
                };
        }
    }
    fn is_same_number(&self, a: NodeId, b: NodeId) -> bool {
        let (a, b) = (self.t.nodes[a], self.t.nodes[b]);
        matches!((a.kind, b.kind), (NodeKind::Const(x), NodeKind::Const(y)) if x == y)
            && a.literal
            && b.literal
    }
}
