//! Statements.

use super::modifier::Owner;
use super::types::{Declarator, Wrap};
use super::words::{Key, Start, Term};
use super::{Guess, NameClass, Nesting, Parser, Place, Until};
use crate::ast::*;
use crate::token::Kind;
use slag_base::{Diag, List, Name, Range, Span, Text, text};

/// How many tokens in the head of a `for` are looked at for its parts. Without an end, loops that are never closed would each read the rest of the file.
const LONGEST_HEAD: usize = 1000;

/// How a loop over a list is written.
const COUNTED: &str = "count with an ordinary 'for', as in 'for (int i = 0; i < n; i++)'";

impl Parser<'_, '_> {
    /// `{ ... }`, which is a scope of its own.
    pub(super) fn block(&mut self) -> StmtId {
        let (start, from, scope) = (self.place.at, self.items.len(), self.locals.len());
        if self.kind != Kind::LBrace {
            self.unexpected(20001, "'{'");
            return self.add_stmt(start, Stmt::Error);
        }
        self.advance();
        self.statements(|_| false);
        self.close_block(start);
        self.forget(scope);
        let items = self.take_items(from);
        self.add_stmt(start, Stmt::Block(items))
    }

    /// Reads statements to the end of `items`, up to a `}` or a place where `ends` holds.
    fn statements(&mut self, ends: impl Fn(&mut Self) -> bool) {
        while !matches!(self.kind, Kind::RBrace | Kind::End) && !ends(self) {
            let start = self.place;
            let s = self.statement();
            if self.stopped.is_some() {
                self.resume(start.at, Until::End);
                // The statement keeps what was understood of it.
                self.step_over(start);
            }
            self.items.push(s);
        }
    }

    /// Makes sure that a loop comes to an end, whatever it finds.
    pub(super) fn step_over(&mut self, start: Place) {
        if self.place == start {
            self.advance();
        }
    }

    fn statement(&mut self) -> StmtId {
        if !self.enter(Nesting::Statement) {
            let start = self.here().at;
            return self.add_stmt(start, Stmt::Error);
        }
        let s = self.statement_inside();
        self.leave(Nesting::Statement);
        s
    }

    fn statement_inside(&mut self) -> StmtId {
        let (start, mods) = (self.place.at, self.mods.len());
        // The members of `struct` can be anything, so it is read like a declaration in a module.
        match self.word() {
            Key::Struct => return self.local_declaration(start, mods, None),
            Key::Class if self.options.hlsl => return self.local_declaration(start, mods, None),
            Key::Start(Start::Typedef | Start::TypeAlias) => {
                return self.local_declaration(start, mods, None);
            }
            _ => {}
        }
        self.modifiers(Owner::Other);
        if self.word() == Key::Struct || self.options.hlsl && self.word() == Key::Class {
            return self.local_declaration(start, mods, None);
        }
        if let Some(ty) = self.declaration_ahead() {
            return self.local_declaration(start, mods, ty);
        }
        let mods = self.take_mods(mods);
        let body = self.plain_statement();
        if mods.is_empty() {
            return body;
        }
        self.add_stmt(start, Stmt::Attributed { mods, body })
    }

    /// Says whether the statement declares something, and gives the type if it has been read.
    fn declaration_ahead(&mut self) -> Option<Option<ExprId>> {
        match self.kind {
            Kind::Ident => {}
            Kind::Scope => return self.declared_type_ahead().map(Some),
            _ => return None,
        }
        // `return x` looks like a declaration, but nobody can hide the words that start a statement.
        if self.word().starts_statement() {
            return None;
        }
        let key = self.keyword();
        match key {
            // These can be types, and otherwise a call follows.
            Key::Term(Term::Special(Special::First | Special::Last | Special::PackBranch))
                if self.next_kind(1) == Kind::LParen =>
            {
                return self.declared_type_ahead().map(Some);
            }
            Key::Catch | Key::SpirvAsm | Key::Term(_) => return None,
            // `new T(...)`, unless somebody has a type of that name.
            Key::New if self.next_kind(1) == Kind::Ident && !self.is_type() => return None,
            // These cannot stand in a body, which is better said about the declaration than about its parts.
            Key::Start(Start::Generic | Start::Init | Start::Deinit | Start::Subscript) => {
                return Some(None);
            }
            _ => {}
        }
        match self.next_kind(1) {
            Kind::Ident => match key {
                Key::Expand | Key::Each => self.declared_type_ahead().map(Some),
                _ if matches!(self.next_word(1), Key::Is | Key::As) && self.is_value() => None,
                _ => Some(None),
            },
            Kind::LBrace if matches!(key, Key::Enum | Key::Class) => Some(None),
            // A name that starts with a digit.
            Kind::Int | Kind::Float if self.is_type() => Some(None),
            Kind::Dot | Kind::Scope => self.declared_type_ahead().map(Some),
            Kind::Less | Kind::LBracket | Kind::Star | Kind::Amp if !self.is_value() => {
                self.declared_type_ahead().map(Some)
            }
            // `functype (int) -> int f;`, and `expand` and its kin.
            Kind::LParen if key != Key::None => self.declared_type_ahead().map(Some),
            _ => None,
        }
    }

