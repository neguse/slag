//! Types, and the declarators that surround a name with parts of a type.

use super::modifier::Owner;
use super::words::{Key, Start, Term};
use super::{Guess, Nesting, Parser};
use crate::ast::*;
use crate::token::Kind;
use slag_base::{Diag, List, Name, Range, Span, text};

/// What a declarator does to the type before it.
pub(super) enum Wrap {
    Pointer(Span),
    Array { length: Option<ExprId>, span: Span },
}

/// The name in the middle of a declarator.
#[derive(Clone, Copy, Default)]
pub(super) struct Declarator {
    pub(super) name: Name,
    pub(super) span: Span,
    /// Whether it is the sign after `operator`.
    pub(super) is_operator: bool,
}

impl Parser<'_, '_> {
    pub(super) fn ty(&mut self) -> ExprId {
        self.type_or_struct(false)
    }

    /// A type. `struct S { ... }` is one only where `typedef` allows it.
    pub(super) fn type_or_struct(&mut self, may_declare: bool) -> ExprId {
        if !self.enter(Nesting::Expression) {
            return self.error_expr();
        }
        let start = self.place.at;
        let ty = self.type_with_suffix(may_declare);
        let ty = self.and_types(start, ty);
        self.leave(Nesting::Expression);
        ty
    }

    /// `& B & C` after a type.
    pub(super) fn and_types(&mut self, start: usize, mut ty: ExprId) -> ExprId {
        while self.eat(Kind::Amp) {
            let right = self.type_with_suffix(false);
            ty = self.add_from(
                start,
                Expr::Binary {
                    op: BinaryOp::BitAnd,
                    left: ty,
                    right,
                },
            );
        }
        ty
    }

    fn type_with_suffix(&mut self, may_declare: bool) -> ExprId {
        let (start, mods) = (self.place.at, self.mods.len());
        self.modifiers(Owner::Other);
        let mut ty = self.simple_type(may_declare);
        if self.mods.len() > mods {
            let mods = self.take_mods(mods);
            ty = self.modified_type(mods, ty);
        }
        self.type_suffix(start, ty)
    }

    /// `[3]` and `*` after a type.
    pub(super) fn type_suffix(&mut self, start: usize, mut ty: ExprId) -> ExprId {
        loop {
            ty = self.array_suffix(start, ty);
            if !self.eat(Kind::Star) {
                return ty;
            }
            ty = self.add_from(start, Expr::PtrType(ty));
        }
    }

    pub(super) fn array_suffix(&mut self, start: usize, mut ty: ExprId) -> ExprId {
        while self.kind == Kind::LBracket {
            let length = self.array_length();
            let from = self.args.len();
            self.args.extend(length);
            let args = self.take_args(from);
            ty = self.add_from(start, Expr::Index { base: ty, args });
        }
        ty
    }

    /// `[length]` or `[]`.
    fn array_length(&mut self) -> Option<ExprId> {
        let open = self.place.at;
        self.advance();
        let length =
            (self.kind != Kind::RBracket).then(|| self.inside_brackets(|p| p.expression()));
        self.close(open);
        length
    }

