//! Which declarations can stand where.

use super::Parser;
use crate::ast::*;
use slag_base::{Diag, text};

impl Parser<'_, '_> {
    /// Reports a declaration in a place where the language does not allow it.
    pub(super) fn check_place(&mut self, id: DeclId, after_generic: bool) {
        let d = &self.ast.decls[id];
        let container = self.ast.decls[self.container].kind;
        // An `__associatedfunc` can stand in every type.
        if d.kind == DeclKind::Other && d.wheres.is_empty() {
            return;
        }
        let what = describe(d.kind);
        let (message, help) = if !allows(container, d.kind) {
            let place = match container {
                DeclKind::Scope => "a function",
                DeclKind::Module => "the outermost level",
                k => describe(k),
            };
            let help = match d.kind {
                DeclKind::Ctor => "it belongs into the type that it constructs",
                DeclKind::AssocType => {
                    "only an interface has them, and other types use 'typealias'"
                }
                DeclKind::Func if container == DeclKind::Scope => {
                    "move it out, or write a lambda: 'let f = (int x) => x + 1;'"
                }
                _ => "move it out",
            };
            (text!("{what} cannot be declared in {place}"), help)
        } else if after_generic && !can_be_generic(d.kind) {
            let message = text!("{what} cannot have generic parameters");
            (message, "remove the parameters")
        } else {
            return;
        };
        // After an error in the declaration itself, this one would only confuse.
        if self.stopped.is_none() && self.trying == 0 {
            let in_context = container == DeclKind::Scope
                && matches!(d.kind, DeclKind::Interface | DeclKind::AssocType);
            let code = if in_context { 31400 } else { 30102 };
            let whole = self.ast.wheres.slice(d.wheres).first();
            let whole = whole.filter(|_| d.kind == DeclKind::Other);
            let at = whole.map_or(d.name_span, |w| w.span);
            self.push(Diag::error(code, at, message).token(d.name_span).help(help));
        }
    }
}

/// How a message calls a kind of declaration.
fn describe(kind: DeclKind) -> &'static str {
    match kind {
        DeclKind::Namespace => "a namespace",
        DeclKind::CBuffer | DeclKind::TBuffer | DeclKind::Block => "a buffer",
        DeclKind::Struct => "a structure",
        DeclKind::Class => "a class",
        DeclKind::Interface => "an interface",
        DeclKind::Enum => "an enumeration",
        DeclKind::Extension => "an extension",
        DeclKind::TypeAlias => "a type alias",
        DeclKind::AssocType => "an associated type",
        DeclKind::Func => "a function",
        DeclKind::Ctor => "a constructor",
        DeclKind::Subscript => "a subscript",
        DeclKind::Property => "a property",
        DeclKind::Var | DeclKind::Let => "a variable",
        DeclKind::Import => "an 'import'",
        DeclKind::Include => "an '__include'",
        DeclKind::ModuleName => "the name of the module",
        DeclKind::Implementing => "an 'implementing'",
        DeclKind::Using => "a 'using'",
        DeclKind::Other => "a constraint",
        _ => "this",
    }
}

fn can_be_generic(kind: DeclKind) -> bool {
    use DeclKind as K;
    let can = matches!(
        kind,
        K::Struct
            | K::Class
            | K::Enum
            | K::Interface
            | K::Func
            | K::Ctor
            | K::TypeAlias
            | K::Extension
            | K::Subscript
    );
    can || !is_checked(kind)
}

/// Whether upstream has an opinion about where this kind of declaration may stand.
fn is_checked(kind: DeclKind) -> bool {
    use DeclKind as K;
    is_member(kind)
        || matches!(
            kind,
            K::AssocType
                | K::Extension
                | K::Implementing
                | K::Import
                | K::Include
                | K::Interface
                | K::ModuleName
                | K::Namespace
                | K::Other
                | K::Using
        )
}

/// What every type can contain.
fn is_member(kind: DeclKind) -> bool {
    use DeclKind as K;
    matches!(
        kind,
        K::Class
            | K::Ctor
            | K::Enum
            | K::Func
            | K::Let
            | K::Property
            | K::Struct
            | K::Subscript
            | K::TypeAlias
            | K::Var
    )
}

/// Whether `module` and `implementing` fit the role of the file is for the one to say who knows the role.
fn allows(container: DeclKind, kind: DeclKind) -> bool {
    use DeclKind as K;
    if !is_checked(kind) {
        return true;
    }
    match container {
        K::Extension | K::Struct | K::Class | K::Enum | K::CBuffer | K::TBuffer | K::Block => {
            is_member(kind)
        }
        K::Interface => {
            let is_requirement = matches!(kind, K::AssocType | K::Other);
            let is_type = matches!(kind, K::Struct | K::Class | K::Enum | K::TypeAlias);
            is_requirement || is_member(kind) && !is_type
        }
        K::Scope => matches!(kind, K::TypeAlias | K::Var | K::Let | K::Struct | K::Using),
        K::Module => !matches!(kind, K::AssocType | K::Ctor | K::Other),
        K::Namespace => !matches!(
            kind,
            K::AssocType | K::Ctor | K::Other | K::ModuleName | K::Implementing
        ),
        _ => true,
    }
}
