//! Expressions.

use super::decl::SUBSCRIPT;
use super::modifier::Owner;
use super::words::{Key, Start, Term};
use super::{Guess, NameClass, Nesting, Parser, closer_of};
use crate::ast::*;
use crate::literal::{self, FloatProblem};
use crate::token::{Kind, flags};
use slag_base::{Diag, Diags, List, Name, Range, Text, text};

/// How tightly an operator binds, from the loosest to the tightest.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Level {
    Comma,
    Assign,
    Select,
    Or,
    And,
    BitOr,
    BitXor,
    BitAnd,
    Equality,
    Comparison,
    Shift,
    Sum,
    Product,
}

#[derive(Clone, Copy)]
enum Infix {
    Binary(BinaryOp),
    Assign(Option<BinaryOp>),
    Select,
    Is,
    As,
}

impl Parser<'_, '_> {
    /// An expression that may contain commas.
    pub(super) fn expression(&mut self) -> ExprId {
        self.expression_at(Level::Comma)
    }

    /// An expression that ends at a comma: an argument or an initial value.
    pub(super) fn argument(&mut self) -> ExprId {
        self.expression_at(Level::Assign)
    }

    /// An expression that ends at a comparison, as on the left side of `countof(T) == n`.
    pub(super) fn shift_expression(&mut self) -> ExprId {
        self.expression_at(Level::Shift)
    }

    fn expression_at(&mut self, level: Level) -> ExprId {
        let left = self.prefix();
        self.infix(left, level)
    }

    fn infix_operator(&mut self) -> Option<(Level, Infix)> {
        use BinaryOp as B;
        let binary = |level, op| Some((level, Infix::Binary(op)));
        let assign = |op| Some((Level::Assign, Infix::Assign(op)));
        match self.kind {
            Kind::Comma => binary(Level::Comma, B::Comma),
            Kind::Assign => assign(None),
            Kind::PlusEq => assign(Some(B::Add)),
            Kind::MinusEq => assign(Some(B::Sub)),
            Kind::StarEq => assign(Some(B::Mul)),
            Kind::SlashEq => assign(Some(B::Div)),
            Kind::PercentEq => assign(Some(B::Rem)),
            Kind::ShlEq => assign(Some(B::Shl)),
            Kind::ShrEq => assign(Some(B::Shr)),
            Kind::AmpEq => assign(Some(B::BitAnd)),
            Kind::PipeEq => assign(Some(B::BitOr)),
            Kind::CaretEq => assign(Some(B::BitXor)),
            Kind::Question => Some((Level::Select, Infix::Select)),
            Kind::PipePipe => binary(Level::Or, B::Or),
            Kind::AmpAmp => binary(Level::And, B::And),
            Kind::Pipe => binary(Level::BitOr, B::BitOr),
            Kind::Caret => binary(Level::BitXor, B::BitXor),
            Kind::Amp => binary(Level::BitAnd, B::BitAnd),
            Kind::EqEq => binary(Level::Equality, B::Eq),
            Kind::BangEq => binary(Level::Equality, B::Ne),
            Kind::Less => binary(Level::Comparison, B::Lt),
            Kind::LessEq => binary(Level::Comparison, B::Le),
            Kind::Greater if self.angles == 0 => binary(Level::Comparison, B::Gt),
            Kind::GreaterEq if self.angles == 0 => binary(Level::Comparison, B::Ge),
            Kind::Shl => binary(Level::Shift, B::Shl),
            Kind::Shr if self.angles == 0 => binary(Level::Shift, B::Shr),
            Kind::Plus => binary(Level::Sum, B::Add),
            Kind::Minus => binary(Level::Sum, B::Sub),
            Kind::Star => binary(Level::Product, B::Mul),
            Kind::Slash => binary(Level::Product, B::Div),
            Kind::Percent => binary(Level::Product, B::Rem),
            Kind::Ident => match self.word() {
                Key::Is => Some((Level::Comparison, Infix::Is)),
                Key::As => Some((Level::Comparison, Infix::As)),
                _ => None,
            },
            _ => None,
        }
    }