    /// A type without `[]`, `*` and `&` after it.
    pub(super) fn simple_type(&mut self, may_declare: bool) -> ExprId {
        let start = self.place.at;
        match self.word() {
            Key::Unsigned | Key::Signed if self.options.hlsl => return self.signed_type(),
            _ if !self.options.hlsl && self.is_type_of_c() => return self.type_of_c(),
            Key::Struct | Key::Class | Key::Enum => return self.declared_type(may_declare),
            // What is repeated is a type here, so `<` starts arguments in it too.
            Key::Expand if self.next_kind(1) == Kind::Ident => {
                self.advance();
                let pattern = self.simple_type(false);
                return self.add_from(start, Expr::Expand(pattern));
            }
            Key::Each if self.next_kind(1) == Kind::Ident => {
                self.advance();
                let pack = self.simple_type(false);
                return self.add_from(start, Expr::Each(pack));
            }
            Key::Expand
            | Key::Each
            | Key::Term(Term::Special(
                Special::First
                | Special::Last
                | Special::TrimFirst
                | Special::TrimLast
                | Special::ShapeConcat
                | Special::ShapePermute
                | Special::ShapeSwap
                | Special::ShapeReduce
                | Special::PackBranch
                | Special::FuncAsType,
            )) => {
                let ty = self.prefix();
                return self.type_path(start, ty);
            }
            Key::FuncType => {
                self.advance();
                return self.function_type(start);
            }
            _ => {}
        }
        if self.kind == Kind::Invalid {
            self.advance();
            return self.add_from(start, Expr::Error);
        }
        let global = self.eat(Kind::Scope);
        let name = self.name();
        let is_this = self.word() == Key::ThisType && self.local(name).is_none();
        let at_statement = self.word().starts_statement() && self.starts_line();
        if self.kind != Kind::Ident || at_statement {
            self.unexpected(20001, "a type");
            return self.error_expr();
        }
        self.advance();
        let ty = match (global, is_this) {
            (true, _) => Expr::GlobalName(name),
            (_, true) => Expr::ThisType,
            _ => Expr::Name(name),
        };
        let ty = self.add_from(start, ty);
        self.type_path(start, ty)
    }

    /// `<args>`, `::name` and `.name` after a type. In a type, `<` always starts arguments.
    fn type_path(&mut self, start: usize, mut ty: ExprId) -> ExprId {
        loop {
            let via = match self.kind {
                Kind::Less => {
                    ty = self.generic_args(start, ty);
                    continue;
                }
                Kind::Scope => Via::Scope,
                Kind::Dot => Via::Dot,
                _ => return ty,
            };
            let at = self.span().start;
            self.advance();
            let (name, token) = (self.name(), self.span());
            if !self.expect_name("the name of a type") {
                return ty;
            }
            let member = Expr::Member {
                base: ty,
                name,
                via,
                at,
            };
            ty = self.add_with(start, token, member);
        }
    }

    /// `functype (A, B) -> C`
    fn function_type(&mut self, start: usize) -> ExprId {
        let (open, from) = (self.place.at, self.args.len());
        if self.kind != Kind::LParen {
            self.unexpected(20001, "'(' with the types of the parameters");
            return self.error_expr();
        }
        self.advance();
        while !matches!(self.kind, Kind::RParen | Kind::End) {
            let param = self.inside_brackets(|p| p.ty());
            self.args.push(param);
            if !self.eat(Kind::Comma) {
                break;
            }
        }
        self.close(open);
        let params = self.take_args(from);
        if !self.expect(Kind::Arrow) {
            return self.error_expr();
        }
        let result = self.ty();
        self.add_from(start, Expr::FuncType { params, result })
    }

    /// Whether a type of several words follows. One word alone can be a name of the program.
    pub(super) fn is_type_of_c(&mut self) -> bool {
        let is_first = ["unsigned", "signed", "long", "short"].contains(&self.word_of_c(0));
        is_first
            && ["int", "char", "short", "long"].contains(&self.word_of_c(1))
            && self.class_of(self.name()).is_none()
    }
    fn word_of_c(&self, n: usize) -> &str {
        match self.next(n) {
            Some(t) if t.kind == Kind::Ident => self.cx.names.get(t.text),
            _ => "",
        }
    }

    /// Reports `unsigned int` outside of HLSL, and reads it as the type that is meant.
    fn type_of_c(&mut self) -> ExprId {
        let start = self.place.at;
        let (mut size, mut is_unsigned) = ("", false);
        loop {
            match self.word_of_c(0) {
                "unsigned" => is_unsigned = true,
                "signed" | "int" => {}
                "char" => size = "8_t",
                "short" => size = "16_t",
                "long" => size = "64_t",
                _ => break,
            }
            self.advance();
        }
        let meant = text!("{}int{size}", if is_unsigned { "u" } else { "" });
        let span = self.span_from(start);
        self.complain(|_| {
            let message = text!("Slang writes this type as '{meant}'");
            Diag::error(20001, span, message).fix(span, meant.clone())
        });
        let name = self.cx.names.add(&meant);
        self.add_from(start, Expr::Name(name))
    }

