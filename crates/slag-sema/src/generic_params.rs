//! Mistakes in the lists of generic parameters that only show when a declaration is seen as a whole.

use crate::world::*;
use slag_base::{Diag, Span, text};
use slag_ir::{Sym, Term, TermId};

pub(crate) fn is_type(kind: ParamKind) -> bool {
    matches!(kind, ParamKind::Type | ParamKind::TypePack)
}

impl World {
    /// Checks what a declaration says about its own generic parameters.
    pub(crate) fn check_generic_params(&mut self, s: Sym) -> Res<()> {
        let skipped = matches!(self.kind(s), Kind::Base | Kind::Constraint | Kind::Assoc);
        if skipped || self.has(s, flag::LIBRARY | flag::MADE) {
            return Ok(());
        }
        let decl = self.decl(s);
        if !decl.generics.is_empty() || !decl.wheres.is_empty() {
            let id = self.generics(s)?;
            self.check_hidden_params(id);
        }
        Ok(())
    }
    /// What an extension is for, when `target` is what it names. It is an error when nobody could use the extension.
    pub(crate) fn type_to_extend(&mut self, s: Sym, target: TermId, at: Span) -> Res<TermId> {
        if target.is_error() || self.has(s, flag::LIBRARY | flag::MADE) {
            return Ok(target);
        }
        if !self.ast_of(s).members(self.decl(s).generics).is_empty() {
            self.check_solved_params(s, target)?;
        }
        let id = self.generics(s)?;
        let shown = self.show_there(id, target);
        let params = &self.generics_table[id].params;
        // The members make sense where only a constraint is missing.
        let (code, what, help, is_for) = match self.terms.get(target) {
            Term::Param(i) if params[i as usize].kind == ParamKind::TypePack => (
                30850,
                text!(
                    "'{shown}' stands for any number of types, and only one type can be extended"
                ),
                text!("make it a parameter for one type, without 'each'"),
                TermId::ERROR,
            ),
            Term::Param(_) => {
                let says_which = |p: &GenericParam| match p.kind {
                    // A constraint that is wrong itself could have been about any of them.
                    ParamKind::Conforms { .. } | ParamKind::Equal { .. } => {
                        p.subject == target || p.subject.is_error() || p.ty.is_error()
                    }
                    _ => false,
                };
                if params.iter().any(says_which) {
                    return Ok(target);
                }
                (
                    30850,
                    text!("nothing says which types this extension of '{shown}' is for"),
                    text!(
                        "name an interface to which they conform, as in 'where {shown} : IArithmetic'"
                    ),
                    target,
                )
            }
            Term::Func { .. } => (
                30850,
                text!("the function type '{shown}' cannot have members, so it cannot be extended"),
                text!("write a function that takes a '{shown}' instead"),
                TermId::ERROR,
            ),
            _ if self.interface_of(target).is_some() => {
                // The example has to make sense beside the parameters that the extension has already.
                let is_used = |name: &&str| params.iter().any(|p| self.name(p.name) == *name);
                let name = ["T", "U", "V"].into_iter().find(|n| !is_used(n));
                let name = name.unwrap_or("W");
                (
                    match self.both_parts(target) {
                        Some(_) => 30850,
                        None => 30852,
                    },
                    text!("'{shown}' cannot be extended itself, only the types that conform to it"),
                    text!("write 'extension<{name} : {shown}> {name}' to extend all of them"),
                    TermId::ERROR,
                )
            }
            _ => return Ok(target),
        };
        self.diags.push(Diag::error(code, at, what).help(help));
        Ok(is_for)
    }
    /// Inside of the declaration nobody can name the outer parameter any more, and what looks like it is another type.
    fn check_hidden_params(&mut self, id: GenericsId) {
        let g = &self.generics_table[id];
        let (outer, own) = g.params.split_at(g.outer as usize);
        for p in own.iter().take(g.own as usize) {
            let is_same = |o: &&GenericParam| o.name == p.name && is_type(o.kind);
            if !is_type(p.kind) || p.name.is_none() {
                continue;
            }
            let Some(o) = outer.iter().rev().find(is_same) else {
                continue;
            };
            let name = text!("{}", self.name(p.name));
            let what = text!(
                "the generic parameter '{name}' hides the one of the same name around this declaration"
            );
            let d = Diag::warning(30515, p.span, what);
            let d = d.note(o.span, "this one is hidden");
            self.diags.push(
                d.help("give it another name, or remove it if both are meant to be the same type"),
            );
        }
    }
    /// Nothing is of an interface itself, so nothing can equal it. Returns whether `t` may stand behind `==`.
    pub(crate) fn can_be_equal_to(&mut self, id: GenericsId, t: TermId, at: Span) -> bool {
        if self.interface_of(t).is_none() && !matches!(self.terms.get(t), Term::Dyn(_)) {
            return true;
        }
        let shown = self.show_there(id, t);
        let what = text!("no type can be equal to '{shown}', because it is an interface");
        let d = Diag::error(30404, at, what).token(self.sources.first_word(at));
        self.diags
            .push(d.help(text!("write ': {shown}' for a type that conforms to it")));
        false
    }
    /// Whether `target`, the type or the function that an extension is for, says what the parameters of the extension are. Whoever uses the extension only has that.
    pub(crate) fn check_solved_params(&mut self, s: Sym, target: TermId) -> Res<bool> {
        let id = self.generics(s)?;
        let g = self.generics_table[id].clone();
        // A constraint that is wrong itself could have named any of them.
        if g.params.iter().any(|p| p.ty.is_error()) {
            return Ok(true);
        }
        let mut are_solved = true;
        let names = |w: &World, t, n| w.terms.any_param(t, &mut |i| i == n);
        // A type inside of another one, as in `U.T`, only names the proof that `U` has one.
        let asked_in = |w: &World, t, n| {
            w.terms.any_param(t, &mut |i| {
                let of = &g.params[i as usize];
                i == n || of.kind.is_proof() && names(w, of.subject, n)
            })
        };
        for (n, p) in (0..)
            .zip(&g.params)
            .skip(g.outer as usize)
            .take(g.own as usize)
        {
            if names(self, target, n) {
                continue;
            }
            let is_asked = |p: &GenericParam| p.kind.is_proof() && asked_in(self, p.ty, n);
            let is_asked = g.params.iter().any(is_asked);
            are_solved &= is_asked;
            let (name, shown) = (text!("{}", self.name(p.name)), self.show_there(id, target));
            let d = match is_asked {
                true => Diag::warning(
                    30856,
                    p.span,
                    text!("only a constraint says what the generic parameter '{name}' of this extension is"),
                )
                .help(text!("other compilers may not find it, so use it in '{shown}' if you can")),
                false => Diag::error(
                    30855,
                    p.span,
                    text!("nothing says what the generic parameter '{name}' of this extension is"),
                )
                .help(match self.kind(s) {
                    Kind::Extension => text!("the type '{shown}' does not name it, so remove it or move it to the functions that need it"),
                    _ => text!("'{shown}' does not name it, so remove it"),
                }),
            };
            self.diags.push(d);
        }
        Ok(are_solved)
    }
}
