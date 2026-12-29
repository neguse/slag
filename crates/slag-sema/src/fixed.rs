//! Why something cannot be changed that has no declaration to blame for it.

use crate::check::Fx;
use crate::custom::Head;
use crate::tree::*;
use crate::world::*;
use slag_base::{Diag, Text, text};
use slag_ir::{Sym, TermId};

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
            // Programs return parts of `this` without `[mutating]`.
            // Who writes there is checked when it is known what the accessor gives.
            NodeKind::This => return,
            _ if self.t.nodes[n].place == Place::Var => return,
            _ if self.t.nodes[n].place == Place::Fixed => {
                let what = "this cannot be changed here, but a 'ref' accessor has to return a place that can be written to";
                let d = Diag::error(31168, self.span(n), what);
                let d = self.explain_fixed(d, n);
                return self.report(d);
            }
            _ => {
                let what = "this is only a value, but a 'ref' accessor has to return a place that can be written to";
                Diag::error(31168, self.span(n), what)
            }
        };
        self.report(d.help(help));
    }
    /// Whether something can be written through a property or a subscript of a value.
    pub(crate) fn place_of_access(&self, s: Sym, this: Option<NodeId>) -> Place {
        let writers = [Kind::Set, Kind::RefGet].map(|kind| self.w.accessor(s, kind));
        if writers == [None, None] {
            return Place::Value;
        }
        match this.filter(|_| self.changing_accessor(s).is_some()) {
            Some(n) if self.w.is_class(self.ty(n)) => Place::Var,
            Some(n) if self.t.nodes[n].place != Place::Var => Place::Fixed,
            _ => Place::Var,
        }
    }
    /// The accessor with which a write to a property or subscript changes the value that has it.
    fn changing_accessor(&self, s: Sym) -> Option<Sym> {
        let writers = [Kind::Set, Kind::RefGet].map(|kind| self.w.accessor(s, kind));
        let mut found = writers.into_iter().flatten();
        found.find(|&a| self.w.changes_this(a))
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
                NodeKind::Update { .. } => {
                    return d
                        .here("this gives the new value, and not the variable")
                        .help("change the variable here in a statement of its own first");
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
    /// The same for a property or subscript that changes a value that cannot be changed.
    fn explain_set(&mut self, d: Diag, member: TermId, this: Option<NodeId>) -> Diag {
        let by = member.head(self.w);
        let by = by.and_then(|s| self.changing_accessor(s));
        let (Some(by), Some(this)) = (by, this) else {
            return d;
        };
        let (word, help) = match self.w.kind(by) {
            Kind::Set => (
                "set",
                "write '[nonmutating] set' here if it only writes to resources",
            ),
            _ => (
                "ref",
                "remove '[mutating]' here if it only leads to resources",
            ),
        };
        let what =
            text!("its '{word}' can change the whole value, and that value cannot be changed here");
        let mut d = d.here(what);
        if !self.w.has(by, flag::LIBRARY) {
            d = d.note(self.w.syms[by].span, help);
        }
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
        let Some(s) = member.head(self.w) else {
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
