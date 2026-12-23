//! What a `dyn interface` and a `[COM]` interface may contain, and which types may conform to them.
//!
//! The values of a `dyn interface` have to fit into a box of a fixed size, and a COM interface is a table of functions whose form other programs know.

use crate::equal::constraint_at;
use crate::world::*;
use slag_base::{Diag, List, Name, Set, Span, text};
use slag_ir::{Sym, Term, TermId};
use slag_syntax::{Expr, Word};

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
            let (code, what) = match kind {
                Kind::Assoc => (33073, "an associated type"),
                Kind::Func if self.has(m, flag::HAS_GENERICS) => (33074, "a generic method"),
                Kind::Func if self.has(m, flag::MUTATING) => (33075, "a [mutating] method"),
                Kind::Func if self.is_marked(m) || self.is_trivial(m) => {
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
        for f in self.fields_of(s)? {
            let t = self.type_of(f)?;
            let (code, what) = match self.obstacle(t)? {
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
        self.interface_inside(t, false)
    }
    /// Whether a value of a [COM] interface is somewhere in a type. It is a pointer, whose uses are counted.
    pub fn holds_com(&mut self, t: TermId) -> Res<bool> {
        self.interface_inside(t, true)
    }
    fn interface_inside(&mut self, t: TermId, wants_com: bool) -> Res<bool> {
        let found = self.search_type(t, |w, t| {
            let Term::Dyn(i) = w.terms.get(t) else {
                return Ok(None);
            };
            let com = w.attrs.com;
            let is_com = w.interface_of(i).is_some_and(|s| w.has_attr(s, com));
            Ok((is_com == wants_com).then_some(()))
        })?;
        Ok(found.is_some())
    }
    /// Looks at a type and at everything that its values contain until `look` finds something.
    ///
    /// Each type is looked at once, because structs can contain the same ones very often.
    pub(crate) fn search_type<R>(
        &mut self,
        t: TermId,
        mut look: impl FnMut(&mut World, TermId) -> Res<Option<R>>,
    ) -> Res<Option<R>> {
        if self.is_endless(t)? {
            return Ok(None);
        }
        let mut seen = Set::new();
        let mut open = List::from([t]);
        while let Some(t) = open.pop() {
            if !seen.insert(t) {
                continue;
            }
            self.meter.work(1);
            if let Some(found) = look(self, t)? {
                return Ok(Some(found));
            }
            if let Some((elem, _)) = self.as_array(t) {
                open.push(elem);
                continue;
            }
            if let Some(inner) = self.optional_content(t) {
                open.push(inner);
                continue;
            }
            let Term::Ref { sym, args } = self.terms.get(t) else {
                continue;
            };
            let first = open.len();
            if sym == self.known.tuple {
                let items = self.terms.list(args).first().map(|&t| self.terms.get(t));
                if let Some(Term::Pack(items)) = items {
                    open.extend_from_slice(self.terms.list(items));
                }
            } else if self.kind(sym) == Kind::Struct && !self.magic.contains_key(&sym) {
                if let Some(b) = self.struct_base(sym)? {
                    let ty = self.type_of(b)?;
                    open.push(self.fill(ty, args)?);
                }
                for f in self.fields_of(sym)? {
                    let ty = self.type_of(f)?;
                    open.push(self.fill(ty, args)?);
                }
            }
            open[first..].reverse();
        }
        Ok(None)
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
        let found = self.search_type(t, |w, t| {
            let Term::Ref { sym, .. } = w.terms.get(t) else {
                return Ok(None);
            };
            let is_atomic = w.held_by_atomic(t).is_some();
            Ok((is_atomic || w.has_attr(sym, w.attrs.unique)).then_some(()))
        })?;
        Ok(found.is_some())
    }
    /// The type of the number in an `Atomic<T>`.
    pub(crate) fn held_by_atomic(&self, t: TermId) -> Option<TermId> {
        let Term::Ref { sym, args } = self.terms.get(t) else {
            return None;
        };
        let magic = self.magic.get(&sym).copied()?;
        let held = self.terms.list(args).first().copied();
        held.filter(|_| self.name(magic) == "atomic")
    }
    fn obstacle(&mut self, t: TermId) -> Res<Option<Obstacle>> {
        self.search_type(t, |w, t| {
            if w.as_array(t).is_some_and(|(_, len)| len == TermId::UNSIZED) {
                return Ok(Some(Obstacle::Unsized));
            }
            let Term::Ref { sym, .. } = w.terms.get(t) else {
                return Ok(None);
            };
            if w.has_attr(sym, w.attrs.unique) {
                return Ok(Some(Obstacle::Unique));
            }
            let Some(&magic) = w.magic.get(&sym) else {
                return Ok(None);
            };
            let word = w.name(magic).split(' ').next().unwrap_or("");
            let is_opaque = [
                "texture",
                "subpass",
                "sampler",
                "structured",
                "storage",
                "bytes",
                "cbuffer",
                "tbuffer",
                "accel",
                "ray_query",
                "hit_object",
            ]
            .contains(&word);
            Ok(is_opaque.then_some(Obstacle::Opaque))
        })
    }
}