    fn is_type(&mut self) -> bool {
        let name = self.name();
        self.class_of(name).is_some_and(|c| c.is_type)
    }

    /// Whether the name at the cursor is known to be neither a type nor something with generic parameters.
    fn is_value(&mut self) -> bool {
        let name = self.name();
        self.class_of(name) == Some(NameClass::default())
    }

    fn local_declaration(&mut self, start: usize, mods: usize, ty: Option<ExprId>) -> StmtId {
        let from = self.members.len();
        self.declaration_with(start, mods, ty);
        let decls = self.take_members(from);
        self.add_stmt(start, Stmt::Decl(decls))
    }

    fn plain_statement(&mut self) -> StmtId {
        let start = self.place.at;
        let s = match self.word() {
            Key::None => match self.kind {
                Kind::LBrace => return self.block(),
                Kind::Semi => {
                    self.advance();
                    Stmt::Empty
                }
                Kind::Dollar => self.compile_time_for(),
                Kind::Ident if self.next_kind(1) == Kind::Colon => self.label(),
                _ => return self.expression_statement(),
            },
            Key::If => return self.if_chain(),
            Key::For => self.for_loop(),
            Key::While => {
                self.advance();
                let scope = self.locals.len();
                let cond = self.header(|p| p.condition());
                let body = self.body(false);
                self.forget(scope);
                Stmt::While { cond, body }
            }
            Key::Do => return self.do_statement(),
            Key::Switch => {
                self.advance();
                let value = self.header(|p| p.expression());
                let cases = self.cases(false);
                Stmt::Switch { value, cases }
            }
            Key::TargetSwitch => {
                self.advance();
                Stmt::TargetSwitch(self.cases(true))
            }
            Key::StageSwitch => {
                self.advance();
                Stmt::StageSwitch(self.cases(true))
            }
            key @ (Key::Break | Key::Continue) => {
                self.advance();
                let mut label = Name::NONE;
                if self.kind == Kind::Ident && !self.starts_line() {
                    label = self.name();
                    if key == Key::Continue {
                        self.complain(|p| {
                            Diag::error(20001, p.span(), "'continue' does not take a label")
                                .here("it always goes on with the innermost loop")
                                .help("leave the inner loop with 'break' instead, and skip the rest of the outer one with a condition")
                        });
                    }
                    self.advance();
                }
                self.expect(Kind::Semi);
                match key {
                    Key::Break => Stmt::Break(label),
                    _ => Stmt::Continue,
                }
            }
            Key::Return => {
                self.advance();
                // Without a value and a `;`, the next line is a statement of its own.
                let ends = match self.kind {
                    Kind::Semi | Kind::RBrace => true,
                    _ => self.starts_line() && self.word().starts_statement(),
                };
                let value = (!ends).then(|| self.expression());
                self.expect(Kind::Semi);
                Stmt::Return(value)
            }
            Key::Discard => {
                self.advance();
                self.expect(Kind::Semi);
                Stmt::Discard
            }
            Key::Defer => {
                self.advance();
                Stmt::Defer(self.body(false))
            }
            Key::Throw => {
                self.advance();
                let value = self.expression();
                self.expect(Kind::Semi);
                Stmt::Throw(value)
            }
            Key::IntrinsicAsm => {
                self.advance();
                let (at, from) = (self.place.at, self.args.len());
                if self.kind != Kind::Str {
                    self.unexpected(20001, "a string with the code");
                }
                let code = self.string();
                let code = self.add_from(at, code);
                self.args.push(code);
                while self.eat(Kind::Comma) {
                    let arg = self.argument();
                    self.args.push(arg);
                }
                self.expect(Kind::Semi);
                Stmt::IntrinsicAsm(self.take_args(from))
            }
            Key::NeedsCapability => {
                self.advance();
                let from = self.args.len();
                self.header(|p| {
                    loop {
                        let (at, name) = (p.place.at, p.name());
                        if !p.expect_name("the name of a capability") {
                            break;
                        }
                        let name = p.add_from(at, Expr::Name(name));
                        p.args.push(name);
                        if !p.eat(Kind::Comma) {
                            break;
                        }
                    }
                });
                self.expect(Kind::Semi);
                Stmt::RequireCapability(self.take_args(from))
            }
            Key::GpuForeach => self.gpu_foreach(),
            Key::Else => {
                self.fail(|p| {
                    Diag::error(20002, p.span(), "this 'else' belongs to no 'if'").help(
                        "only one statement or one block can stand between 'if (...)' and 'else'",
                    )
                });
                Stmt::Error
            }
            Key::Case | Key::Default => {
                let is_case = self.word() == Key::Case;
                self.complain(|p| {
                    let message = text!("{} stands outside of a 'switch'", p.found());
                    Diag::error(39999, p.span(), message)
                });
                self.advance();
                if is_case {
                    self.expression();
                }
                self.expect(Kind::Colon);
                Stmt::Error
            }
            _ if self.next_kind(1) == Kind::Colon => self.label(),
            _ => return self.expression_statement(),
        };
        self.add_stmt(start, s)
    }

