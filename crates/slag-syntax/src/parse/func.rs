//! Functions and variables.

use super::decl::Head;
use super::modifier::Owner;
use super::types::{Declarator, Wrap};
use super::words::Key;
use super::{NameClass, Parser, Place, Until};
use crate::about::WordPlace;
use crate::ast::*;
use crate::token::{Kind, TokenRange, flags};
use slag_base::{Code, Diag, List, Range, Span, text};

const HELP_BLOCK: &str =
    "only GLSL has blocks like this, so write 'cbuffer Name { ... }' or a buffer of a structure";

impl Parser<'_, '_> {
    /// Everything between the name of a function and its body.
    pub(super) fn signature(&mut self, id: DeclId, modern: bool) {
        self.parameters_of(id, modern);
        if self.word() == Key::Modifier(Word::Const) {
            let (at, name) = (self.place.at, self.name());
            self.advance();
            self.mods.push(Modifier {
                kind: ModKind::Word(Word::Const),
                name,
                data: 0,
                args: Range::EMPTY,
                span: self.span_from(at),
            });
        }
        if self.eat_word(Key::Throws) {
            self.ast.decls[id].throws = Some(self.ty());
        }
        if modern {
            if self.eat(Kind::Arrow) {
                self.ast.decls[id].ty = Some(self.ty());
            }
        } else {
            self.semantics();
        }
        self.wheres(id);
    }

    pub(super) fn parameters_of(&mut self, id: DeclId, modern: bool) {
        let container = core::mem::replace(&mut self.container, id);
        let from = self.members.len();
        self.inside_brackets(|p| p.parameters(modern));
        self.ast.decls[id].params = self.take_members(from);
        self.container = container;
    }

    /// `(int a, float b = 1)`, to the end of `members`.
    pub(super) fn parameters(&mut self, modern: bool) {
        let open = self.place.at;
        if self.kind != Kind::LParen {
            return self.unexpected(20001, "'(' with the parameters");
        }
        self.advance();
        let is_void = self.cx.names.get(self.name()) == "void";
        if !modern && is_void && self.next_kind(1) == Kind::RParen {
            self.advance();
        }
        // A body or a `;` says that the list has ended before its first parameter.
        while !matches!(
            self.kind,
            Kind::RParen | Kind::LBrace | Kind::Semi | Kind::End
        ) {
            let start = self.place;
            let param = self.parameter(modern);
            self.members.push(param);
            if self.kind == Kind::Ident && !self.starts_line() {
                self.missing_colon(param);
            }
            if self.stopped.is_some() {
                self.resume(start.at, Until::Item);
            }
            if !self.eat(Kind::Comma) {
                break;
            }
        }
        self.close(open);
        self.resume(open + 1, Until::Item);
        self.eat(Kind::RParen);
    }

