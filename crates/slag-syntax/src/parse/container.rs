//! Types, namespaces, buffers, and everything else that has members.

use super::decl::Head;
use super::modifier::Owner;
use super::words::Key;
use super::{NameClass, Parser, Place, Until};
use crate::ast::*;
use crate::token::{Kind, TokenRange};
use slag_base::{Diag, List, Name, Range, Span, text};

/// The attribute of an enumeration whose cases are visible around it.
pub(super) const UNSCOPED: &str = "UnscopedEnum";

impl Parser<'_, '_> {
    /// Reads `struct`, `class` or `enum` where a type is needed. The modifiers from `mods` on belong to it, among others.
    pub(super) fn type_declaration(&mut self, mods: usize) -> (DeclId, ExprId) {
        self.declared(Head {
            start: self.place.at,
            mods,
            generic: None,
        })
    }

    pub(super) fn declared(&mut self, head: Head) -> (DeclId, ExprId) {
        let word = self.word();
        let word_span = self.span();
        let before = self.mods.len();
        self.advance();
        let mut kind = match word {
            Key::Struct => DeclKind::Struct,
            Key::Class if self.options.hlsl => DeclKind::Struct,
            Key::Class => DeclKind::Class,
            _ => DeclKind::Enum,
        };
        if kind == DeclKind::Enum && self.word() == Key::Class {
            let name = self.cx.names.add(Word::EnumClass.text());
            self.mods.push(Modifier {
                kind: ModKind::Word(Word::EnumClass),
                name,
                data: 0,
                args: Range::EMPTY,
                span: self.span(),
            });
            self.advance();
            if self.kind == Kind::LBrace || self.kind == Kind::Colon {
                self.complain(|p| {
                    Diag::error(32001, p.previous(), "an `enum class` needs a name")
                        .help("its cases can only be reached through the name")
                });
            }
        }
        if kind == DeclKind::Struct && self.kind == Kind::LBracket {
            self.attributes_after_struct(word_span);
        }
        let (mut name, mut span) = (Name::NONE, word_span);
        if self.kind == Kind::Ident {
            (name, span) = (self.name(), self.span());
            self.advance();
        } else if kind == DeclKind::Class {
            self.unexpected(20001, "the name of the class");
        }
        if self.stopped.is_some() {
            kind = DeclKind::Error;
        }
        if name.is_none() {
            if word == Key::Enum {
                self.unscoped(span);
            }
            let text = text!("SLANG_anonymous_{}", self.unnamed);
            self.unnamed += 1;
            name = self.cx.names.add(&text);
        }
        let id = self.begin(head, kind, name, span);
        let scope = self.locals.len();
        self.generics(head, id);
        self.bases(id);
        if kind == DeclKind::Struct && self.eat(Kind::Assign) {
            self.ast.decls[id].ty = Some(self.ty());
            if self.kind != Kind::Semi {
                self.expect(Kind::Semi);
            }
        } else if kind == DeclKind::Struct && self.kind == Kind::Semi {
            // A declaration without members.
        } else {
            self.wheres(id);
            self.container_body(head, id);
        }
        self.forget(scope);
        // The variables after the `}` have the same modifiers.
        let mods = self.ast.mods.extend(self.mods[head.mods..].iter().copied());
        self.mods.truncate(before);
        let whole = self.span_from(head.start);
        let d = &mut self.ast.decls[id];
        d.mods = mods;
        d.span = whole;
        self.members.push(id);
        self.check_place(id, head.generic.is_some());
        (id, self.add(Expr::Name(name), span, span))
    }

    /// Adds the attribute that puts the cases of an enumeration into the scope around it.
    fn unscoped(&mut self, span: Span) {
        let name = self.cx.names.add(UNSCOPED);
        self.mods.push(Modifier {
            kind: ModKind::Attribute,
            name,
            data: 0,
            args: Range::EMPTY,
            span,
        });
    }

    /// `struct [attribute] S`
    fn attributes_after_struct(&mut self, word: Span) {
        let help = "write them before `struct`";
        if self.options.version >= 2026 {
            self.complain(|p| {
                Diag::error(31205, p.span(), "attributes cannot stand here")
                    .help(help)
                    .label(word, "they belong before this word")
            });
        } else if self.options.version >= 2025 {
            let d = Diag::warning(
                31204,
                self.span(),
                "attributes in this place are deprecated",
            );
            self.push(d.help(help));
        }
        self.modifiers(Owner::Other);
    }

