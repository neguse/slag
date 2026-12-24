//! Calls that need a place in memory: `__ref_readonly` parameters, which refer to one although they only read it, and methods that change their value.

use crate::check::Fx;
use crate::tree::*;
use crate::world::*;
use slag_base::{Diag, Span, text};
use slag_ir::{Pass, Sym};
use slag_syntax::Word;

impl World {
    /// Whether a parameter is declared as a reference. A borrowed one is only a value that is not copied.
    pub(crate) fn is_reference(&self, f: Sym, p: &Param) -> bool {
        let words = [Word::Ref, Word::RefReadOnly, Word::RefWriteOnly];
        let ast = self.ast_of(f);
        p.decl.is_some_and(|d| words.iter().any(|&w| ast.has(d, w)))
    }
    /// The words at a declaration that say how a parameter is passed.
    pub(crate) fn passing_words(&self, f: Sym, p: &Param) -> &'static str {
        let has = |w| p.decl.is_some_and(|d| self.ast_of(f).has(d, w));
        match p.pass {
            Pass::In => "in",
            Pass::Ref if p.is_shared => "groupshared",
            Pass::ConstRef if p.is_shared => "const groupshared",
            Pass::ConstRef if has(Word::RefReadOnly) => "__ref_readonly",
            Pass::ConstRef if has(Word::Ref) => "const __ref",
            Pass::ConstRef if has(Word::Borrow) => "__borrow",
            Pass::Out if has(Word::RefWriteOnly) => "__ref_writeonly",
            pass => pass.text().trim_end(),
        }
    }
    /// Whether a member that takes `p` can do what a requirement promises for `q`.
    ///
    /// A reference is not the same to a target as a value that is only lent or left, even when a function can do the same with both.
    pub(crate) fn directions_fit(&self, m: Sym, p: &Param, r: Sym, q: &Param) -> bool {
        let refers = |f, p: &Param| {
            matches!(p.pass, Pass::ConstRef | Pass::Out) && (p.is_shared || self.is_reference(f, p))
        };
        match (p.pass, q.pass) {
            (Pass::In, Pass::InOut) => true,
            (Pass::Out, Pass::InOut) => !refers(m, p),
            (has, wanted) => has == wanted && refers(m, p) == refers(r, q),
        }
    }
    /// Whether a member that has the shape of a requirement also passes its parameters in the same way.
    pub(crate) fn has_same_directions(&mut self, m: Sym, r: Sym) -> Res<bool> {
        let (has, wanted) = (self.sig(m)?, self.sig(r)?);
        let (has, wanted) = (&self.sig_table[has].params, &self.sig_table[wanted].params);
        let mut pairs = has.iter().zip(wanted.iter());
        Ok(pairs.all(|(p, q)| self.directions_fit(m, p, r, q)))
    }
}

impl Fx<'_> {
    /// Reports an argument that is nowhere in memory. A copy of it would not be what the function asks for.
    pub(crate) fn check_location(&mut self, f: Sym, p: &Param, n: NodeId) -> bool {
        if p.pass != Pass::ConstRef || self.w.has(f, flag::LIBRARY) || self.is_error(n) {
            return true;
        }
        let is_asked = p
            .decl
            .is_some_and(|d| self.w.ast_of(f).has(d, Word::RefReadOnly));
        let is_same = self.w.same_type(self.ty(n), p.ty) || self.w.is_unsized_array(p.ty);
        if !is_asked || is_same && self.is_location(n) {
            return true;
        }
        let (f, name) = (self.w.called(f), self.w.name(p.name));
        let what = text!("'{name}' of {f} refers to a variable, and this argument is none");
        let span = self.span(n);
        let d = Diag::error(30047, span, what)
            .token(self.token_of(span))
            .note(p.span, "the parameter is declared here")
            .help("store the value in a variable and pass that");
        self.report(d);
        false
    }
    /// Whether an expression names one place in memory: something that can be changed, or a part of what the function itself got as a reference.
    fn is_location(&self, n: NodeId) -> bool {
        let mut n = n;
        loop {
            let node = self.t.nodes[n];
            n = match node.kind {
                _ if node.place == Place::Var => return true,
                NodeKind::Local(l) => return self.t.locals[l].pass == Some(Pass::ConstRef),
                NodeKind::Field { base, .. }
                | NodeKind::Part { base, .. }
                | NodeKind::Index { base, .. }
                | NodeKind::Super(base) => base,
                // Components are one place only when they lie next to each other in this order.
                NodeKind::Swizzle { base, mask } => {
                    let first = mask.get(0);
                    if !mask.iter().eq(first..first + mask.len() as u32) {
                        return false;
                    }
                    base
                }
                NodeKind::Picks { base, picks } if picks.len() == 1 => base,
                _ => return false,
            };
        }
    }
}

impl Fx<'_> {
    /// The parameter that only receives a value and that an expression names, or an element of which it names.
    fn received_parameter(&self, n: NodeId) -> Option<LocalId> {
        let mut n = n;
        loop {
            n = match self.t.nodes[n].kind {
                NodeKind::Index { base, .. } => base,
                NodeKind::Local(l) => {
                    let pass = self.t.locals[l].pass;
                    return matches!(pass, Some(Pass::In | Pass::ConstRef)).then_some(l);
                }
                _ => return None,
            };
        }
    }
    /// Warns when a method changes only the copy of a value that the function around got. Programs that want this say so with a variable of their own.
    pub(crate) fn check_lost_change(&mut self, method: Sym, this: NodeId, span: Span) {
        if self.w.kind(method) != Kind::Func {
            return;
        }
        let Some(l) = self.received_parameter(this) else {
            return;
        };
        let (method, name) = (self.w.sym_name(method), self.w.name(self.t.locals[l].name));
        let what = text!("'{method}' changes only this function's copy of the parameter '{name}'");
        let d = Diag::warning(30068, span, what)
            .token(self.token_of(span))
            .label(self.t.locals[l].span, "nothing comes back through this parameter")
            .help(text!("declare '{name}' as 'inout', or copy it to a variable first if the change is only for this function"));
        self.report(d);
    }
    /// What is wrong with a method that changes a value on which it cannot. `method` is how a message calls it.
    pub(crate) fn fixed_value(
        &mut self,
        method: &str,
        this: Option<NodeId>,
        span: Span,
    ) -> Res<Diag> {
        let at = this.map_or(span, |n| self.span(n));
        // The parameters of other types are copies, which can be changed.
        if let Some(l) = this.and_then(|n| self.received_parameter(n))
            && self.w.is_unique(self.t.locals[l].ty)?
        {
            let name = self.w.name(self.t.locals[l].name);
            let what = text!("{method} changes the parameter '{name}', which is only read here");
            return Ok(Diag::error(30067, at, what)
                .here("a value of this type cannot be copied, so there is no copy to change either")
                .help(text!("declare '{name}' as 'inout'")));
        }
        let what =
            text!("{method} changes the value it is called on, but this value cannot be changed");
        let d = Diag::error(30050, at, what);
        let d = match this {
            Some(n) => {
                let d = self.explain_root(d, n);
                match d.notes.is_empty() && d.help.is_empty() {
                    true => self.explain_fixed(d, n),
                    false => d,
                }
            }
            None => d,
        };
        Ok(match d.help.is_empty() {
            true => d.help("copy the value to a variable first, and call it on that"),
            false => d,
        })
    }
}