    /// Reads all operators that bind at least as tightly as `level`, with what follows them.
    fn infix(&mut self, mut left: ExprId, level: Level) -> ExprId {
        // Assignments nest to the right, so every one of them is a call of this function inside of another.
        if self.infix_operator().is_none_or(|(l, _)| l < level) || !self.enter(Nesting::Expression)
        {
            return left;
        }
        while let Some((own, operator)) = self.infix_operator()
            && own >= level
        {
            let token = self.span();
            self.advance();
            let e = match operator {
                Infix::Is => Expr::Is {
                    value: left,
                    ty: self.ty(),
                },
                Infix::As => Expr::As {
                    value: left,
                    ty: self.ty(),
                },
                Infix::Select => {
                    let yes = self.expression_at(Level::Select);
                    self.expect(Kind::Colon);
                    let no = self.expression_at(Level::Select);
                    Expr::Select {
                        cond: left,
                        yes,
                        no,
                    }
                }
                Infix::Binary(op) => Expr::Binary {
                    op,
                    left,
                    right: self.right_side(own),
                },
                Infix::Assign(op) => Expr::Assign {
                    op,
                    left,
                    right: self.right_side(own),
                },
            };
            let span = self.span_of(left).to(self.previous());
            left = self.add(e, span, token);
        }
        self.leave(Nesting::Expression);
        left
    }

    fn right_side(&mut self, own: Level) -> ExprId {
        let mut right = self.prefix();
        while let Some((next, _)) = self.infix_operator()
            && (next > own || next == own && own == Level::Assign)
        {
            right = self.infix(right, next);
        }
        right
    }

    /// Everything that binds more tightly than an operator between two values.
    pub(super) fn prefix(&mut self) -> ExprId {
        if !self.enter(Nesting::Expression) {
            return self.error_expr();
        }
        let e = self.prefix_inside();
        self.leave(Nesting::Expression);
        e
    }

    fn prefix_inside(&mut self) -> ExprId {
        let start = self.place.at;
        let op = match self.kind {
            Kind::Bang => UnaryOp::Not,
            Kind::Tilde => UnaryOp::BitNot,
            Kind::Plus => UnaryOp::Plus,
            Kind::Minus => UnaryOp::Neg,
            Kind::PlusPlus => UnaryOp::PreInc,
            Kind::MinusMinus => UnaryOp::PreDec,
            Kind::Star => UnaryOp::Deref,
            Kind::Amp => UnaryOp::AddressOf,
            Kind::Ident => return self.word_prefix(),
            _ => return self.postfix_expression(),
        };
        self.advance();
        let arg = self.prefix();
        // A number with a sign counts as one number.
        let is_number = matches!(self.ast.exprs[arg], Expr::Int(..) | Expr::Float(..))
            && matches!(op, UnaryOp::Neg | UnaryOp::Plus | UnaryOp::BitNot);
        let token = match is_number {
            true => self.ast.expr_tokens[arg],
            false => self.tokens[start].span(),
        };
        self.add_with(start, token, Expr::Unary { op, arg })
    }

    /// The prefix forms that start with a word that nobody can hide.
    fn word_prefix(&mut self) -> ExprId {
        let start = self.place.at;
        match self.word() {
            Key::New => {
                self.advance();
                let base = self.atom();
                let ty = self.postfix(start + 1, base, false);
                let args = if self.kind == Kind::LParen {
                    self.call_args()
                } else {
                    Range::EMPTY
                };
                let e = self.add_from(start, Expr::New { ty, args });
                self.postfix(start, e, true)
            }
            Key::SpirvAsm => self.spirv_asm(),
            Key::Expand if !self.is_declared() => {
                self.advance();
                let pattern = self.argument();
                self.add_from(start, Expr::Expand(pattern))
            }
            Key::Each if !self.is_declared() => {
                self.advance();
                let pack = self.postfix_expression();
                self.add_from(start, Expr::Each(pack))
            }
            _ => self.postfix_expression(),
        }
    }

