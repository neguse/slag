//! Declarations that more code can see than what they are made of.

use crate::access::Access;
use crate::world::*;
use slag_base::{Diag, List, Set, Span, Text, text};
use slag_ir::{Sym, Term, TermId};
use slag_syntax::DeclKind;

impl Access {
    /// What a message says about a declaration with this access.
    pub(crate) fn text(self) -> &'static str {
        match self {
            Access::Private => "private",
            Access::Internal => "internal to its module",
            Access::Public => "public",
        }
    }
    fn word(self) -> &'static str {
        match self {
            Access::Private => "private",
            Access::Internal => "internal",
            Access::Public => "public",
        }
    }
}

impl World {
    /// Reports a declaration that is more visible than the type around it, or than the types that it names.
    pub(crate) fn check_exposed(&mut self, s: Sym) -> Res<()> {
        use Kind::*;
        let d = self.syms[s];
        let around = self.kind(d.parent);
        let is_checked = matches!(
            d.kind,
            Field | Bits | Global | Func | Ctor | Subscript | Property | Alias
        );
        // Nobody can name what is inside of a function from outside, so there is nothing to protect.
        let is_open = |k: Kind| k.has_members() || matches!(k, Module | Namespace | Block);
        // No code can name the end of an object either, whatever its words say.
        let is_end = self.decl(s).kind == DeclKind::Deinit;
        if !is_checked || is_end || self.has(s, flag::LIBRARY | flag::MADE) {
            return Ok(());
        }
        let mut scope = d.parent;
        while is_open(self.kind(scope)) && self.kind(scope) != Module {
            scope = self.syms[scope].parent;
        }
        if self.kind(scope) != Module {
            return Ok(());
        }
        // Which of several words is meant is the mistake to clear up first.
        if (d.flags & (flag::PUBLIC | flag::INTERNAL | flag::PRIVATE)).count_ones() > 1 {
            return Ok(());
        }
        let own = self.access_of(s);
        if around != Module && around != Namespace && own > self.access_of(d.parent) {
            self.report_more_visible(s, own)?;
            return Ok(());
        }
        if own == Access::Private {
            return Ok(());
        }
        let mut types: List<(TermId, Option<Span>)> = List::new();
        if matches!(d.kind, Func | Ctor | Subscript | Property) {
            let sig = self.sig(s)?;
            let sig = &self.sig_table[sig];
            types.extend([(sig.result, None), (sig.throws, None)]);
            types.extend(sig.params.iter().map(|p| (p.ty, Some(p.span))));
        } else {
            types.push((self.type_of(s)?, None));
        }
        for (t, at) in types {
            let Some(hidden) = self.less_visible(t, own) else {
                continue;
            };
            let (name, other) = (self.called(s), self.path_of(hidden));
            let access = self.access_of(hidden);
            let what = text!(
                "{name} is {}, but the type '{other}' that it uses is {}",
                own.text(),
                access.text()
            );
            let place = match self.is_access_written(s) {
                true => text!("instead of '{}' before {name}", own.word()),
                false => text!("before {name}"),
            };
            let help = text!(
                "write '{}' before '{other}', or '{}' {place}",
                own.word(),
                access.word()
            );
            let mut e = Diag::error(30604, d.span, what).help(help);
            if let Some(at) = at {
                e = e.label(at, text!("this has the type '{other}'"));
            }
            let place = self.syms[hidden].span;
            self.diags
                .push(e.note(place, text!("'{other}' is declared here")));
            return Ok(());
        }
        Ok(())
    }
    fn is_access_written(&self, s: Sym) -> bool {
        self.has(s, flag::PUBLIC | flag::INTERNAL)
    }
    /// How a message calls a declaration that may have no name.
    pub(crate) fn called(&self, s: Sym) -> Text {
        match self.kind(s) {
            Kind::Ctor => Text::from("this constructor"),
            Kind::Subscript => Text::from("this subscript"),
            _ => text!("'{}'", self.sym_name(s)),
        }
    }
    fn report_more_visible(&mut self, s: Sym, own: Access) -> Res<()> {
        let d = self.syms[s];
        let parent = self.syms[d.parent];
        // An extension has no name. Its access is written before the word itself.
        let (other, word) = if parent.kind == Kind::Extension {
            let (of, cx) = (self.type_of(d.parent)?, self.generics(d.parent)?);
            let of = text!(
                "the extension of '{}'",
                self.show_in(of, Some(&self.generics_table[cx]))
            );
            (of, Text::from("extension"))
        } else {
            let path = self.path_of(d.parent);
            (text!("'{path}'"), path)
        };
        let access = self.access_of(d.parent);
        // The word of the type is the mistake then, and it is reported there.
        let outside = [Kind::Module, Kind::Namespace, Kind::Interface];
        if access == Access::Private && outside.contains(&self.kind(parent.parent)) {
            return Ok(());
        }
        let name = self.called(s);
        let what = text!(
            "{name} is {}, but {other} around it is only {}",
            own.text(),
            access.text()
        );
        let help = match self.is_access_written(s) {
            true => text!(
                "remove '{0}', or write '{0}' before '{word}', too",
                own.word()
            ),
            // The type does not hand its access on to its members before version 2026.
            false => text!("write '{}' before {name}", access.word()),
        };
        self.diags.push(
            Diag::error(30601, d.span, what)
                .label(parent.span, text!("this is {}", access.text()))
                .help(help),
        );
        Ok(())
    }
    /// The first declaration in a type that fewer places can see than those with an access.
    fn less_visible(&mut self, t: TermId, than: Access) -> Option<Sym> {
        let mut open = List::from([t]);
        let mut seen = Set::new();
        while let Some(t) = open.pop() {
            if !seen.insert(t) {
                continue;
            }
            match self.terms.get(t) {
                Term::Dyn(t) | Term::Mode { ty: t, .. } => open.push(t),
                Term::Ref { sym, args } if self.kind(sym).is_type() => {
                    if self.access_of(sym) < than {
                        return Some(sym);
                    }
                    // The one that is written first is reported first.
                    open.extend(self.terms.list(args).iter().rev().copied());
                }
                Term::Proj { req, .. }
                    if self.kind(req).is_type() && self.access_of(req) < than =>
                {
                    return Some(req);
                }
                _ => {}
            }
        }
        None
    }
}
