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
        let ast = self.ast_of(s);
        let decl = self.decl(s);
        if decl.generics.is_empty() && decl.wheres.is_empty() {
            return Ok(());
        }
        let id = self.generics(s)?;
        self.check_hidden_params(id);
        if self.kind(s) == Kind::Extension && !ast.members(decl.generics).is_empty() {
            let target = self.type_of(s)?;
            if !target.is_error() {
                self.check_solved_params(s, target)?;
            }
        }
        Ok(())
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