    /// Whether the name at the cursor is one that the user has declared.
    fn is_declared(&mut self) -> bool {
        let name = self.name();
        self.class_of(name).is_some()
    }

    pub(super) fn postfix_expression(&mut self) -> ExprId {
        let start = self.place.at;
        let atom = self.atom();
        self.postfix(start, atom, true)
    }

    pub(super) fn postfix(&mut self, start: usize, mut e: ExprId, may_call: bool) -> ExprId {
        loop {
            let token = self.span();
            let via = match self.kind {
                Kind::PlusPlus | Kind::MinusMinus => {
                    let op = match self.kind {
                        Kind::PlusPlus => UnaryOp::PostInc,
                        _ => UnaryOp::PostDec,
                    };
                    self.advance();
                    e = self.add_with(start, token, Expr::Unary { op, arg: e });
                    continue;
                }
                Kind::LBracket => {
                    let args = self.call_args();
                    e = self.add_with(start, token, Expr::Index { base: e, args });
                    continue;
                }
                Kind::LParen if may_call => {
                    let args = self.call_args();
                    e = self.add_with(start, token, Expr::Call { func: e, args });
                    continue;
                }
                // A `*` with nothing behind it that could be a factor makes a pointer type.
                Kind::Star
                    if matches!(
                        self.next_kind(1),
                        Kind::Comma
                            | Kind::RParen
                            | Kind::Greater
                            | Kind::Shr
                            | Kind::Colon
                            | Kind::Semi
                            | Kind::LBracket
                            | Kind::Star
                            | Kind::Dot
                    ) =>
                {
                    e = self.type_suffix(start, e);
                    continue;
                }
                Kind::Scope => Via::Scope,
                Kind::Dot => Via::Dot,
                Kind::Arrow => Via::Arrow,
                _ => return e,
            };
            let at = self.span().start;
            self.advance();
            let token = self.span();
            let name = match via {
                // `A::__subscript::get` is one of the functions behind `[]`.
                Via::Scope
                    if self.next_kind(1) == Kind::Scope
                        && self.word() == Key::Start(Start::Subscript) =>
                {
                    self.advance();
                    self.cx.names.add(SUBSCRIPT)
                }
                Via::Scope => {
                    let name = self.name();
                    self.expect_name("the name of a member");
                    name
                }
                _ => self.declared_name_of_member(),
            };
            let base = e;
            let member = Expr::Member {
                base,
                name,
                via,
                at,
            };
            e = self.add_with(start, token, member);
            e = self.maybe_generic(start, e);
        }
    }

    fn declared_name_of_member(&mut self) -> Name {
        if self.word() == Key::Operator {
            return self.declared_name().name;
        }
        let name = self.name();
        self.expect_name("the name of a member");
        name
    }

    /// `(a, b)` or `[a, b]`, where a comma may stand at the end.
    fn call_args(&mut self) -> Range<ArgId> {
        let from = self.args.len();
        self.arguments();
        self.take_args(from)
    }

    /// Reads arguments with their brackets to the end of `args`.
    pub(super) fn arguments(&mut self) {
        let open = self.place.at;
        let closer = closer_of(self.kind);
        self.advance();
        self.inside_brackets(|p| {
            while p.kind != closer && p.kind != Kind::End {
                let arg = p.argument();
                p.args.push(arg);
                if !p.eat(Kind::Comma) && !p.misses_comma(closer) {
                    break;
                }
            }
        });
        self.close(open);
    }

