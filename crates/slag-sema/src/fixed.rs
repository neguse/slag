//! Why something cannot be changed that has no declaration to blame for it.

use crate::check::Fx;
use crate::tree::*;
use crate::world::*;
use slag_base::{Diag, Text, text};
use slag_ir::{Pass, Sym, TermId};

impl Fx<'_> {
    /// Reports what a `ref` accessor cannot return: whoever called it writes there after it has returned.
    pub(crate) fn check_returned_place(&mut self, n: NodeId) {
        if self.is_error(n) {
            return;
        }
        let mut root = n;
        loop {
            root = match self.t.nodes[root].kind {
                // What an object or a pointer refers to does not end with the variable that refers to it.
                NodeKind::Field { base, .. } if self.w.is_class(self.ty(base)) => return,
                NodeKind::Index { base, .. } if self.w.pointee(self.ty(base)).is_some() => return,
                NodeKind::Field { base, .. }
                | NodeKind::Super(base)
                | NodeKind::Part { base, .. }
                | NodeKind::Parts { base, .. }
                | NodeKind::Swizzle { base, .. }
                | NodeKind::Picks { base, .. }
                | NodeKind::Index { base, .. } => base,
                _ => break,
            };
        }
        let help =
            "write 'get' and 'set' instead of 'ref' for a value that has no place of its own";
        let d = match self.t.nodes[root].kind {
            NodeKind::Local(l) => {
                let name = self.w.name(self.t.locals[l].name);
                let what = text!(
                    "'{name}' is gone when this 'ref' accessor returns, so nobody can write to it"
                );
                Diag::error(31167, self.span(n), what)
            }
            // Programs return parts of `this` without `[mutating]`, and that works.
            NodeKind::This => return,
            _ if self.t.nodes[n].place == Place::Var => return,
            _ => {
                let what = "this is only a value, but a 'ref' accessor has to return a place that can be written to";
                Diag::error(31168, self.span(n), what)
            }
        };
        self.report(d.help(help));
    }
    /// Whether something can be written through a property or a subscript of a value.
    pub(crate) fn place_of_access(&self, s: Sym, this: Option<NodeId>) -> Place {
        if self.w.accessor(s, Kind::RefGet).is_some() {
            return Place::Var;
        }
        let Some(set) = self.w.accessor(s, Kind::Set) else {
            return Place::Value;
        };
        // What the library declares writes to resources, whoever holds them.
        let changes_this =
            !self.w.has(s, flag::LIBRARY) && self.w.this_pass(set).is_some_and(Pass::writes);
        match this.filter(|_| changes_this) {
            Some(n) if self.w.is_class(self.ty(n)) => Place::Var,
            Some(n) if self.t.nodes[n].place != Place::Var => Place::Fixed,
            _ => Place::Var,
        }
    }
    /// Adds to a message about a place that cannot be changed what stands there instead of a variable.
    pub(crate) fn explain_fixed(&mut self, d: Diag, n: NodeId) -> Diag {
        let mut at = n;
        loop {
            let node = self.t.nodes[at];
            at = match node.kind {
                NodeKind::Swizzle { mask, .. } if !mask.is_distinct() => return repeated(d),
                NodeKind::Picks { picks, .. } if !picks.is_distinct() => return repeated(d),
                NodeKind::Field { base, .. }
                | NodeKind::Index { base, .. }
                | NodeKind::Swizzle { base, .. }
                | NodeKind::Picks { base, .. }
                | NodeKind::Super(base)
                | NodeKind::Part { base, .. }
                | NodeKind::Parts { base, .. }
                | NodeKind::Retype(base) => base,
                NodeKind::Access { member, args } => {
                    let owner = self.t.refs.slice(args).first().copied();
                    return match node.place {
                        Place::Fixed => self.explain_set(d, member, owner),
                        _ => self.explain_access(d, member, owner.map(|n| self.ty(n))),
                    };
                }
                NodeKind::Call { .. } | NodeKind::Try { .. } => {
                    return d
                        .here("a call gives a value, and nothing keeps what is written to it")
                        .help("store the result in a variable first");
                }
                NodeKind::Const(_) if at == n => {
                    // A name stands for what it was given. Everything else has no name that a value could be kept under.
                    let written = self.w.sources.text(node.span);
                    return d.here(match written.starts_with(|c: char| c.is_ascii_digit()) {
                        true => "this is a value, and not a variable",
                        false => "this is a constant",
                    });
                }
                NodeKind::Local(_) | NodeKind::Global(_) | NodeKind::This | NodeKind::Deref(_) => {
                    return d;
                }
                _ => return d.here("this is a value, and not a variable"),
            };
        }
    }
    /// The same for a property or subscript whose `set` changes a value that cannot be changed.
    fn explain_set(&mut self, d: Diag, member: TermId, this: Option<NodeId>) -> Diag {
        let set = self
            .w
            .head(member)
            .and_then(|(s, _)| self.w.accessor(s, Kind::Set));
        let (Some(set), Some(this)) = (set, this) else {
            return d;
        };
        let what = "its 'set' can change the whole value, and that value cannot be changed here";
        let d = d.here(what).note(
            self.w.syms[set].span,
            "write '[nonmutating] set' here if it only writes to resources",
        );
        self.explain_root(d, this)
    }
    /// The same for a property or subscript that can only be read.
    fn explain_access(&mut self, d: Diag, member: TermId, owner: Option<TermId>) -> Diag {
        if let Some(t) = owner
            && self.w.registers_of(t).first() == Some(&"t")
        {
            let name = self.show(t);
            let d = d.here(text!("a shader can only read a '{name}'"));
            // There is no cube that a shader writes to.
            return match name.starts_with("TextureCube") {
                true => d.help("declare it as a 'RWTexture2DArray' with one element for each side"),
                false => d.help(text!("declare it as a 'RW{name}'")),
            };
        }
        let Some((s, _)) = self.w.head(member) else {
            return d;
        };
        let what: Text = match self.w.kind(s) {
            Kind::Subscript => "this subscript".into(),
            _ => text!("'{}'", self.w.sym_name(s)),
        };
        let d = d.here(text!("{what} can only be read, because it has no 'set'"));
        match self.w.has(s, flag::LIBRARY) {
            true => d,
            false => d.note(self.w.syms[s].span, "add 'set { ... }' here to change it"),
        }
    }
}

fn repeated(d: Diag) -> Diag {
    d.here("the same component is named twice")
        .help("write to each component only once")
}