    /// The members of a declaration, in braces.
    pub(super) fn container_body(&mut self, head: Head, id: DeclId) {
        self.resume(head.start, Until::Head);
        let open = self.place.at;
        if self.kind != Kind::LBrace {
            return self.unexpected(20001, "`{`");
        }
        let container = core::mem::replace(&mut self.container, id);
        let (from, scope) = (self.members.len(), self.locals.len());
        let angles = core::mem::take(&mut self.angles);
        self.advance();
        if self.ast.decls[id].kind == DeclKind::Enum {
            self.enum_cases(open);
        } else {
            self.declarations(Some(open));
        }
        self.angles = angles;
        self.forget(scope);
        self.container = container;
        let members = self.take_members(from);
        let end = self.here().at as u32;
        let d = &mut self.ast.decls[id];
        d.members = members;
        d.body = Some(TokenRange::new(open as u32, end));
    }

    fn enum_cases(&mut self, open: usize) {
        while !matches!(self.kind, Kind::RBrace | Kind::End) {
            let start = self.place;
            let (name, span) = (self.name(), self.span());
            self.expect_name("the name of a case");
            let mut case = Decl::new(DeclKind::EnumCase, name, span);
            case.parent = Some(self.container);
            if self.eat(Kind::Assign) {
                case.init = Some(self.argument());
            }
            case.span = self.span_from(start.at);
            // The end of the file is reported for the `{`.
            let is_next = matches!(self.kind, Kind::Comma | Kind::RBrace | Kind::End);
            if self.stopped.is_none() && !is_next {
                self.after_enum_case(open);
            }
            if self.stopped.is_some() {
                self.resume(start.at, Until::Item);
                self.step_over(start);
            }
            self.declare(case.name, NameClass::default());
            let case = self.ast.decls.push(case);
            self.members.push(case);
            self.eat(Kind::Comma);
        }
        self.close_block(open);
    }

    /// Reports what follows a case without a comma.
    fn after_enum_case(&mut self, open: usize) {
        let is_case = matches!(self.next_kind(1), Kind::Comma | Kind::RBrace | Kind::Assign);
        if self.kind == Kind::Ident && (is_case || self.starts_line()) {
            return self.complain(|p| {
                let place = p.after_previous();
                Diag::error(20001, place, "missing `,`")
                    .here("add `,` here")
                    .fix(place, ",")
            });
        }
        if self.kind != Kind::Ident {
            return self.unexpected(20001, "`,` or `}`");
        }
        self.complain(|p| {
            let message = text!("expected `,` or `}}`, found {}", p.found());
            Diag::error(20001, p.span(), message)
                .help("an `enum` contains only cases, so declare its functions in an `extension`")
        });
        // Whatever this is, it does not consist of cases.
        self.go_to(Place {
            at: open,
            half: false,
        });
        if self.braces().is_some() {
            self.go_to(Place {
                at: self.place.at - 1,
                half: false,
            });
        }
    }

    /// `namespace a::b { ... }`
    pub(super) fn namespace(&mut self, head: Head) {
        let container = self.container;
        let (from, scope) = (self.members.len(), self.locals.len());
        let mut path = List::new();
        loop {
            let id = self.begin_named(head, DeclKind::Namespace, "the name of the namespace");
            path.push(id);
            if !matches!(self.kind, Kind::Dot | Kind::Scope) {
                break;
            }
            self.advance();
            self.container = id;
        }
        self.resume(head.start, Until::Head);
        let open = self.place.at;
        if self.kind == Kind::LBrace {
            self.container = path[path.len() - 1];
            self.advance();
            self.declarations(Some(open));
        } else {
            self.unexpected(20001, "`{`");
        }
        self.forget(scope);
        let body = TokenRange::new(open as u32, self.here().at as u32);
        let span = self.span_from(head.start);
        for &id in path.iter().rev() {
            let members = self.take_members(from);
            let d = &mut self.ast.decls[id];
            d.members = members;
            d.body = Some(body);
            d.span = span;
            self.members.push(id);
        }
        self.container = container;
        let mods = self.take_mods(head.mods);
        self.ast.decls[path[0]].mods = mods;
        self.check_place(path[0], head.generic.is_some());
    }

    /// `cbuffer name : register(b0) { ... }`, and the blocks of GLSL.
    pub(super) fn buffer(&mut self, head: Head, kind: DeclKind) {
        let id = self.begin_named(head, kind, "the name of the buffer");
        self.semantics();
        self.container_body(head, id);
        let at = self.place.at;
        let is_instance = self.kind == Kind::Ident
            && match self.next_kind(1) {
                Kind::Semi => true,
                Kind::LBracket => self.options.glsl,
                _ => false,
            };
        if is_instance {
            let name = self.plain_name("a name");
            let name = self.array_suffix(at, name);
            self.ast.decls[id].init = Some(name);
            self.expect(Kind::Semi);
        }
        self.end(head, id);
    }

