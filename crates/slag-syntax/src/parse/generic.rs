//! Generic parameters and what is demanded of them.

use super::decl::Head;
use super::modifier::Owner;
use super::words::{Key, Start, Term};
use super::{NameClass, Parser};
use crate::ast::*;
use crate::token::Kind;
use slag_base::{Diag, Name};

impl Parser<'_, '_> {
    /// `__generic<T> void f() { ... }`, an older way to write `void f<T>() { ... }`.
    pub(super) fn generic_declaration(&mut self, mut head: Head) {
        if head.generic.is_some() {
            return self.second_generics();
        }
        let id = self.ast.decls.push(Decl::new(
            DeclKind::Error,
            Name::NONE,
            self.tokens[head.start].span(),
        ));
        if self.kind != Kind::Less {
            return self.unexpected(20001, "`<` and generic parameters");
        }
        self.generics(head, id);
        head.generic = Some(id);
        self.modifiers(Owner::Other);
        let first = self.members.len();
        self.declaration_after(head, None);
        // Whatever took the place of the declaration has no use for the parameters.
        if self.members.len() == first {
            self.complain(|p| {
                Diag::error(
                    30102,
                    p.span_from(head.start),
                    "`__generic` has no declaration",
                )
                .help("a type or a function has to follow")
            });
        }
    }

    fn second_generics(&mut self) {
        self.complain(|p| {
            Diag::error(30102, p.span(), "this has generic parameters already")
                .help("put all parameters into one list")
        });
        self.stop();
    }

    /// `<T, let N : int>` after a name, or nothing.
    pub(super) fn generics(&mut self, head: Head, id: DeclId) {
        if self.kind != Kind::Less {
            return;
        }
        if head.generic.is_some() {
            return self.second_generics();
        }
        let (open, from) = (self.place.at, self.members.len());
        self.advance();
        self.angles += 1;
        while !matches!(self.kind, Kind::Greater | Kind::End) {
            let start = self.place.at;
            let mut param = self.generic_param();
            param.parent = Some(id);
            param.span = self.span_from(start);
            let is_type = matches!(param.kind, DeclKind::TypeParam | DeclKind::TypePackParam);
            let class = NameClass {
                is_type,
                is_generic: false,
            };
            self.declare(param.name, class);
            let param = self.ast.decls.push(param);
            self.members.push(param);
            if !self.eat(Kind::Comma) {
                break;
            }
        }
        self.angles -= 1;
        self.close_angle(open);
        self.ast.decls[id].generics = self.take_members(from);
    }

    fn generic_param(&mut self) -> Decl {
        let named = |p: &mut Self, kind| {
            let (name, span) = (p.name(), p.span());
            p.warn_about_keyword();
            p.expect_name("the name of a generic parameter");
            Decl::new(kind, name, span)
        };
        if self.eat_word(Key::Start(Start::Let)) {
            let pack = self.eat_word(Key::Each);
            let kind = match pack {
                true => DeclKind::ValuePackParam,
                false => DeclKind::ValueParam,
            };
            let mut d = named(self, kind);
            if self.eat(Kind::Colon) {
                d.ty = Some(self.ty());
            }
            if !pack && self.eat(Kind::Assign) {
                d.init = Some(self.argument());
            }
            return d;
        }
        let pack = self.eat_word(Key::Each);
        let ends = |kind| matches!(kind, Kind::Colon | Kind::Comma | Kind::Greater);
        let is_type = !pack && (self.eat_word(Key::FuncType) || self.eat_word(Key::TypeName))
            || self.kind == Kind::Ident
                && (ends(self.next_kind(1)) || !pack && self.next_kind(1) == Kind::Assign);
        if !matches!(self.kind, Kind::Ident | Kind::Scope) {
            self.unexpected(20001, "a generic parameter");
        }
        if !is_type {
            // `int N = 3`, in the order of C++.
            let ty = self.ty();
            let kind = match pack {
                true => DeclKind::ValuePackParam,
                false => DeclKind::ValueParam,
            };
            let mut d = named(self, kind);
            d.ty = Some(ty);
            if !pack && self.eat(Kind::Assign) {
                d.init = Some(self.argument());
            }
            return d;
        }
        let kind = match pack {
            true => DeclKind::TypePackParam,
            false => DeclKind::TypeParam,
        };
        let mut d = named(self, kind);
        if self.eat(Kind::Colon) {
            let from = self.args.len();
            let base = self.ty();
            self.args.push(base);
            d.bases = self.take_args(from);
        }
        if !pack && self.eat(Kind::Assign) {
            d.init = Some(self.ty());
        }
        d
    }

    /// `: A, B` after the name of a type.
    pub(super) fn bases(&mut self, id: DeclId) {
        if !self.eat(Kind::Colon) {
            return;
        }
        let from = self.args.len();
        loop {
            let base = self.ty();
            self.args.push(base);
            if !self.eat(Kind::Comma) {
                break;
            }
        }
        self.ast.decls[id].bases = self.take_args(from);
    }