    fn expression_statement(&mut self) -> StmtId {
        let start = self.place.at;
        let e = self.expression();
        self.expect(Kind::Semi);
        self.add_stmt(start, Stmt::Expr(e))
    }

    fn label(&mut self) -> Stmt {
        let name = self.name();
        self.advance();
        self.advance();
        let body = self.statement();
        Stmt::Label { name, body }
    }

    /// `( ... )` after a word such as `if`. An error inside does not affect the statement after it.
    fn header<T>(&mut self, read: impl FnOnce(&mut Self) -> T) -> T {
        let open = self.place.at;
        if self.kind != Kind::LParen {
            self.fail(|p| {
                let message = text!("expected '(', found {}", p.found());
                let word = p.cx.names.get(p.tokens[open - 1].text);
                let help = text!("'{word}' needs parentheses around what belongs to it");
                Diag::error(20001, p.span(), message).help(help)
            });
            return read(self);
        }
        self.advance();
        let result = self.inside_brackets(read);
        if self.stopped.is_none() {
            self.close(open);
        }
        self.end_header(open);
        result
    }

    /// Goes on after an error in the parentheses that began at the token `open`.
    fn end_header(&mut self, open: usize) {
        if self.stopped.is_none() || self.trying > 0 {
            return;
        }
        self.resume(open + 1, Until::Item);
        // Arguments and the parts of a `for` do not matter any more.
        while matches!(self.kind, Kind::Comma | Kind::Semi) {
            let start = self.place.at;
            self.advance();
            self.stop();
            self.resume(start, Until::Item);
        }
        self.eat(Kind::RParen);
    }

    /// The statement that `if`, `for` and others control. It is a scope, even without braces.
    fn body(&mut self, after_if: bool) -> StmtId {
        if after_if && self.kind == Kind::Semi {
            let span = self.span();
            let d = Diag::warning(20101, span, "this ';' is all that the 'if' controls")
                .help("write '{}' if nothing is to be done")
                .fix(span, "{}");
            self.push(d);
        }
        let scope = self.locals.len();
        let s = self.statement();
        self.forget(scope);
        s
    }