    /// `unsigned int` of HLSL.
    fn signed_type(&mut self) -> ExprId {
        let start = self.place.at;
        let signed = self.word() == Key::Signed;
        self.advance();
        let mut supported = true;
        while let "int" | "char" | "short" | "long" = self.cx.names.get(self.name()) {
            supported &= self.cx.names.get(self.name()) == "int";
            self.advance();
        }
        let span = self.span_from(start);
        let first = self.tokens[start].span();
        if !supported {
            let d = Diag::error(20022, span, "HLSL has no type of this name")
                .token(first)
                .help("use a type with a size in its name, such as 'uint16_t' or 'int64_t'");
            self.push(d);
            return self.add_from(start, Expr::Error);
        }
        if signed {
            let d = Diag::error(
                20021,
                span,
                "HLSL has no 'signed'; integers are signed anyway",
            )
            .token(first)
            .here("write 'int'")
            .fix(span, "int");
            self.push(d);
        }
        let int = self.cx.names.add("int");
        let base = self.add_from(start, Expr::Name(int));
        let word = if signed { Word::Signed } else { Word::Unsigned };
        let name = self.cx.names.add(word.text());
        let mods = self.ast.mods.extend([Modifier {
            kind: ModKind::Word(word),
            name,
            data: 0,
            args: Range::EMPTY,
            span,
        }]);
        self.add_from(start, Expr::ModType { mods, base })
    }

    /// A structure or enumeration that is declared where a type is needed.
    fn declared_type(&mut self, allowed: bool) -> ExprId {
        let (mods, members) = (self.mods.len(), self.members.len());
        if !matches!(self.next_kind(1), Kind::Ident | Kind::LBrace) {
            self.unexpected(20001, "a type");
            return self.error_expr();
        }
        if !allowed {
            self.complain(|p| {
                Diag::error(30102, p.span(), "a type cannot be declared here")
                    .help("declare it before, and use its name here")
            });
        }
        let ty = self.type_declaration(mods).1;
        if !allowed {
            self.members.truncate(members);
        }
        ty
    }

    // Declarators.

    /// `*a[3]`, with the parts around the name in the order in which they apply, last one first.
    pub(super) fn declarator(&mut self, wraps: &mut List<Wrap>, may_be_empty: bool) -> Declarator {
        let stars = self.place.at;
        while self.eat(Kind::Star) {}
        let stars = stars..self.here().at;
        let mut found = Declarator {
            span: self.span(),
            ..Declarator::default()
        };
        match self.kind {
            Kind::Ident => found = self.declared_name(),
            Kind::LParen => {
                if self.enter(Nesting::Expression) {
                    let open = self.place.at;
                    self.advance();
                    found = self.declarator(wraps, may_be_empty);
                    self.close(open);
                    self.leave(Nesting::Expression);
                }
            }
            _ if may_be_empty => {}
            _ => self.unexpected(20001, "a name"),
        }
        while self.kind == Kind::LBracket {
            let start = self.place.at;
            let length = self.array_length();
            let span = self.span_from(start);
            wraps.push(Wrap::Array { length, span });
        }
        if self.options.dialect.annotations {
            self.skip_annotation();
        }
        for at in stars.rev() {
            wraps.push(Wrap::Pointer(self.tokens[at].span()));
        }
        found
    }
    /// Goes past `<string name = "x";>`. A `;` before the `>` tells it from the parameters of a generic function.
    fn skip_annotation(&mut self) {
        let is_generic =
            self.next_word(1) == Key::Start(Start::Let) || self.next_kind(2) == Kind::Colon;
        if self.kind != Kind::Less || is_generic {
            return;
        }
        let ends = |k| matches!(k, Kind::Greater | Kind::End);
        let mut inside = (1..).map(|n| self.next_kind(n)).take_while(|&k| !ends(k));
        if !inside.any(|k| k == Kind::Semi) {
            return;
        }
        while !ends(self.kind) {
            self.advance();
        }
        self.expect(Kind::Greater);
    }

