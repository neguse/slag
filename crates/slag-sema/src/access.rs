//! Who may use a declaration.

use crate::world::*;
use slag_base::List;
use slag_ir::{ListId, Sym};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) enum Access {
    /// Only what is inside of the same type or an extension of it, or of the same namespace.
    Private,
    /// Everything in the same module.
    Internal,
    Public,
}

impl World {
    pub(crate) fn access_of(&self, s: Sym) -> Access {
        let mut s = s;
        while self.kind(s).is_accessor() || self.kind(s) == Kind::Case {
            s = self.syms[s].parent;
        }
        let d = &self.syms[s];
        for (flag, access) in [
            (flag::PUBLIC | flag::LIBRARY, Access::Public),
            (flag::INTERNAL, Access::Internal),
            (flag::PRIVATE, Access::Private),
        ] {
            if d.flags & flag != 0 {
                return access;
            }
        }
        let version = self.version_of(s);
        let parent = self.kind(d.parent);
        // An extension does not hand its access on.
        let in_type = matches!(parent, Kind::Struct | Kind::Class | Kind::Enum);
        if parent == Kind::Interface || in_type && version >= 2026 {
            return self.access_of(d.parent);
        }
        let module = &self.modules[self.units[d.unit].module];
        if version <= 2018 || module.is_public || matches!(d.kind, Kind::Namespace | Kind::Module) {
            Access::Public
        } else {
            Access::Internal
        }
    }
    /// Whether code in a scope may use a declaration.
    pub(crate) fn is_visible(&mut self, s: Sym, scope: Sym, unit: UnitId) -> Res<bool> {
        let access = self.access_of(s);
        if access == Access::Public {
            return Ok(true);
        }
        if access == Access::Internal {
            return Ok(self.module_of(s) == self.units[unit].module);
        }
        let around = self.enclosing(self.syms[s].parent, |k| {
            matches!(k, Kind::Namespace | Kind::Module) || k.has_members()
        });
        let Some(around) = around else {
            return Ok(false);
        };
        let mut scopes = List::new();
        let mut at = scope;
        while !at.is_none() {
            if at == around {
                return Ok(true);
            }
            scopes.push(at);
            at = self.syms[at].parent;
        }
        // A type and its extensions see the private members of each other.
        let owner = self.extended(around)?;
        for s in scopes {
            if self.extended(s)? == owner && !owner.is_none() {
                return Ok(true);
            }
        }
        Ok(false)
    }
    /// Whether an interface that code in a scope may use asks the type for a member with this name.
    ///
    /// Everybody can get to such a member through the interface, so its own access hides nothing.
    /// Functions need no such question, because the one of the interface is a candidate itself.
    pub(crate) fn is_promised(&mut self, s: Sym, scope: Sym, unit: UnitId) -> Res<bool> {
        let (owner, name) = (self.syms[s].parent, self.syms[s].name);
        if !self.kind(owner).has_members() || self.kind(owner) == Kind::Interface {
            return Ok(false);
        }
        let (cx, ty) = (self.generics(owner)?, self.this_type(owner)?);
        for f in self.facets(cx, ty)?.iter() {
            if self.kind(f.scope) != Kind::Interface {
                continue;
            }
            for r in List::from(self.named_in(f.scope, name)) {
                if self.is_visible(r, scope, unit)? {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }
    /// The declaration of a type, or of the type that an extension extends.
    fn extended(&mut self, s: Sym) -> Res<Sym> {
        Ok(match self.kind(s) {
            Kind::Struct | Kind::Class | Kind::Interface | Kind::Enum => s,
            Kind::Extension => {
                let t = self.type_of(s)?;
                self.head(t).map_or(Sym::NONE, |(s, _): (Sym, ListId)| s)
            }
            _ => Sym::NONE,
        })
    }
}