    /// `if`, `else if`, `else if`, `else`. A chain can be long, so it is not read by recursion.
    fn if_chain(&mut self) -> StmtId {
        let (scope, depth) = (self.locals.len(), self.depth);
        let mut parts = List::new();
        let mut last = None;
        loop {
            // Each `else if` lies in the `else` of the one before.
            if !self.enter(Nesting::Expression) {
                break;
            }
            let start = self.place.at;
            self.advance();
            let cond = self.header(|p| p.condition());
            let yes = self.body(true);
            // HLSL lets the `else` see the variable of the condition.
            if !self.options.hlsl {
                self.forget(scope);
            }
            parts.push((start, cond, yes));
            if self.stopped.is_some() || !self.eat_word(Key::Else) {
                break;
            }
            if self.word() == Key::If {
                continue;
            }
            last = Some(self.body(true));
            break;
        }
        self.forget(scope);
        self.depth = depth;
        for (start, cond, yes) in parts.into_iter().rev() {
            last = Some(self.add_stmt(
                start,
                Stmt::If {
                    cond,
                    yes,
                    no: last,
                },
            ));
        }
        match last {
            Some(s) => s,
            None => self.add_stmt(self.here().at, Stmt::Error),
        }
    }

    /// The inside of the parentheses of `if` and `while`.
    fn condition(&mut self) -> ExprId {
        let start = self.place.at;
        let is_let = self.word() == Key::Start(Start::Let);
        if is_let && self.next_kind(1) == Kind::Ident && self.next_kind(2) == Kind::Assign {
            self.advance();
            let mut decl = Decl::new(DeclKind::Let, self.name(), self.span());
            self.advance();
            self.advance();
            decl.init = Some(self.argument());
            return self.condition_variable(start, decl);
        }
        if matches!(self.word(), Key::Struct | Key::Class | Key::Enum)
            && self.next_kind(1) == Kind::Ident
        {
            self.advance();
            self.fail(|p| {
                Diag::error(30102, p.span(), "a condition cannot declare a type")
                    .help("declare the type before the statement")
            });
            return self.error_expr();
        }
        let Some((mods, ty, name, mut wraps)) = self.declaration_as_condition() else {
            return self.expression();
        };
        if !self.options.hlsl {
            let (span, first) = (self.span_from(start), self.tokens[start].span());
            // The variable is declared all the same, because the statement uses it.
            self.complain(|_| {
                Diag::error(30444, span, "a condition cannot declare a variable")
                    .token(first)
                    .help("declare the variable before the statement and test it here")
            });
        }
        let ty = self.move_to_type(mods, ty);
        let mut decl = self.variable_after_name(ty, name, &mut wraps);
        decl.mods = self.take_mods(mods);
        if decl.init.is_none() {
            self.unexpected(20001, "'=' and a value to test");
        }
        self.condition_variable(start, decl)
    }

    /// The modifiers, the type and the name of a declaration that stands in place of a condition.
    fn declaration_as_condition(&mut self) -> Option<(usize, ExprId, Declarator, List<Wrap>)> {
        if !matches!(self.kind, Kind::Ident | Kind::Scope | Kind::LBracket) {
            return None;
        }
        self.attempt(Guess::Condition, |p| {
            let mods = p.mods.len();
            p.modifiers(Owner::Other);
            let at = p.place.at;
            let ty = p.simple_type(false);
            let ty = p.array_suffix(at, ty);
            let is_possible = match p.kind {
                Kind::Ident | Kind::Star => true,
                // `Type (name) = value`, but not `function(argument) = value`. No value starts with a modifier.
                Kind::LParen => {
                    p.mods.len() > mods || p.class_of_path(ty).is_some_and(|c| c.is_type)
                }
                _ => false,
            };
            if !is_possible {
                return None;
            }
            // `a * b`, `int(a)` and `a < b && c > d` are values, but an assignment to them would make no sense.
            let needs_value =
                p.kind != Kind::Ident || matches!(p.ast.exprs[ty], Expr::Generic { .. });
            let mut wraps = List::new();
            let name = p.declarator(&mut wraps, false);
            let declares = p.kind == Kind::Assign || !needs_value && p.kind == Kind::RParen;
            declares.then_some((mods, ty, name, wraps))
        })
    }