    /// Reports `f(a b)`. The list goes on when the result is true.
    fn misses_comma(&mut self, closer: Kind) -> bool {
        let starts_value = matches!(
            self.kind,
            Kind::Ident | Kind::Int | Kind::Float | Kind::Str | Kind::Char
        );
        if !starts_value || self.trying > 0 {
            return false;
        }
        // Without its end, the list may have ended before this value.
        let mut depth = 0u32;
        for n in 0.. {
            match self.next_kind(n) {
                Kind::End | Kind::Semi => return false,
                Kind::LParen | Kind::LBracket | Kind::LBrace => depth += 1,
                kind if depth == 0 && kind == closer => break,
                Kind::RParen | Kind::RBracket | Kind::RBrace if depth == 0 => return false,
                Kind::RParen | Kind::RBracket | Kind::RBrace => depth -= 1,
                _ => {}
            }
        }
        self.complain(|p| {
            let place = p.after_previous();
            let d = Diag::error(20001, place, "missing ','").here("add ',' here");
            p.with_next(d.fix(place, ","))
        });
        true
    }

    // `<`: a comparison or the start of generic arguments.

    fn maybe_generic(&mut self, start: usize, base: ExprId) -> ExprId {
        if self.kind != Kind::Less {
            return base;
        }
        let class = match self.ast.exprs[base] {
            Expr::Name(name) => self.class_of(name),
            Expr::GlobalName(name) => self.class_outside(&[name]),
            Expr::Member {
                via: Via::Scope, ..
            } => self.class_of_path(base),
            _ => None,
        };
        match class {
            Some(NameClass {
                is_generic: true, ..
            }) => return self.generic_args(start, base),
            // Before the bodies are read, a name may still get another declaration that is generic.
            Some(_) if self.oracle.is_some() => return base,
            _ => {}
        }
        let span = self.ast.expr_spans[base];
        if self.oracle.as_ref().is_some_and(|o| o.is_compared(span)) {
            return base;
        }
        if !self.hint() {
            return base;
        }
        self.attempt(Guess::GenericArgs, |p| {
            let generic = p.generic_args(start, base);
            // After a comparison, one of these would be a syntax error or have no use.
            matches!(
                p.kind,
                Kind::Scope
                    | Kind::Dot
                    | Kind::LParen
                    | Kind::RParen
                    | Kind::LBracket
                    | Kind::RBracket
                    | Kind::Colon
                    | Kind::Comma
                    | Kind::Question
                    | Kind::Semi
                    | Kind::EqEq
                    | Kind::BangEq
                    | Kind::Greater
                    | Kind::Shr
                    | Kind::End
            )
            .then_some(generic)
        })
        .unwrap_or(base)
    }

    /// `<args>` after `base`, which began at the token `start`.
    pub(super) fn generic_args(&mut self, start: usize, base: ExprId) -> ExprId {
        let (open, from) = (self.place.at, self.args.len());
        self.advance();
        self.angles += 1;
        while !matches!(self.kind, Kind::Greater | Kind::Shr | Kind::End) {
            let arg = self.generic_arg();
            self.args.push(arg);
            if !self.eat(Kind::Comma) {
                break;
            }
        }
        self.angles -= 1;
        self.close_angle(open);
        let (args, token) = (self.take_args(from), self.ast.expr_tokens[base]);
        self.add_with(start, token, Expr::Generic { base, args })
    }

    fn generic_arg(&mut self) -> ExprId {
        let (start, mods) = (self.place.at, self.mods.len());
        self.modifiers(Owner::Other);
        if self.mods.len() == mods {
            return self.argument();
        }
        // Only a type can have modifiers.
        let ty = self.simple_type(false);
        let mods = self.take_mods(mods);
        let ty = self.modified_type(mods, ty);
        let ty = self.type_suffix(start, ty);
        self.and_types(start, ty)
    }