    /// All `where` clauses.
    pub(super) fn wheres(&mut self, id: DeclId) {
        let from = self.wheres.len();
        while self.word() == Key::Where {
            let has_parameters = !self.ast.decls[id].generics.is_empty()
                || self.ast.decls[id].kind == DeclKind::AssocType;
            if !has_parameters {
                self.fail(|p| {
                    Diag::error(
                        20001,
                        p.span(),
                        "`where` needs generic parameters before it",
                    )
                    .help("add them after the name: `<T>`")
                });
                break;
            }
            let start = self.place.at;
            self.advance();
            let optional = self.eat_word(Key::Optional);
            let clause = self.where_clause(start, optional);
            self.wheres.push(clause);
        }
        let wheres = self.ast.wheres.extend(self.wheres[from..].iter().copied());
        self.wheres.truncate(from);
        self.ast.decls[id].wheres = wheres;
    }

    fn where_clause(&mut self, start: usize, optional: bool) -> Where {
        let from = self.args.len();
        let word = self.word();
        let mut token = self.span();
        // The other clauses begin with a type, which could be long, so messages point to their `where`.
        let start = match word {
            Key::NonEmpty | Key::HasDiffInfo => self.place.at,
            _ => start,
        };
        let is_count = |p: &Self| {
            p.next_word(0) == Key::Term(Term::Special(Special::CountOf))
                && p.next_kind(1) == Kind::LParen
        };
        let (kind, left) = match word {
            Key::NonEmpty => (WhereKind::NonEmpty, self.where_argument(|p| p.expression())),
            Key::HasDiffInfo => {
                if optional {
                    self.complain(|p| {
                        let message = "`optional` has no meaning for `__hasDiffTypeInfo`";
                        Diag::error(30315, p.previous(), message)
                            .label(p.span(), "every type can be asked for this")
                            .fix(p.previous(), "")
                    });
                }
                (WhereKind::HasDiffInfo, self.where_argument(|p| p.ty()))
            }
            _ if is_count(self) => {
                let left = self.where_argument(|p| p.expression());
                if self.kind != Kind::EqEq {
                    self.complain(|p| {
                        let message = "the size of a pack can only be compared with `==` here";
                        Diag::error(30436, p.span(), message).help(
                            "write `where countof(T) == countof(U)`, or `where countof(T) == 2`",
                        )
                    });
                }
                self.advance();
                let right = self.argument();
                self.args.push(right);
                (WhereKind::SameCount, left)
            }
            _ if self.count_on_the_right() => {
                let left = self.shift_expression();
                self.advance();
                self.complain(|p| {
                    let message = "`countof(...)` has to stand on the left side here";
                    Diag::error(30437, p.span(), message)
                        .help("write `where countof(T) == 2`, with the pack in front")
                });
                self.shift_expression();
                (WhereKind::SameCount, left)
            }
            _ => {
                let left = self.ty();
                token = self.span();
                let kind = match self.kind {
                    Kind::Colon => {
                        while self.eat(Kind::Colon) || self.eat(Kind::Comma) {
                            let base = self.ty();
                            self.args.push(base);
                        }
                        WhereKind::Conforms
                    }
                    Kind::EqEq => {
                        self.advance();
                        let right = self.ty();
                        self.args.push(right);
                        WhereKind::Equal
                    }
                    Kind::LParen => {
                        let open = self.place.at;
                        self.advance();
                        token = self.span();
                        let source = self.inside_brackets(|p| p.ty());
                        self.args.push(source);
                        self.close(open);
                        match self.eat_word(Key::Implicit) {
                            true => WhereKind::ConvertImplicit,
                            false => WhereKind::Convert,
                        }
                    }
                    _ => {
                        self.unexpected(20001, "`:` and an interface, or `==` and a type");
                        WhereKind::Conforms
                    }
                };
                (kind, left)
            }
        };
        let right = self.take_args(from);
        let span = match word {
            Key::HasDiffInfo => token,
            _ => self.span_from(start),
        };
        Where {
            kind,
            optional,
            left,
            right,
            span,
            token,
        }
    }

    /// The word at the cursor and what stands in the parentheses after it.
    fn where_argument(&mut self, read: impl FnOnce(&mut Self) -> ExprId) -> ExprId {
        self.advance();
        let open = self.place.at;
        if self.kind != Kind::LParen {
            self.unexpected(20001, "`(`");
            return self.error_expr();
        }
        self.advance();
        let e = self.inside_brackets(read);
        self.close(open);
        e
    }

    /// Whether the clause at the cursor compares something with `countof(...)`.
    fn count_on_the_right(&self) -> bool {
        let mut depth = 0u32;
        for n in 0.. {
            match self.next_kind(n) {
                Kind::LParen | Kind::LBracket => depth += 1,
                Kind::RParen | Kind::RBracket if depth > 0 => depth -= 1,
                Kind::End | Kind::LBrace | Kind::Semi | Kind::RParen | Kind::RBracket => break,
                Kind::Ident if depth == 0 && self.next_word(n) == Key::Where => break,
                Kind::EqEq
                | Kind::BangEq
                | Kind::Greater
                | Kind::GreaterEq
                | Kind::Less
                | Kind::LessEq
                    if depth == 0 =>
                {
                    return self.next_word(n + 1) == Key::Term(Term::Special(Special::CountOf))
                        && self.next_kind(n + 2) == Kind::LParen;
                }
                _ => {}
            }
        }
        false
    }
}
