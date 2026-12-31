//! Finds the shifts and divisions that only the generic arguments make wrong.

use crate::Expansion;
use slag_base::{Diag, List, Loc, Set, Span, Text, text};
use slag_ir::*;
use slag_lower::known::{Numbers, Parts, alike, disputed};
use slag_sema::World;
use slag_sema::disputed::Disputed;

struct Finished<'a> {
    types: &'a Types,
    consts: &'a Consts,
}

impl Numbers<Mono> for Finished<'_> {
    fn kind(&mut self, ty: TypeId) -> Option<Scalar> {
        match self.types.get(ty) {
            Type::Scalar(s) | Type::Vector(s, _) | Type::Matrix { scalar: s, .. } => Some(s),
            _ => None,
        }
    }
    fn is_single(&mut self, ty: TypeId) -> bool {
        matches!(self.types.get(ty), Type::Scalar(_))
    }
    fn kind_at(&mut self, address: TypeId) -> Option<Scalar> {
        match self.types.get(address) {
            Type::Ptr { to, .. } => self.kind(to),
            _ => None,
        }
    }
    fn number(&mut self, c: ConstId) -> Option<(Scalar, u64)> {
        match self.consts.get(c) {
            &Const::Scalar(s, bits) => Some((s, bits)),
            &Const::Zero(ty) => Some((self.kind(ty)?, 0)),
            Const::Composite(ty, parts) => {
                self.kind(*ty)?;
                alike(parts.iter().map(|&c| self.number(c)))
            }
            _ => None,
        }
    }
    fn type_of(&mut self, _: ConstId) -> Option<TypeId> {
        None
    }
    /// The passes look for wrong indexes once everything that never runs is gone.
    fn parts(&mut self, _: TypeId) -> Option<Parts<Mono>> {
        None
    }
}

/// A copy of a generic declaration, in which something is wrong that is right in others.
#[derive(Clone, Debug)]
pub(crate) struct Copied {
    /// The declaration with its arguments.
    name: Text,
    /// The first call that asked for it.
    by: Option<Span>,
}

impl Copied {
    /// Says for which generic arguments a message is true, and where they come from.
    pub fn explain(&self, d: Diag) -> Diag {
        let d = d.here(text!("this is so in '{}'", self.name));
        match self.by {
            Some(at) => d.note(at, text!("'{}' is called here", self.name)),
            None => d,
        }
    }
}

impl Expansion {
    /// Reports a number that a type needs, and that targets do not agree on.
    pub(crate) fn report_number(&mut self, w: &mut World, t: TermId) {
        let at = self.at;
        let Some(u) = w.disputed_in(t, at.start) else {
            let what = w.show(t);
            let what = text!("the value of '{what}' has to be known when the program is compiled");
            return w.diags.push(Diag::error(40012, at, what));
        };
        let d = u.needed(&w.sources);
        w.diags.push(match self.copy_here(w) {
            Some(copy) => copy.explain(d),
            None => d,
        });
    }
    /// Which copy of a function or type is being made. `None` when the user has given no arguments for it.
    pub(crate) fn copy_here(&self, w: &World) -> Option<Copied> {
        let owner = self.owner?;
        let Term::Ref { sym, args } = w.terms.get(owner) else {
            return None;
        };
        let is_users = args != ListId::EMPTY && !w.comes_with_compiler(sym);
        is_users.then(|| Copied {
            name: w.show(owner),
            by: self.current.and_then(|f| self.asked_by.get(&f).copied()),
        })
    }
    /// Remembers a constant that the program uses and that targets do not agree on.
    pub(crate) fn note_disputed(&mut self, w: &World, t: TermId) {
        let is_library = |t| match w.terms.get(t) {
            Term::Ref { sym, .. } => w.comes_with_compiler(sym),
            _ => false,
        };
        // What the library calculates is not for the user to change.
        if self.owner.is_some_and(is_library) {
            return;
        }
        if let Some(u) = w.disputed_in(t, self.at.start) {
            // A message about the declaration is better than one about the use.
            let at = w.place_of_disputed(&u).unwrap_or(u.at);
            self.disputed.push((self.current, Disputed { at, ..u }));
        }
    }
    /// Reports what only the generic arguments make wrong.
    pub(crate) fn report_disputed(&mut self, w: &mut World) {
        let mut noted = core::mem::take(&mut self.disputed);
        let mut found = List::new();
        let mut numbers = Finished {
            types: &self.module.types,
            consts: &self.module.consts,
        };
        for (id, f) in self.module.funcs.iter() {
            let mut here = disputed(&f.body, &mut numbers);
            // A count that is wrong for every number on the left is a mistake of the generic function, or of nobody.
            here.retain(|u| (u.left.is_some() || u.right.1 == 0) && is_written(w, u.at));
            // The constant is the value of a variable, whose operator is in the function too.
            noted.retain(|(f, n)| *f != Some(id) || !here.iter().any(|u| n.repeats(u)));
            found.extend(here.into_iter().map(|u| (Some(id), u)));
        }
        found.append(&mut noted);
        let mut told = Set::new();
        found.retain(|(_, u)| told.insert(*u));
        for (_, u) in &found {
            if !w.is_disputed_for_all(u) {
                let mut d = u.message(&w.sources);
                if !is_written(w, u.at) {
                    d = d.here("this uses a constant that is calculated so");
                }
                w.report_once(d);
            }
        }
        self.disputed = found;
    }
}

/// Whether the user wrote the operator. An instruction that the compiler adds has the place of something else.
fn is_written(w: &World, at: Loc) -> bool {
    let text = w.sources.text(w.sources.token(at));
    is_own(w, at) && (text == "operator" || text.starts_with(['<', '>', '/', '%']))
}

/// Whether a place is in the program, and not in the library.
pub(crate) fn is_own(w: &World, at: Loc) -> bool {
    let sources = &w.sources;
    let file = sources.find(sources.spelling(at));
    file.is_some_and(|id| !sources.get(id).is_library)
}