    fn condition_variable(&mut self, start: usize, mut decl: Decl) -> ExprId {
        decl.span = self.span_from(start);
        decl.parent = Some(self.container);
        let id = self.ast.decls.push(decl);
        self.declare(decl.name, NameClass::default());
        self.add_from(start, Expr::Let(id))
    }

    fn for_loop(&mut self) -> Stmt {
        let scope = self.locals.len();
        self.advance();
        let s = if self.is_for_in() {
            self.for_in()
        } else if self.has_wrong_parts() {
            // The body cannot make up for the names that the head may have meant to declare.
            self.body(false);
            Stmt::Error
        } else {
            let open = self.place.at;
            let (mut init, mut cond, mut step) = (None, None, None);
            if self.kind == Kind::LParen {
                self.advance();
                if !self.eat(Kind::Semi) {
                    init = Some(self.first_part());
                }
                if self.kind != Kind::Semi {
                    cond = Some(self.expression());
                }
                self.expect(Kind::Semi);
                if self.kind != Kind::RParen {
                    step = Some(self.expression());
                }
                if self.stopped.is_none() {
                    self.close(open);
                }
                self.end_header(open);
            } else {
                self.unexpected(20001, "'('");
            }
            let body = self.body(false);
            Stmt::For {
                init,
                cond,
                step,
                body,
            }
        };
        if !self.options.hlsl {
            self.forget(scope);
        }
        s
    }

    /// Reports a `for` with another number of parts than three, and leaves out its head.
    fn has_wrong_parts(&mut self) -> bool {
        let Some((count, wrong, end)) = self.count_parts() else {
            return false;
        };
        let is_empty = matches!(self.next_kind(wrong - 1), Kind::LParen | Kind::Semi);
        let Some(at) = self.next(wrong).map(|t| t.span()) else {
            return false;
        };
        let ins = (1..end).find(|&n| {
            self.next_word(n) == Key::Modifier(Word::In) && self.next_kind(n - 1) == Kind::Ident
        });
        self.complain(|p| {
            if let Some(at) = ins.filter(|_| count == 0).and_then(|n| p.next(n)) {
                let what = "a 'for' cannot go through a list like this";
                return Diag::error(20001, at.span(), what).help(COUNTED);
            }
            let what = match count {
                0 => "the two ';' between the parts of a 'for' are missing",
                1 => "one of the two ';' between the parts of a 'for' is missing",
                _ => "a 'for' has only two ';' between its parts",
            };
            // The number depends on whether an expression could stand here.
            Diag::error(if is_empty { 20002 } else { 20001 }, at, what).help(
                "write 'for (start; condition; step) { ... }', where each part can be left empty",
            )
        });
        for _ in 0..=end {
            self.advance();
        }
        true
    }
    /// For a wrong number of `;` in the parentheses that follow, gives the number, and how far away the first wrong token and the last `)` are.
    fn count_parts(&self) -> Option<(usize, usize, usize)> {
        if self.kind != Kind::LParen {
            return None;
        }
        let (mut depth, mut semis, mut third) = (0u32, 0, None);
        for n in 0..LONGEST_HEAD {
            match self.next_kind(n) {
                Kind::LParen | Kind::LBracket | Kind::LBrace => depth += 1,
                Kind::RParen | Kind::RBracket | Kind::RBrace if depth > 1 => depth -= 1,
                Kind::RParen if semis != 2 => return Some((semis, third.unwrap_or(n), n)),
                Kind::RParen | Kind::RBracket | Kind::RBrace | Kind::End => return None,
                Kind::Semi if depth == 1 => {
                    semis += 1;
                    if semis == 3 {
                        third = Some(n);
                    }
                }
                _ => {}
            }
        }
        None
    }

    /// The first part of `for (...; ...; ...)`, with its `;`.
    fn first_part(&mut self) -> StmtId {
        let start = self.place.at;
        let s = self.statement();
        let mut kind = self.ast.stmts[s];
        if let Stmt::Attributed { body, .. } = kind {
            kind = self.ast.stmts[body];
        }
        if !matches!(kind, Stmt::Decl(_) | Stmt::Expr(_) | Stmt::Error) {
            let span = self.span_from(start);
            self.complain(|_| {
                Diag::error(
                    20001,
                    span,
                    "a 'for' starts with a declaration or an expression",
                )
                .help("declare variables of other types before the loop")
            });
            self.eat(Kind::Semi);
        }
        s
    }