    /// Reads the `>` that closes the `<` at the token `open`, and splits `>>` for it.
    pub(super) fn close_angle(&mut self, open: usize) {
        match self.kind {
            Kind::Greater => self.advance(),
            Kind::Shr => {
                let mut place = self.place;
                place.half = true;
                self.go_to(place);
            }
            _ => self.fail(|p| {
                let place = p.after_previous();
                let label = p.tokens[open].span();
                // Something that cannot be part of an argument shows where the list was meant to end.
                let ends = matches!(
                    p.kind,
                    Kind::Ident | Kind::LParen | Kind::LBrace | Kind::Semi
                );
                let d = if ends || p.starts_line() {
                    let d = Diag::error(20009, place, "missing '>'").here("add '>' here");
                    p.with_next(d.fix(place, ">"))
                } else {
                    Diag::error(
                        20009,
                        p.span(),
                        text!("expected ',' or '>', found {}", p.found()),
                    )
                };
                d.label(label, "this '<' is still open")
            }),
        }
    }

    // What a name stands for.

    /// What a name or a path of names that starts outside of the body stands for.
    fn class_outside(&mut self, path: &[Name]) -> Option<NameClass> {
        let oracle = self.oracle.as_mut()?;
        match path {
            [name] => oracle.classify(*name),
            _ => oracle.classify_path(path),
        }
    }

    pub(super) fn class_of_path(&mut self, mut e: ExprId) -> Option<NameClass> {
        let mut path = List::new();
        loop {
            match self.ast.exprs[e] {
                Expr::Name(name) => {
                    if !path.is_empty() && self.local(name).is_some() {
                        return None;
                    }
                    path.push(name);
                    if let [name] = path[..] {
                        return self.class_of(name);
                    }
                }
                Expr::GlobalName(name) => path.push(name),
                Expr::Member {
                    base,
                    name,
                    via: Via::Scope,
                    ..
                } => {
                    path.push(name);
                    e = base;
                    continue;
                }
                _ => return None,
            }
            path.reverse();
            return self.class_outside(&path);
        }
    }

    // Atoms.

    pub(super) fn atom(&mut self) -> ExprId {
        let start = self.place.at;
        let e = match self.kind {
            Kind::LParen => return self.parentheses(),
            Kind::LBrace => {
                let args = self.call_args();
                Expr::List { args }
            }
            Kind::Int => self.integer(),
            Kind::Float => self.float(),
            Kind::Str => self.string(),
            Kind::Char => {
                let mut diags = Diags::new();
                let text = self.cx.names.get(self.name());
                let value = literal::character(text, self.span(), &mut diags);
                self.push_all(diags);
                self.advance();
                Expr::Int(value.into(), IntSuffix::U, Radix::Character)
            }
            Kind::Scope => {
                self.advance();
                let name = self.name();
                self.expect_name("a name");
                let e = self.add_from(start, Expr::GlobalName(name));
                return self.maybe_generic(start, e);
            }
            Kind::Ident => return self.word_atom(),
            // The stage that made this token has reported it.
            Kind::Invalid => {
                self.advance();
                Expr::Error
            }
            _ => {
                self.unexpected(20002, "an expression");
                return self.error_expr();
            }
        };
        self.add_from(start, e)
    }

    fn word_atom(&mut self) -> ExprId {
        let start = self.place.at;
        let e = match self.keyword() {
            Key::Unsigned | Key::Signed if self.options.hlsl => return self.simple_type(false),
            _ if self.is_type_of_c() => return self.simple_type(false),
            Key::Term(term) => {
                self.advance();
                match term {
                    Term::This => Expr::This,
                    Term::True => Expr::Bool(true),
                    Term::False => Expr::Bool(false),
                    Term::ReturnVal => Expr::ReturnVal,
                    Term::NullPtr => Expr::Null,
                    Term::None => Expr::None,
                    Term::Try => Expr::Try(self.prefix()),
                    Term::NoDiff => Expr::NoDiff(self.prefix()),
                    Term::Special(what) => self.special(what),
                }
            }
            Key::ThisType if self.local(self.name()).is_none() => {
                self.advance();
                let e = self.add_from(start, Expr::ThisType);
                return self.maybe_generic(start, e);
            }
            key if key.starts_statement() && self.starts_line() && !self.is_declared() => {
                self.unexpected(20002, "an expression");
                return self.error_expr();
            }
            _ => {
                let name = match self.word() {
                    Key::Operator => self.declared_name().name,
                    _ => {
                        let name = self.name();
                        self.advance();
                        name
                    }
                };
                let e = self.add_from(start, Expr::Name(name));
                return self.maybe_generic(start, e);
            }
        };
        self.add_from(start, e)
    }

