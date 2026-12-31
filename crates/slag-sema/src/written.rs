//! What the names in a type say before anybody asks whether its arguments fulfil their constraints.
//!
//! Reading what `extension W<W<S>> : I` extends asks what `W<S>` conforms to, and the search for that comes across the same extension.
//! The names alone show that it is about another type, and they can be read at any time.

use crate::check::Fx;
use crate::world::*;
use slag_base::{List, Range, Set};
use slag_ir::{Sym, Term, TermId, Terms};
use slag_syntax::{Expr, ExprId};

impl World {
    /// The declaration that an extension extends. [`Sym::NONE`] stands for a generic parameter.
    pub(crate) fn head_of_extension(&mut self, e: Sym) -> Res<Option<Sym>> {
        let (mut at, mut passed) = (e, Set::new());
        loop {
            let Some(t) = self.decl(at).ty else {
                return Ok(None);
            };
            match Fx::for_decl(self, at)?.head_of(t)? {
                // There can be any number of aliases that stand for each other, and they can stand in a circle.
                Some(s) if self.kind(s) == Kind::Alias => {
                    if !passed.insert(s) {
                        return Ok(None);
                    }
                    at = s;
                }
                head => return Ok(head),
            }
        }
    }
    /// Whether the names in what an extension extends allow that it is a certain type.
    pub(crate) fn may_extend(&mut self, e: Sym, ty: TermId) -> Res<bool> {
        // Those of the library have no types with constraints inside.
        if self.has(e, flag::LIBRARY) {
            return Ok(true);
        }
        let written = match self.written.get(&e) {
            Some(&Fact::Done(t)) => t,
            _ => self.read_names(e)?,
        };
        Ok(self.can_be(written, ty))
    }
    fn can_be(&self, written: TermId, ty: TermId) -> bool {
        match (self.terms.get(written), self.terms.get(ty)) {
            (Term::Ref { sym: s, args: x }, Term::Ref { sym: t, args: y }) => {
                let mut args = self.terms.list(x).iter().zip(self.terms.list(y));
                s == t && args.all(|(&x, &y)| self.can_be(x, y))
            }
            // A parameter that is known to be equal to a type does not stand here any more.
            (Term::Ref { .. }, Term::Scalar(_) | Term::Param(_)) => false,
            (Term::Refl, _) => false,
            _ => true,
        }
    }
    /// What an extension extends, as far as the names say it. The aliases in it are read before.
    fn read_names(&mut self, e: Sym) -> Res<TermId> {
        // Each one needs the one behind it. There can be so many that they would not fit on the stack.
        let mut open = List::from([e]);
        loop {
            let s = open.last().copied().unwrap_or(e);
            self.written.insert(s, Fact::Busy);
            let found = match self.decl(s).ty {
                Some(t) => Fx::for_decl(self, s).and_then(|mut fx| fx.written(t)),
                None => Ok(Ok(TermId::ERROR)),
            };
            match found {
                Ok(Ok(t)) => {
                    self.written.insert(s, Fact::Done(t));
                    open.pop();
                    if open.is_empty() {
                        return Ok(t);
                    }
                }
                Ok(Err(alias)) => open.push(alias),
                Err(stop) => {
                    for s in open {
                        self.written.insert(s, Fact::Open);
                    }
                    return Err(stop);
                }
            }
        }
    }
}

impl Fx<'_> {
    /// The type that is written here, as far as the names of declarations say it, or an alias in it that has to be read before.
    ///
    /// An error stands for everything that they do not say, and a proof for a type with too many levels, which no type is equal to.
    fn written(&mut self, e: ExprId) -> Res<Result<TermId, Sym>> {
        let unknown = Ok(Ok(TermId::ERROR));
        let (name, args) = match self.ast.exprs[e] {
            Expr::Paren(inner) => return self.written(inner),
            Expr::Generic { base, args } => (base, args),
            _ => (e, Range::EMPTY),
        };
        let (Expr::Name(text) | Expr::GlobalName(text)) = self.ast.exprs[name] else {
            return unknown;
        };
        let sym = match self.lookup(text, self.ast.expr_spans[name])? {
            Err(cands) if cands.len() == 1 => cands[0].sym,
            _ => return unknown,
        };
        match self.w.kind(sym) {
            Kind::Alias if args.is_empty() => {
                return Ok(match self.w.written.get(&sym) {
                    Some(&Fact::Done(t)) => Ok(t),
                    // An alias that leads back to itself says nothing.
                    Some(Fact::Busy) => Ok(TermId::ERROR),
                    _ => Err(sym),
                });
            }
            Kind::Struct | Kind::Class | Kind::Enum if !self.w.has(sym, flag::LIBRARY) => {}
            _ => return unknown,
        }
        let g = self.w.generics(sym)?;
        let g = &self.w.generics_table[g];
        if g.outer > 0 || g.params.iter().any(|p| p.kind.is_pack()) {
            return unknown;
        }
        let kinds: List<ParamKind> = g.params.iter().map(|p| p.kind).collect();
        let given = List::from(self.ast.args(args));
        let mut terms = List::new();
        for (i, kind) in kinds.into_iter().enumerate() {
            terms.push(match given.get(i) {
                Some(&t) if kind == ParamKind::Type => match self.written(t)? {
                    Ok(t) => t,
                    Err(alias) => return Ok(Err(alias)),
                },
                _ => TermId::ERROR,
            });
        }
        let is_too_high = |&t: &TermId| self.w.terms.height(t) >= Terms::MAX_HEIGHT;
        if terms.iter().any(is_too_high) {
            return Ok(Ok(TermId::REFL));
        }
        Ok(Ok(self.w.terms.reference(sym, &terms)))
    }
}