    /// `for (x in ...)`, where `in` may also be the name of a variable or a modifier.
    fn is_for_in(&self) -> bool {
        let is_in = |n| self.next_word(n) == Key::Modifier(Word::In);
        if self.kind != Kind::LParen {
            return false;
        }
        let mut name = 1;
        if matches!(self.next_word(1), Key::Start(Start::Let | Start::Var))
            && self.next_kind(2) == Kind::Ident
            && is_in(3)
        {
            name = 2;
        }
        self.next_kind(name) == Kind::Ident
            && is_in(name + 1)
            && !matches!(
                self.next_kind(name + 2),
                Kind::Assign | Kind::Semi | Kind::Comma
            )
    }

    fn for_in(&mut self) -> Stmt {
        let (mut var, sequence) = self.header(|p| {
            if p.next_kind(1) == Kind::Ident && p.next_word(1) != Key::Modifier(Word::In) {
                p.complain(|p| {
                    let message = text!("the variable of 'for ... in' takes no {}", p.found());
                    let name = p.next(1).map_or(p.span().end, |t| t.span().start);
                    Diag::error(20028, p.span(), message)
                        .help("it cannot be changed, and its type is that of the elements")
                        .fix(Span::new(p.span().start, name), "")
                });
                p.advance();
            }
            let decl = Decl::new(DeclKind::Let, p.name(), p.span());
            p.advance();
            if p.options.version < 2027 {
                p.complain(|p| {
                    Diag::error(20027, p.span(), "'for ... in' needs language version 202c")
                        .help(COUNTED)
                });
            }
            p.advance();
            (decl, p.argument())
        });
        var.parent = Some(self.container);
        let id = self.ast.decls.push(var);
        self.declare(var.name, NameClass::default());
        let body = self.body(false);
        Stmt::ForIn {
            var: id,
            sequence,
            body,
        }
    }

    /// `$for (i in Range(0, 4)) body`
    fn compile_time_for(&mut self) -> Stmt {
        let start = self.place.at;
        self.advance();
        if self.word() != Key::For {
            self.unexpected(20003, "'for' after '$'");
            return Stmt::Error;
        }
        let word = self.place.at;
        self.advance();
        let help = "write '[ForceUnroll] for (int i = 0; i < n; i++)'";
        let (span, word) = (self.span_from(start), self.span_from(word));
        if self.options.version >= 2027 {
            self.complain(|_| {
                Diag::error(30526, span, "'$for' is no longer part of the language")
                    .token(word)
                    .help(help)
            });
        } else if self.options.version >= 2025 {
            let d = Diag::warning(30525, span, "'$for' is deprecated");
            self.push(d.token(word).help(help));
        }
        let (name, first, last) = self.header(|p| {
            let name = p.name();
            p.expect_name("the name of a variable");
            if p.word() != Key::Modifier(Word::In) {
                p.unexpected(20004, "'in'");
            }
            p.advance();
            if p.cx.names.get(p.name()) != "Range" {
                p.unexpected(20004, "'Range(first, end)'");
            }
            p.advance();
            let open = p.place.at;
            if p.kind != Kind::LParen {
                p.unexpected(20001, "'('");
            }
            p.advance();
            let mut last = p.argument();
            let mut first = None;
            if p.eat(Kind::Comma) {
                first = Some(last);
                last = p.argument();
            }
            if p.stopped.is_none() {
                p.close(open);
            }
            (name, first, last)
        });
        let scope = self.locals.len();
        self.declare(name, NameClass::default());
        let body = self.body(false);
        self.forget(scope);
        Stmt::CompileTimeFor {
            name,
            first,
            last,
            body,
        }
    }