    /// The arguments of a built-in function with a syntax of its own.
    pub(super) fn special(&mut self, what: Special) -> Expr {
        let most = match what {
            Special::ShapeConcat
            | Special::ShapeSwap
            | Special::PackBranch
            | Special::DispatchKernel => 3,
            Special::ShapePermute | Special::ShapeReduce | Special::SizeOf | Special::AlignOf => 2,
            _ => 1,
        };
        let least = match what {
            Special::SizeOf | Special::AlignOf => 1,
            _ => most,
        };
        let (open, from) = (self.place.at, self.args.len());
        if self.kind != Kind::LParen {
            self.unexpected(20001, "'('");
            return Expr::Error;
        }
        self.advance();
        self.inside_brackets(|p| {
            for i in 0..most {
                let arg = match what {
                    Special::PackBranch => p.ty(),
                    // A `,` in it is the operator, as upstream has it, and is warned about.
                    Special::CountOf => p.expression(),
                    _ => p.argument(),
                };
                p.args.push(arg);
                if i + 1 == most || i + 1 >= least && p.kind != Kind::Comma {
                    break;
                }
                p.expect(Kind::Comma);
            }
            if p.kind == Kind::Comma {
                p.unexpected(20001, "')'");
            }
        });
        self.close(open);
        let args = self.take_args(from);
        Expr::Special { what, args }
    }

    // Literals.

    fn integer(&mut self) -> Expr {
        let span = self.span();
        let int = literal::int(self.cx.names.get(self.name()));
        let suffix = literal::int_suffix(int.suffix);
        let radix = match int.base {
            10 => Radix::Decimal,
            _ => Radix::Other,
        };
        let (value, overflow) = (int.value, int.overflow);
        let problem = if suffix.is_none() {
            let message = text!("'{}' is not a suffix of an integer", int.suffix);
            let d = Diag::error(39999, span, message);
            Some(d.help(
                "use 'u' for unsigned, 'l' or 'll' for 64 bits, or 'z' for the size of a pointer",
            ))
        } else if overflow {
            let d = Diag::error(10012, span, "this number needs more than 64 bits");
            Some(d.help("the largest number is 18446744073709551615"))
        } else {
            None
        };
        self.advance();
        if let Some(d) = problem {
            // The program means another number, about which nothing more can be said.
            self.push(d);
            return Expr::Error;
        }
        Expr::Int(value, suffix.unwrap_or(IntSuffix::None), radix)
    }

