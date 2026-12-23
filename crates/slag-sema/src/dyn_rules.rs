//! What a `dyn interface` and a `[COM]` interface may contain, and which types may conform to them.
//!
//! The values of a `dyn interface` have to fit into a box of a fixed size, and a COM interface is a table of functions whose form other programs know.

use crate::equal::constraint_at;
use crate::world::*;
use slag_base::{Diag, List, Name, Span, text};
use slag_ir::{Sym, Term, TermId};
use slag_syntax::{Expr, Word};

/// How deeply types may be nested in each other.
const MAX_NESTED: u32 = 64;

/// What makes it impossible to copy a value into a box of a fixed size.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Obstacle {
    Unsized,
    Opaque,
    Unique,
}

impl World {
    /// The type of something that is not a variable inside of a function.
    /// It cannot depend on what a value of an interface has inside, because each use may see another value.
    pub(crate) fn outside(&mut self, ty: TermId, at: Span) -> Res<TermId> {
        let mut found = None;
        self.replace_opened(ty, &mut |_, _, interface, _| {
            found.get_or_insert(interface);
            TermId::ERROR
        })?;
        let Some(interface) = found else {
            return Ok(ty);
        };
        let interface = self.show(interface);
        self.diags.push(
            Diag::error(
                30626,
                at,
                text!("this type depends on which type a value of '{interface}' has inside, which only variables of a function can"),
            )
            .help("write a type that is always the same, such as the interface that the type conforms to"),
        );
        Ok(TermId::ERROR)
    }
    /// Checks an interface itself, and what it inherits from.
    pub(crate) fn check_interface(&mut self, s: Sym) -> Res<()> {
        self.check_value_size(s)?;
        let is_com = self.has_attr(s, self.attrs.com);
        if is_com {
            self.check_guid(s);
        }
        let is_dyn = self.is_dyn(s) && self.version_of(s) >= 2026;
        let name = text!("{}", self.sym_name(s));
        for m in List::from(self.children_of(s)) {
            let at = self.syms[m].span;
            let kind = self.kind(m);
            if kind == Kind::Base {
                let t = self.type_of(m)?;
                let Some(base) = self.interface_of(t) else {
                    continue;
                };
                let inherited = text!("{}", self.sym_name(base));
                if self.has_attr(base, self.attrs.com) && !is_com {
                    self.diags.push(
                        Diag::error(
                            31126,
                            at,
                            text!("'{name}' inherits from the [COM] interface '{inherited}', but is none itself"),
                        )
                        .help(text!("give '{name}' a [COM] attribute with a GUID of its own")),
                    );
                }
                if is_dyn && !self.is_dyn(base) {
                    self.diags.push(
                        Diag::error(
                            33077,
                            at,
                            text!("the 'dyn' interface '{name}' cannot inherit from '{inherited}', which is not 'dyn'"),
                        )
                        .help(text!("declare '{inherited}' with 'dyn interface'")),
                    );
                }
                continue;
            }
            if is_com && kind == Kind::Assoc {
                self.error(
                    31122,
                    at,
                    "a [COM] interface cannot have an associated type",
                );
            }
            if !is_dyn {
                continue;
            }
            let differentiable = self.attrs.differentiable;
            let (code, what) = match kind {
                Kind::Assoc => (33073, "an associated type"),
                Kind::Func if self.has(m, flag::HAS_GENERICS) => (33074, "a generic method"),
                Kind::Func if self.has(m, flag::MUTATING) => (33075, "a [mutating] method"),
                Kind::Func if self.has_attr(m, differentiable) => {
                    (33076, "a [Differentiable] method")
                }
                _ => continue,
            };
            self.diags.push(
                Diag::error(code, at, text!("a 'dyn' interface cannot have {what}"))
                    .help(text!("remove it, or declare '{name}' without 'dyn'")),
            );
        }
        if is_dyn && self.has(s, flag::HAS_GENERICS) {
            let at = self.syms[s].span;
            self.error(
                33072,
                at,
                text!("the 'dyn' interface '{name}' cannot have generic parameters"),
            );
        }
        Ok(())
    }
    /// Checks whether a type may say that it conforms to an interface.
    pub(crate) fn check_conforming(&mut self, s: Sym, base: Sym, interface: Sym) -> Res<()> {
        let at = self.syms[base].span;
        let i = text!("{}", self.sym_name(interface));
        if self.kind(s) == Kind::Struct && self.has_attr(interface, self.attrs.com) {
            self.error(
                31124,
                at,
                text!("a struct cannot conform to the [COM] interface '{i}'"),
            );
        }
        if !self.is_dyn(interface) {
            return Ok(());
        }
        let name = text!("{}", self.sym_name(s));
        if self.version_of(s) >= 2026 {
            if self.kind(s) == Kind::Extension {
                let ast = self.ast_of(s);
                let at = ast.decls[self.syms[s].decl]
                    .ty
                    .map_or(at, |e| ast.expr_spans[e]);
                self.diags.push(
                    Diag::error(
                        33078,
                        at,
                        text!(
                            "an extension cannot make a type conform to the 'dyn' interface '{i}'"
                        ),
                    )
                    .help("name the interface where the type is declared"),
                );
            } else if self.has(s, flag::HAS_GENERICS) {
                self.error(
                    33082,
                    at,
                    text!("the generic type '{name}' cannot conform to the 'dyn' interface '{i}'"),
                );
            }
        }
        if self.kind(s) != Kind::Struct {
            return Ok(());
        }
        for f in self.fields_of(s) {
            let t = self.type_of(f)?;
            let (code, what) = match self.obstacle(t, 0)? {
                Some(Obstacle::Unsized) => (33079, "has no size"),
                Some(Obstacle::Opaque) => (33080, "has no bits"),
                Some(Obstacle::Unique) => (33081, "cannot be copied"),
                None => continue,
            };
            let (at, field) = (self.syms[f].span, text!("{}", self.sym_name(f)));
            self.diags.push(
                Diag::error(
                    code,
                    at,
                    text!("'{name}' conforms to the 'dyn' interface '{i}', but its field '{field}' {what}"),
                )
                .help("remove the field, or declare the interface without 'dyn'"),
            );
        }
        Ok(())
    }
    /// Whether an interface asks that the types of its values are known wherever they are used.
    pub fn is_only_for_known_types(&self, interface: Sym) -> bool {
        self.has_attr(interface, self.attrs.specialize)
    }
    /// Checks something that an interface promises about a type.
    /// What it promises about the conforming type itself is a base, which decides what that type has.
    pub(crate) fn check_constraint(&mut self, s: Sym) -> Res<()> {
        let Some(claim) = self.claim(s)? else {
            return Ok(());
        };
        let d = self.syms[s];
        if self.kind(d.parent) != Kind::Interface || claim.subject != self.this_type(d.parent)? {
            return Ok(());
        }
        let ast = self.ast_of(s);
        let at = constraint_at(&ast, d.decl, d.index);
        let at = at.map_or(d.span, |(w, _)| ast.expr_spans[w.left]);
        self.diags.push(
            Diag::error(30427, at, "a constraint cannot be about 'This' itself")
                .help("write what every conforming type has to conform to as a base: 'interface IName : IBase'"),
        );
        Ok(())
    }
    /// Whether a value of an interface is somewhere in a type.
    pub fn holds_interface(&mut self, t: TermId) -> Res<bool> {
        self.interface_inside(t, false, 0)
    }
    /// Whether a value of a [COM] interface is somewhere in a type. It is a pointer, whose uses are counted.
    pub fn holds_com(&mut self, t: TermId) -> Res<bool> {
        self.interface_inside(t, true, 0)
    }
    fn interface_inside(&mut self, t: TermId, wants_com: bool, depth: u32) -> Res<bool> {
        self.meter.work(1);
        if depth > MAX_NESTED {
            return Ok(false);
        }
        if let Some((elem, _)) = self.as_array(t) {
            return self.interface_inside(elem, wants_com, depth + 1);
        }
        if let Some(inner) = self.optional_content(t) {
            return self.interface_inside(inner, wants_com, depth + 1);
        }
        let (sym, args) = match self.terms.get(t) {
            Term::Dyn(i) => {
                let com = self.attrs.com;
                let is_com = self.interface_of(i).is_some_and(|s| self.has_attr(s, com));
                return Ok(is_com == wants_com);
            }
            Term::Ref { sym, args } => (sym, args),
            _ => return Ok(false),
        };
        let mut parts = List::new();
        if sym == self.known.tuple {
            if let Some(&Term::Pack(items)) = self
                .terms
                .list(args)
                .first()
                .map(|&t| self.terms.get(t))
                .as_ref()
            {
                parts.extend_from_slice(self.terms.list(items));
            }
        } else if self.kind(sym) == Kind::Struct && !self.magic.contains_key(&sym) {
            for f in self.fields_of(sym) {
                let ty = self.type_of(f)?;
                parts.push(self.fill(ty, args)?);
            }
        }
        for p in parts {
            if self.interface_inside(p, wants_com, depth + 1)? {
                return Ok(true);
            }
        }
        Ok(false)
    }
    /// Checks an accessor that gives the place of a value.
    pub(crate) fn check_place_accessor(&mut self, s: Sym) -> Res<()> {
        let sig = self.sig(s)?;
        let t = self.sig_table[sig].result;
        let t = match self.terms.get(t) {
            Term::Mode { ty, .. } => ty,
            _ => t,
        };
        if !self.has(s, flag::LIBRARY) && self.holds_interface(t)? {
            let (at, t) = (self.syms[s].span, self.show(t));
            self.diags.push(
                Diag::error(
                    52012,
                    at,
                    text!("a 'ref' accessor cannot give a value of type '{t}', because it has a value of an interface in it"),
                )
                .help("write 'get' and 'set' instead"),
            );
        }
        Ok(())
    }
    /// An interface with a size for its values is for values whose type is not known.
    fn is_dyn(&self, interface: Sym) -> bool {
        let ast = self.ast_of(interface);
        let d = self.syms[interface].decl;
        ast.has(d, Word::Dyn) || ast.attr(d, self.attrs.value_size).is_some()
    }
    pub(crate) fn has_attr(&self, s: Sym, name: Name) -> bool {
        self.ast_of(s).attr(self.syms[s].decl, name).is_some()
    }
    fn check_guid(&mut self, s: Sym) {
        let ast = self.ast_of(s);
        let Some(m) = ast.attr(self.syms[s].decl, self.attrs.com) else {
            return;
        };
        let Some(Expr::Str(n)) = ast.args(m.args).first().map(|&e| ast.exprs[e]) else {
            return;
        };
        let guid = text!("{}", self.name(n));
        let lengths = guid.split('-').map(|part| part.len());
        let is_guid =
            lengths.eq([8, 4, 4, 4, 12]) && guid.chars().all(|c| c == '-' || c.is_ascii_hexdigit());
        if !is_guid {
            self.diags.push(
                Diag::error(31123, m.span, text!("'{guid}' is no GUID"))
                    .token(Span::at(m.span.start, self.name(m.name).len()))
                    .help(
                        "write 32 hexadecimal digits as in '01234567-89ab-cdef-0123-456789abcdef'",
                    ),
            );
        }
    }
    /// Whether a value has to stay where it is, because a copy of it would be something else.
    pub fn is_unique(&mut self, t: TermId) -> Res<bool> {
        self.unique_inside(t, 0)
    }
    fn unique_inside(&mut self, t: TermId, depth: u32) -> Res<bool> {
        self.meter.work(1);
        if depth > MAX_NESTED {
            return Ok(false);
        }
        if let Some((elem, _)) = self.as_array(t) {
            return self.unique_inside(elem, depth + 1);
        }
        let Term::Ref { sym, args } = self.terms.get(t) else {
            return Ok(false);
        };
        if self.has_attr(sym, self.attrs.unique) {
            return Ok(true);
        }
        if let Some(&magic) = self.magic.get(&sym) {
            return Ok(self.name(magic) == "atomic");
        }
        if self.kind(sym) != Kind::Struct {
            return Ok(false);
        }
        for f in self.fields_of(sym) {
            let ty = self.type_of(f)?;
            let ty = self.fill(ty, args)?;
            if self.unique_inside(ty, depth + 1)? {
                return Ok(true);
            }
        }
        Ok(false)
    }
    fn obstacle(&mut self, t: TermId, depth: u32) -> Res<Option<Obstacle>> {
        self.meter.work(1);
        // A type that contains itself is reported where it is declared.
        if depth > MAX_NESTED {
            return Ok(None);
        }
        if let Some((elem, len)) = self.as_array(t) {
            return match len == TermId::UNSIZED {
                true => Ok(Some(Obstacle::Unsized)),
                false => self.obstacle(elem, depth + 1),
            };
        }
        let Term::Ref { sym, args } = self.terms.get(t) else {
            return Ok(None);
        };
        if self.has_attr(sym, self.attrs.unique) {
            return Ok(Some(Obstacle::Unique));
        }
        if let Some(&magic) = self.magic.get(&sym) {
            let word = self.name(magic).split(' ').next().unwrap_or("");
            let is_opaque = [
                "texture",
                "sampler",
                "structured",
                "bytes",
                "cbuffer",
                "tbuffer",
                "accel",
                "ray_query",
            ]
            .contains(&word);
            return Ok(is_opaque.then_some(Obstacle::Opaque));
        }
        if self.kind(sym) != Kind::Struct {
            return Ok(None);
        }
        for f in self.fields_of(sym) {
            let ty = self.type_of(f)?;
            let ty = self.fill(ty, args)?;
            let found = self.obstacle(ty, depth + 1)?;
            if found.is_some() {
                return Ok(found);
            }
        }
        Ok(None)
    }
}