    /// `do body while (...);`, or `do body catch (...) handler`.
    fn do_statement(&mut self) -> StmtId {
        let start = self.place.at;
        self.advance();
        let mut body = self.body(false);
        if self.eat_word(Key::While) {
            let cond = self.header(|p| p.condition());
            self.expect(Kind::Semi);
            return self.add_stmt(start, Stmt::DoWhile { body, cond });
        }
        if self.word() != Key::Catch {
            self.unexpected(20004, "'while (...)' or 'catch' after the body of 'do'");
        }
        while self.eat_word(Key::Catch) {
            let scope = self.locals.len();
            let mut param = None;
            if self.kind == Kind::LParen {
                param = Some(self.header(|p| p.parameter(true)));
            }
            let handler = self.body(false);
            self.forget(scope);
            body = self.add_stmt(
                start,
                Stmt::Catch {
                    body,
                    param,
                    handler,
                },
            );
        }
        body
    }

    /// Whether `case` or `default` comes next. Words before it mean nothing, and they are read to the end of `mods`.
    fn is_label(&mut self, of_names: bool) -> bool {
        if matches!(self.word(), Key::Case | Key::Default) {
            return true;
        }
        let starts = self.kind == Kind::LBracket
            || matches!(
                self.keyword(),
                Key::Modifier(_) | Key::Layout | Key::Library | Key::Flat
            )
            || self.word() == Key::Term(Term::NoDiff);
        !of_names
            && starts
            && self
                .attempt(Guess::Label, |p| {
                    p.modifiers(Owner::Other);
                    matches!(p.word(), Key::Case | Key::Default).then_some(())
                })
                .is_some()
    }

    /// The body of a `switch`. In `__target_switch`, the labels are names.
    fn cases(&mut self, of_names: bool) -> Range<CaseId> {
        let open = self.place.at;
        if self.kind != Kind::LBrace {
            self.unexpected(20001, "'{'");
            return Range::EMPTY;
        }
        self.advance();
        let (scope, mods) = (self.locals.len(), self.mods.len());
        let mut cases = List::new();
        while !matches!(self.kind, Kind::RBrace | Kind::End) {
            let start = self.place;
            let (values, items) = (self.args.len(), self.items.len());
            let mut default = false;
            while self.is_label(of_names) {
                let at = self.place.at;
                if self.eat_word(Key::Default) {
                    default = true;
                } else {
                    self.advance();
                    let value = if of_names {
                        let (at, name) = (self.place.at, self.name());
                        self.expect_name("the name of a target");
                        self.add_from(at, Expr::Name(name))
                    } else {
                        self.expression()
                    };
                    self.args.push(value);
                }
                self.expect(Kind::Colon);
                self.resume(at, Until::End);
            }
            let words = self.take_mods(mods);
            if of_names && !default && self.args.len() == values {
                self.unexpected(20001, "'case' or 'default'");
            }
            let span = self.span_from(start.at);
            let inner = self.locals.len();
            self.statements(|p| p.is_label(of_names));
            if of_names {
                self.forget(inner);
            }
            let case = SwitchCase {
                mods: words,
                values: self.take_args(values),
                default,
                body: self.take_items(items),
                span,
            };
            cases.push(case);
            self.resume(start.at, Until::End);
            self.step_over(start);
        }
        self.close_block(open);
        self.forget(scope);
        self.ast.cases.extend(cases)
    }

    /// `__GPU_FOREACH(device, dims, LAMBDA(uint3 id) { call; });`
    fn gpu_foreach(&mut self) -> Stmt {
        self.advance();
        let scope = self.locals.len();
        let s = self.header(|p| {
            let device = p.argument();
            p.expect(Kind::Comma);
            let dims = p.argument();
            p.expect(Kind::Comma);
            if p.cx.names.get(p.name()) != "LAMBDA" {
                p.unexpected(20004, "'LAMBDA(uint3 id) { ... }'");
            }
            p.advance();
            let param = p.header(|p| p.parameter(false));
            let open = p.place.at;
            if !p.eat(Kind::LBrace) {
                p.unexpected(20001, "'{'");
            }
            let call = p.expression();
            p.expect(Kind::Semi);
            p.close_block(open);
            Stmt::GpuForeach {
                device,
                dims,
                param,
                call,
            }
        });
        self.forget(scope);
        self.expect(Kind::Semi);
        s
    }

    /// A string literal that names a module or a file, without the rules for escapes.
    pub(super) fn file_name(&mut self) -> Name {
        let text = Text::from(self.cx.names.get(self.name()).trim_matches('"'));
        self.advance();
        self.cx.names.add(&text)
    }
}