    fn float(&mut self) -> Expr {
        let (span, spelling) = (self.span(), self.cx.names.get(self.name()));
        let float = literal::float(spelling);
        let suffix = float.suffix.unwrap_or(FloatSuffix::None);
        let ty = match suffix {
            FloatSuffix::Half => "half",
            FloatSuffix::Double => "double",
            _ => "float",
        };
        let value = float.value;
        let problem = match (float.suffix, float.problem) {
            (_, FloatProblem::Malformed) => {
                let message = text!("'{spelling}' is not a number");
                let help = match spelling.as_bytes().get(1) {
                    Some(b'x' | b'X') => "an exponent needs digits: '0x1p5'",
                    _ => "an exponent needs digits: '1e5'",
                };
                Some(Diag::error(39999, span, message).help(help))
            }
            (None, _) => {
                let message = text!("'{}' is not a suffix of a number", float.suffix_text);
                let help = "use 'f' for 'float', 'h' for 'half', or 'lf' for 'double'";
                Some(Diag::error(39999, span, message).help(help))
            }
            (_, FloatProblem::TooLarge) => {
                let message = text!("'{spelling}' is too large for '{ty}' and becomes infinity");
                Some(Diag::warning(40009, span, message))
            }
            (_, FloatProblem::TooSmall) => {
                let message = text!("'{spelling}' is too small for '{ty}' and becomes {value}");
                Some(Diag::warning(40010, span, message))
            }
            (_, FloatProblem::Inexact) => {
                let message = text!("'{spelling}' has more digits than '{ty}' can hold");
                Some(Diag::warning(40019, span, message).here("the last ones are cut off"))
            }
            (_, FloatProblem::None) => None,
        };
        if let Some(d) = problem {
            self.push(d);
        }
        self.advance();
        Expr::Float(value.to_bits(), suffix)
    }

    /// One or more string literals in a row, which are one string.
    pub(super) fn string(&mut self) -> Expr {
        self.strings("")
    }

    /// Several strings in a row as one, with something between them.
    pub(super) fn strings(&mut self, between: &str) -> Expr {
        let mut whole = Text::new();
        let mut is_first = true;
        while self.kind == Kind::Str {
            if !core::mem::take(&mut is_first) {
                whole.push_str(between);
            }
            let mut diags = Diags::new();
            let part = literal::string(self.cx.names.get(self.name()), self.span(), &mut diags);
            self.push_all(diags);
            whole.push_str(&part);
            self.advance();
        }
        Expr::Str(self.cx.names.add(&whole))
    }

    // Parentheses.

    fn parentheses(&mut self) -> ExprId {
        if self.hint() {
            return self.lambda();
        }
        let start = self.place.at;
        self.advance();
        if self.kind == Kind::Ident && self.next_kind(1) == Kind::RParen {
            let name = self.name();
            if self.class_of(name).is_some_and(|c| c.is_type) {
                let ty = self.simple_type(false);
                self.advance();
                return self.cast(start, ty);
            }
        }
        if self.kind == Kind::RParen {
            if self.options.version < 2026 {
                self.fail(|p| {
                    let span = p.tokens[start].span().to(p.span());
                    Diag::error(20005, span, "'()' is not a value")
                        .token(p.tokens[start].span())
                        .help("from language version 2026 on it is the empty tuple")
                });
                return self.error_expr();
            }
            self.advance();
            let args = Range::EMPTY;
            return self.add_from(start, Expr::Tuple { args });
        }
        let inside = self.inside_brackets(|p| p.expression_or_type());
        if self.kind == Kind::Comma {
            let from = self.args.len();
            self.args.push(inside);
            while self.eat(Kind::Comma) && self.kind != Kind::RParen {
                let element = self.inside_brackets(|p| p.argument());
                self.args.push(element);
            }
            self.close(start);
            let args = self.take_args(from);
            return self.add_from(start, Expr::Tuple { args });
        }
        self.close(start);
        if self.is_cast(inside) {
            return self.cast(start, inside);
        }
        self.add_from(start, Expr::Paren(inside))
    }

    pub(super) fn cast(&mut self, start: usize, ty: ExprId) -> ExprId {
        let value = self.prefix();
        self.add_from(start, Expr::Cast { ty, value })
    }