    /// Reports `float2 uv TEXCOORD0`.
    fn missing_colon(&mut self, param: DeclId) {
        self.fail(|p| {
            let text = p.cx.names.get(p.name());
            let is_semantic = text.starts_with("SV_")
                || text
                    .bytes()
                    .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == b'_');
            let message = text!("expected ',' or ')', found '{text}'");
            let d = Diag::error(20001, p.span(), message);
            if !is_semantic {
                return d;
            }
            let name = p.cx.names.get(p.ast.decls[param].name);
            let place = Span::new(p.span().start, p.span().start);
            d.help(text!("a semantic needs a ':' before it: '{name} : {text}'"))
                .fix(place, ": ")
        });
    }

    pub(super) fn parameter(&mut self, modern: bool) -> DeclId {
        let (start, mods) = (self.place.at, self.mods.len());
        self.modifiers(Owner::Param);
        let mut d = if modern && self.is_modern_variable() {
            self.modern_variable(DeclKind::Param)
        } else {
            let ty = self.ty();
            self.variable_after_type(ty, !modern)
        };
        d.kind = DeclKind::Param;
        d.mods = self.take_mods(mods);
        d.span = self.span_from(start);
        d.parent = Some(self.container);
        self.declare(d.name, NameClass::default());
        self.ast.decls.push(d)
    }

    /// Whether a name comes before its type.
    pub(super) fn is_modern_variable(&self) -> bool {
        self.kind == Kind::Ident
            && matches!(
                self.next_kind(1),
                Kind::Colon
                    | Kind::Comma
                    | Kind::RParen
                    | Kind::RBrace
                    | Kind::RBracket
                    | Kind::LBrace
            )
    }

    /// `x : int : SEMANTIC = 3`. The semantics go to the end of `mods`.
    pub(super) fn modern_variable(&mut self, kind: DeclKind) -> Decl {
        let name = self.declared_name();
        let mut d = Decl::new(kind, name.name, name.span);
        d.is_modern = true;
        self.check_no_operator(name);
        d.ty = Some(if self.eat(Kind::Colon) {
            self.ty()
        } else {
            self.add(Expr::InferredType, name.span, name.span)
        });
        self.semantics();
        if self.eat(Kind::Assign) {
            d.init = Some(self.argument());
        }
        d
    }

    /// The name, the semantics and the value of a variable whose type has been read.
    fn variable_after_type(&mut self, ty: ExprId, may_be_unnamed: bool) -> Decl {
        let mut wraps = List::new();
        let name = self.declarator(&mut wraps, may_be_unnamed);
        self.variable_after_name(ty, name, &mut wraps)
    }

    pub(super) fn variable_after_name(
        &mut self,
        ty: ExprId,
        name: Declarator,
        wraps: &mut List<Wrap>,
    ) -> Decl {
        self.check_no_operator(name);
        let mut d = Decl::new(DeclKind::Var, name.name, name.span);
        d.ty = Some(self.wrap_type(ty, wraps));
        self.semantics();
        if self.eat(Kind::Assign) {
            d.init = Some(self.argument());
        }
        d
    }

    pub(super) fn check_no_operator(&mut self, name: Declarator) {
        if name.is_operator && self.stopped.is_none() {
            let d = Diag::error(20020, name.span, "only a function can be an operator")
                .help("write its parameters in parentheses after the sign");
            self.push(d);
        }
    }

    /// A body in braces, or `;`.
    pub(super) fn function_body(&mut self, head: Head, id: DeclId) {
        self.resume(head.start, Until::Head);
        if self.kind == Kind::Semi {
            if self.next_kind(1) != Kind::LBrace {
                return self.advance();
            }
            self.complain(|p| {
                Diag::error(
                    20102,
                    p.span(),
                    "this ';' separates the function from its body",
                )
                .here("remove this")
                .fix(p.span(), "")
            });
            self.advance();
        }
        if self.kind == Kind::LBrace {
            self.body_of(id);
        } else if self.starts_line() && self.stopped.is_none() {
            self.complain(|p| {
                let place = p.after_previous();
                let d = Diag::error(20001, place, "the function has no body");
                p.with_next(d.here("add '{ ... }', or ';' if it is defined elsewhere"))
            });
        } else {
            self.unexpected(20001, "'{' with the body of the function, or ';'");
        }
    }

    /// Skips the body of a declaration, and keeps what there is of it when its `}` is missing.
    pub(super) fn body_of(&mut self, id: DeclId) {
        let start = self.place.at;
        let body = self.braces();
        self.ast.decls[id].body = body;
        if body.is_none() && self.trying == 0 {
            let end = if self.stopped.is_some() {
                self.end
            } else {
                self.place.at
            };
            let range = TokenRange::new(start as u32, end as u32);
            self.ast.open_bodies.push((id, range));
        }
    }
    /// Skips `{ ... }`. When the last `}` is missing, that is reported.
    pub(super) fn braces(&mut self) -> Option<TokenRange> {
        let start = self.place.at;
        if self.kind != Kind::LBrace {
            self.unexpected(20001, "'{'");
            return None;
        }
        let mut depth = 0u32;
        for at in start..self.end {
            match self.tokens[at].kind {
                Kind::LBrace => depth += 1,
                Kind::RBrace => depth -= 1,
                Kind::End => break,
                _ => {}
            }
            if depth == 0 {
                self.go_to(Place {
                    at: at + 1,
                    half: false,
                });
                return Some(TokenRange::new(start as u32, at as u32 + 1));
            }
        }
        self.close_block(start);
        None
    }

    /// Reads the `}` of the block that began at the token `open`.
    pub(super) fn close_block(&mut self, open: usize) {
        if self.eat(Kind::RBrace) || self.stopped.is_some() {
            return;
        }
        if self.trying > 0 {
            return self.stop();
        }
        // The braces do not match, so the indentation has to tell which one is missing.
        let mut around = List::new();
        let mut culprit = None;
        let mut next = None;
        let own_indentation = self.indentation(open);
        let mut line_indentation = own_indentation;
        for at in open..self.end {
            let t = &self.tokens[at];
            let starts_line = t.flags & flags::LINE_START != 0;
            if starts_line {
                line_indentation = self.column(at);
            }
            match t.kind {
                Kind::LBrace => around.push((at, line_indentation)),
                Kind::RBrace => {
                    while let [_, .., (brace, indentation)] = around[..]
                        && starts_line
                        && line_indentation < indentation
                    {
                        culprit = culprit.or(Some(brace));
                        around.pop();
                    }
                    around.pop();
                }
                // What stands as far left as the block itself does not belong to it.
                Kind::Ident | Kind::LBracket
                    if starts_line && at > open && line_indentation <= own_indentation =>
                {
                    next = Some(at);
                    break;
                }
                _ => {}
            }
            if around.is_empty() {
                next = Some(at + 1);
                break;
            }
        }
        let brace = self.tokens[culprit.unwrap_or(open)].span();
        // A literal that is not closed takes the rest of the file with it, and has been reported.
        let is_cut = |d: &Diag| d.code == Code::upstream(10004) && d.span().start >= brace.start;
        if self.cx.diags.iter().any(is_cut) {
            self.stop();
        } else {
            self.fail(|p| {
                let d = Diag::error(20001, brace, "this '{' is never closed");
                p.with_end(d).help("add the missing '}'")
            });
        }
        if let Some(at) = next
            && self.halted.is_none()
        {
            self.stopped = None;
            self.go_to(Place { at, half: false });
        }
    }

    /// The column of the first token on the line of a token.
    fn indentation(&self, mut at: usize) -> u32 {
        while at > 0 && self.tokens[at].flags & flags::LINE_START == 0 {
            at -= 1;
        }
        self.column(at)
    }

    // Variables and functions that start with a type.

    pub(super) fn variables_or_function(&mut self, head: Head, ty: Option<ExprId>) {
        if ty.is_none() && self.next_kind(1) == Kind::Less && self.is_template() {
            return;
        }
        let mut inline = None;
        let ty = match ty {
            Some(ty) => ty,
            None if matches!(self.word(), Key::Struct | Key::Class | Key::Enum) => {
                let (id, ty) = self.declared(head);
                inline = Some(id);
                ty
            }
            None => {
                let start = self.place.at;
                let ty = self.simple_type(false);
                self.array_suffix(start, ty)
            }
        };
        if self.stopped.is_some() {
            return;
        }
        let ty = self.move_to_type(head.mods, ty);
        if inline.is_some() {
            // Slang needs no `;` after the `}` at the end of a line.
            let slang = !self.options.glsl && !self.options.hlsl;
            if self.eat(Kind::Semi) || slang && self.starts_line() {
                return;
            }
            // One name can still be that of a variable, on the next line as well.
            let is_next = match self.kind {
                Kind::Ident => self.next_kind(1) == Kind::Ident,
                Kind::Star | Kind::LParen => false,
                _ => self.starts_line() || self.kind == Kind::RBrace,
            };
            if is_next {
                self.expect(Kind::Semi);
                return;
            }
        } else if self.kind == Kind::Semi {
            self.complain(|p| {
                Diag::error(39999, p.span_from(head.start), "this declares nothing")
                    .help("add a name after the type")
            });
            return self.advance();
        }
        if self.kind == Kind::LBrace && !self.options.glsl {
            return self.block_of_glsl(head);
        }
        if self.kind == Kind::LParen && self.has_no_result_type(ty) {
            return;
        }
        let mut wraps = List::new();
        let mut name = self.declarator(&mut wraps, false);
        if self.kind == Kind::Less {
            self.skip_annotations();
        }
        if matches!(self.kind, Kind::LParen | Kind::Less) {
            let ty = self.wrap_type(ty, &mut wraps);
            if let Some(id) = inline {
                let span = self.ast.decls[id].name_span;
                self.complain(|_| {
                    Diag::error(30102, span, "a function cannot declare its result type")
                        .help("declare the type before the function")
                });
            }
            return self.function(head, ty, name);
        }
        let shared = self.mods.len();
        let mut shared_mods = None;
        let first = self.members.len();
        loop {
            let d = self.variable_after_name(ty, name, &mut wraps);
            // The next variables can already use this one.
            self.declare(d.name, NameClass::default());
            let mods = match shared_mods {
                Some(mods) if self.mods.len() == shared => mods,
                _ => {
                    let own = self.mods.len() > shared;
                    let mods = self.ast.mods.extend(self.mods[head.mods..].iter().copied());
                    self.mods.truncate(shared);
                    shared_mods = shared_mods.or((!own).then_some(mods));
                    mods
                }
            };
            let id = self.begin(head, d.kind, d.name, d.name_span);
            let generics = self.ast.decls[id].generics;
            self.ast.decls[id] = Decl {
                is_behind_type: inline.is_some(),
                parent: Some(self.container),
                generics,
                mods,
                span: self.span_from(head.start),
                ..d
            };
            self.members.push(id);
            self.check_place(id, head.generic.is_some());
            if !self.eat(Kind::Comma) {
                break;
            }
            name = self.declarator(&mut wraps, false);
        }
        if inline.is_some() || self.members.len() > first + 1 {
            self.share_words(inline, first, shared - head.mods);
        }
        if self.kind == Kind::LBrace {
            return self.block_of_glsl(head);
        }
        self.expect(Kind::Semi);
    }

    /// Finds out what the first `count` modifiers mean, which the variables from `members[first]` on share with each other and with a type before them.
    ///
    /// The type keeps only what is about types, because the rest is about the variables.
    fn share_words(&mut self, ty: Option<DeclId>, first: usize, count: usize) {
        if let Some(ty) = ty {
            let place = WordPlace::of(&self.ast, ty, self.options.glsl);
            let mut own = List::from(self.ast.mods(ty));
            own.retain(|m| match m.kind {
                ModKind::Word(w) => place.allows(w),
                ModKind::Idle(_) => false,
                _ => true,
            });
            self.ast.decls[ty].mods = self.ast.mods.extend(own.iter().copied());
        }
        for i in first..self.members.len() {
            self.overlook_words(self.members[i], count, true);
        }
    }

    /// Takes the meaning from those of the first `count` modifiers of a declaration that upstream overlooks there.
    pub(super) fn overlook_words(&mut self, d: DeclId, count: usize, is_shared: bool) {
        let place = WordPlace::of(&self.ast, d, self.options.glsl);
        for m in self.ast.decls[d].mods.iter().take(count) {
            let m = &mut self.ast.mods[m];
            if let ModKind::Word(w) = m.kind
                && !place.allows(w)
                && place.overlooks(w, is_shared)
            {
                m.kind = ModKind::Idle(w);
            }
        }
    }

    /// Reports `template<typename T> T f(T x);`, the way C++ writes generic parameters.
    fn is_template(&mut self) -> bool {
        let found = self.cx.names.get(self.name()) == "template";
        if found {
            self.fail(|p| {
                Diag::error(20001, p.span(), "there are no templates in Slang")
                    .help("write generic parameters after the name: 'T f<T>(T x)'")
            });
        }
        found
    }

    /// Reports `uniform Name { ... }` and `buffer Name { ... }` in other languages than GLSL.
    fn block_of_glsl(&mut self, head: Head) {
        let words = [head.start, self.place.at.saturating_sub(2)];
        let is_block = words.iter().any(|&at| {
            let word = self
                .tokens
                .get(at)
                .map_or("", |t| self.cx.names.get(t.text));
            matches!(word, "layout" | "uniform" | "in" | "out" | "buffer")
        });
        self.complain(|p| {
            let d = Diag::error(20001, p.span(), "expected ';', found '{'");
            match is_block {
                true => d.help(HELP_BLOCK),
                false => d,
            }
        });
        self.braces();
        // The name of an instance would look like the start of the next declaration.
        if !self.starts_line() && self.kind == Kind::Ident && self.next_kind(1) == Kind::Semi {
            self.advance();
        }
        self.eat(Kind::Semi);
    }

    /// Reports `main() { ... }`, and a macro call that is none. `ty` was read as the type of a declaration.
    fn has_no_result_type(&mut self, ty: ExprId) -> bool {
        let Expr::Name(name) = self.ast.exprs[ty] else {
            return false;
        };
        if self.class_of(name).is_some_and(|c| c.is_type) {
            return false;
        }
        let mut depth = 0u32;
        let mut n = 0;
        while self.next_kind(n) != Kind::End {
            match self.next_kind(n) {
                Kind::LParen => depth += 1,
                Kind::RParen => depth -= 1,
                _ => {}
            }
            n += 1;
            if depth == 0 {
                break;
            }
        }
        let (after, starts_line) = match self.next(n) {
            Some(t) => (t.kind, t.flags & flags::LINE_START != 0),
            None => (Kind::End, true),
        };
        // `int (x);` and `int (*x)[3], y;` are declarations.
        let is_function = after == Kind::LBrace || n == 2;
        if !is_function && !(starts_line || after == Kind::End) {
            return false;
        }
        self.fail(|p| {
            let name = p.cx.names.get(name);
            let span = p.span_of(ty);
            if is_function {
                let place = Span::new(span.start, span.start);
                return Diag::error(
                    20001,
                    span,
                    text!("the function '{name}' has no result type"),
                )
                .help(text!("write one before the name: 'void {name}(...)'"))
                .fix(place, "void ");
            }
            Diag::error(20001, span, text!("there is no macro '{name}'"))
                .help("only a macro can be called outside of a function")
        });
        true
    }

    fn function(&mut self, head: Head, ty: ExprId, name: Declarator) {
        let id = self.begin(head, DeclKind::Func, name.name, name.span);
        self.ast.decls[id].ty = Some(ty);
        self.generics(head, id);
        self.signature(id, false);
        self.function_body(head, id);
        self.end(head, id);
    }
}