    /// The type of the name inside of a declarator.
    pub(super) fn wrap_type(&mut self, mut ty: ExprId, wraps: &mut List<Wrap>) -> ExprId {
        while let Some(wrap) = wraps.pop() {
            let (before, token) = (self.span_of(ty), self.ast.expr_tokens[ty]);
            ty = match wrap {
                Wrap::Pointer(span) => self.add(Expr::PtrType(ty), before.to(span), token),
                Wrap::Array { length, span } => {
                    let from = self.args.len();
                    self.args.extend(length);
                    let args = self.take_args(from);
                    self.add(Expr::Index { base: ty, args }, before.to(span), token)
                }
            };
        }
        ty
    }

    /// An identifier, or `operator` and its sign.
    pub(super) fn declared_name(&mut self) -> Declarator {
        if self.word() == Key::Operator {
            return self.operator_name();
        }
        let (name, span) = (self.name(), self.span());
        self.warn_about_keyword();
        self.expect_name("a name");
        Declarator {
            name,
            span,
            is_operator: false,
        }
    }

    /// Reports a name that is also a keyword, which is allowed.
    pub(super) fn warn_about_keyword(&mut self) {
        if matches!(
            self.word(),
            Key::Struct | Key::Class | Key::Enum | Key::Start(Start::Typedef | Start::TypeAlias)
        ) {
            let d = Diag::warning(
                20103,
                self.span(),
                text!("{} is a keyword and a confusing name", self.found()),
            )
            .help("choose another name, because this one cannot be used where a type may start");
            self.push(d);
        }
    }

    /// Messages about the function point at the sign, as upstream does. The word in front of it is the same for all of them.
    fn operator_name(&mut self) -> Declarator {
        self.advance();
        let start = self.place.at;
        let sign = self.kind;
        let mut text = sign.text();
        match sign {
            Kind::Plus | Kind::Minus | Kind::Star | Kind::Slash | Kind::Percent => {}
            Kind::Bang | Kind::Tilde | Kind::Shl | Kind::Shr | Kind::EqEq | Kind::BangEq => {}
            Kind::Greater | Kind::Less | Kind::GreaterEq | Kind::LessEq => {}
            Kind::AmpAmp | Kind::PipePipe | Kind::Caret | Kind::Amp | Kind::Pipe => {}
            Kind::PlusPlus | Kind::MinusMinus | Kind::Comma | Kind::Assign => {}
            Kind::PlusEq | Kind::MinusEq | Kind::StarEq | Kind::SlashEq | Kind::PercentEq => {}
            Kind::ShlEq | Kind::ShrEq | Kind::PipeEq | Kind::AmpEq | Kind::CaretEq => {}
            Kind::LParen if self.next_kind(1) == Kind::RParen => {
                self.advance();
                text = "()";
            }
            Kind::Question if self.next_kind(1) == Kind::Colon => {
                self.advance();
                text = "?:";
            }
            _ => {
                self.fail(|p| {
                    Diag::error(
                        20008,
                        p.span(),
                        text!("{} is not an operator that can be defined", p.found()),
                    )
                    .help("write 'operator' and one of the signs of the language, such as 'operator+'")
                });
                return Declarator::default();
            }
        }
        self.advance();
        Declarator {
            name: self.cx.names.add(text),
            span: self.span_from(start),
            is_operator: true,
        }
    }

    /// Reads the type at the start of a statement, if the statement is a declaration.
    ///
    /// Any two names in a row are one, which is how upstream decides.
    /// So `a * b;` declares a pointer, whatever `a` is.
    pub(super) fn declared_type_ahead(&mut self) -> Option<ExprId> {
        self.attempt(Guess::Declaration, |p| {
            let start = p.place.at;
            let ty = p.simple_type(false);
            let ty = p.array_suffix(start, ty);
            if p.kind == Kind::Ident {
                return Some(ty);
            }
            // The `*` belongs to the declarator and not to the type, so it is only looked at.
            let place = p.place;
            p.type_suffix(start, ty);
            let declares = p.kind == Kind::Ident;
            p.go_to(place);
            declares.then_some(ty)
        })
    }
}