    /// Whether `uniform Name {`, `in Name {`, `out Name {` or `buffer` follows.
    pub(super) fn is_glsl_block(&mut self, head: Head) -> bool {
        self.word() == Key::Buffer
            || self.next_kind(1) == Kind::LBrace
                && self.mods[head.mods..].iter().any(|m| {
                    let kinds = [Word::Uniform, Word::In, Word::Out];
                    kinds.iter().any(|&w| m.kind == ModKind::Word(w))
                })
    }

    pub(super) fn glsl_block(&mut self, head: Head) {
        if self.word() == Key::Buffer {
            let (name, span) = (self.name(), self.span());
            self.advance();
            self.mods.push(Modifier {
                kind: ModKind::Word(Word::Buffer),
                name,
                data: 0,
                args: Range::EMPTY,
                span,
            });
        }
        let is_builtin = self.cx.names.get(self.name()).starts_with("gl_");
        let first = self.members.len();
        self.buffer(head, DeclKind::Block);
        if is_builtin {
            // `out gl_PerVertex { ... };` declares again what exists anyway.
            self.members.truncate(first);
        }
    }

    /// `{ get; set { ... } }`, or `;`. The accessors of a `semantic` have a type and no body.
    pub(super) fn accessors(&mut self, head: Head, id: DeclId) {
        self.resume(head.start, Until::Head);
        let typed = self.ast.decls[id].kind == DeclKind::Semantic;
        let open = self.place.at;
        if self.kind != Kind::LBrace {
            if typed {
                return self.unexpected(20003, "`{` with `get` and `set`");
            }
            self.expect(Kind::Semi);
            return;
        }
        self.advance();
        let container = core::mem::replace(&mut self.container, id);
        let from = self.members.len();
        while !matches!(self.kind, Kind::RBrace | Kind::End) {
            let start = self.place;
            let scope = self.locals.len();
            self.accessor(typed);
            self.forget(scope);
            if self.stopped.is_some() {
                self.resume(start.at, Until::End);
                self.step_over(start);
            }
        }
        self.close_block(open);
        self.container = container;
        let members = self.take_members(from);
        let end = self.here().at as u32;
        let d = &mut self.ast.decls[id];
        d.members = members;
        d.body = Some(TokenRange::new(open as u32, end));
    }

    fn accessor(&mut self, typed: bool) {
        let (start, mods) = (self.place.at, self.mods.len());
        self.modifiers(Owner::Other);
        let kind = match self.word() {
            Key::Get => DeclKind::Get,
            Key::Set => DeclKind::Set,
            Key::Ref if !typed => DeclKind::Ref,
            _ => {
                let what = match typed {
                    true => "`get` or `set`",
                    false => "`get`, `set` or `ref`",
                };
                self.unexpected(20003, what);
                return self.mods.truncate(mods);
            }
        };
        let mut d = Decl::new(kind, self.name(), self.span());
        self.advance();
        d.parent = Some(self.container);
        let id = self.ast.decls.push(d);
        if typed {
            self.expect(Kind::Colon);
            self.ast.decls[id].ty = Some(self.ty());
            self.expect(Kind::Semi);
        } else {
            if self.kind == Kind::LParen {
                self.parameters_of(id, true);
            }
            if self.kind == Kind::LBrace {
                self.ast.decls[id].body = self.braces();
            } else {
                self.expect(Kind::Semi);
            }
        }
        let mods = self.take_mods(mods);
        let span = self.span_from(start);
        let d = &mut self.ast.decls[id];
        d.mods = mods;
        d.span = span;
        self.members.push(id);
    }

    /// In an interface, either all accessors have a default implementation or none.
    pub(super) fn check_accessor_bodies(&mut self, id: DeclId) {
        if self.ast.decls[self.container].kind != DeclKind::Interface {
            return;
        }
        let members = self.ast.members(self.ast.decls[id].members);
        let without = members.iter().find(|&&m| self.ast.decls[m].body.is_none());
        let with = members.iter().find(|&&m| self.ast.decls[m].body.is_some());
        if let (Some(&without), Some(&with)) = (without, with) {
            let with = self.ast.decls[with].name_span;
            let message = "this accessor has no body, but another one has";
            let d = Diag::error(30318, self.ast.decls[without].name_span, message)
                .label(with, "this one has a default implementation")
                .help("give all accessors a body, or none");
            self.push(d);
        }
    }
}