    /// The inside of parentheses, which ends before the `)`, or before a `,` where tuples exist.
    pub(super) fn expression_or_type(&mut self) -> ExprId {
        let tuples = self.options.version >= 2026 && !self.options.glsl && !self.options.hlsl;
        let level = if tuples { Level::Assign } else { Level::Comma };
        let ends = |p: &Self| p.kind == Kind::RParen || tuples && p.kind == Kind::Comma;
        if matches!(self.word(), Key::Struct | Key::Class | Key::Enum)
            && matches!(self.next_kind(1), Kind::Ident | Kind::LBrace)
        {
            return self.ty();
        }
        let expression = self.attempt(Guess::Parenthesized, |p| {
            let e = p.expression_at(level);
            ends(p).then_some(e)
        });
        if let Some(e) = expression {
            return e;
        }
        let ty = self.attempt(Guess::TypeInParentheses, |p| {
            let ty = p.ty();
            (p.kind == Kind::RParen || p.kind == Kind::Comma).then_some(ty)
        });
        // Neither works, and the mistake is more likely to be in an expression.
        ty.unwrap_or_else(|| self.expression_at(level))
    }

    /// Decides whether what follows `(ty)` is the value of a cast.
    fn is_cast(&mut self, ty: ExprId) -> bool {
        let e = self.ast.exprs[ty];
        if matches!(e, Expr::PtrType(_) | Expr::ModType { .. }) {
            return true;
        }
        match self.kind {
            Kind::Float | Kind::Char | Kind::Int | Kind::Bang | Kind::Tilde => true,
            // `(x) is T` asks for the type of `x`.
            Kind::Ident => !matches!(self.word(), Key::Is | Key::As),
            // These can stand between two values and before one.
            Kind::Plus | Kind::Minus | Kind::Star | Kind::Amp => {
                if let Some(class) = self.class_of_path(ty) {
                    return class.is_type;
                }
                let has_space = |n| {
                    self.next(n)
                        .is_some_and(|t| t.flags & (flags::SPACE | flags::LINE_START) != 0)
                };
                let is_path = matches!(
                    e,
                    Expr::Member {
                        via: Via::Scope,
                        ..
                    }
                );
                is_path && has_space(0) != has_space(1)
            }
            _ => false,
        }
    }

    /// `(int a, int b) => a + b`
    fn lambda(&mut self) -> ExprId {
        // It is a function in a struct, and checking one inside of another takes as much of the stack as that.
        if !self.enter(Nesting::Declaration) {
            return self.error_expr();
        }
        let start = self.place.at;
        let (from, scope) = (self.members.len(), self.locals.len());
        let (first, outer) = (self.heights.len(), self.deepest);
        self.deepest = self.depth;
        self.inside_brackets(|p| p.parameters(false));
        // Messages about the whole lambda point to the arrow, like those of upstream.
        let arrow = self.span();
        self.expect(Kind::FatArrow);
        let at = self.place.at;
        let is_block = self.kind == Kind::LBrace;
        let body = if is_block {
            self.inside_brackets(|p| p.block())
        } else {
            let value = self.argument();
            self.add_stmt(at, Stmt::Return(Some(value)))
        };
        self.forget(scope);
        let params = self.take_members(from);
        // Statements have no heights of their own, so those of a block are measured by the depth at which they were read.
        let tallest = self.heights.as_slice()[first..].iter().max();
        let statements = if is_block {
            self.deepest - self.depth
        } else {
            0
        };
        let inside = Nesting::Declaration as u32 + statements + tallest.map_or(0, |&h| h as u32);
        self.leave(Nesting::Declaration);
        // The height of this lambda says it all. If a lambda around it counted the depth too, the sum would grow with the square of the nesting.
        self.deepest = outer;
        let span = self.span_from(start);
        let name = self.cx.names.add("()");
        let call = self.ast.decls.push(Decl {
            params,
            span,
            ..Decl::new(DeclKind::Func, name, arrow)
        });
        let members = self.ast.members.extend([call]);
        let owner = self.ast.decls.push(Decl {
            members,
            span,
            ..Decl::new(DeclKind::Struct, Name::NONE, arrow)
        });
        self.ast.decls[call].parent = Some(owner);
        let lambda = Expr::Lambda { body, owner };
        self.add_over(inside, lambda, span, arrow)
    }
}
