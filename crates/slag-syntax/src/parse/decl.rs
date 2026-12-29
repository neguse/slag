//! Declarations.

use super::container::UNSCOPED;
use super::modifier::{Owner, attribute_of_class};
use super::words::{Key, Start, Term};
use super::{NameClass, Nesting, Parser, Until};
use crate::ast::*;
use crate::token::{Kind, TokenRange};
use slag_base::{Diag, List, Name, Span, Text, text};

/// The name of `__subscript` declarations. No identifier looks like this.
pub(super) const SUBSCRIPT: &str = "operator[]";
const CTOR: &str = "$init";
const DEINIT: &str = "$deinit";

/// What was read before the kind of a declaration is known.
#[derive(Clone, Copy)]
pub(super) struct Head {
    /// The first token.
    pub(super) start: usize,
    /// Where the modifiers begin in `mods`.
    pub(super) mods: usize,
    /// The declaration that `__generic<...>` has begun.
    pub(super) generic: Option<DeclId>,
}

impl Parser<'_, '_> {
    /// Reads declarations to the end of `members`, up to the end of the input or the `}` for the `{` at the token `open`.
    pub(super) fn declarations(&mut self, open: Option<usize>) {
        loop {
            match (self.kind, open) {
                (Kind::End, None) => return,
                (Kind::End | Kind::RBrace, Some(open)) => return self.close_block(open),
                (Kind::RBrace, None) => {
                    self.complain(|p| {
                        Diag::error(20001, p.span(), "this `}` closes nothing")
                            .help("remove it, or look for a `{` that is missing before it")
                    });
                    self.advance();
                    continue;
                }
                _ => {}
            }
            let start = self.place;
            let made = self.members.len();
            if self.options.glsl && self.word() == Key::Precision {
                // Precision has no effect on any target.
                self.advance();
                self.advance();
                self.advance();
                self.expect(Kind::Semi);
            } else if self.enter(Nesting::Declaration) {
                let mods = self.mods.len();
                self.modifiers(Owner::Other);
                if self.word() == Key::Case && self.next_kind(1) == Kind::Ident {
                    self.lost_case();
                }
                self.declaration_with(start.at, mods, None);
                self.leave(Nesting::Declaration);
            }
            if self.stopped.is_some() {
                self.resume(start.at, Until::End);
                self.step_over(start);
            }
            if open.is_none() {
                self.ast.parts.push(ModulePart {
                    tokens: TokenRange::new(start.at as u32, self.place.at as u32),
                    members: (self.members.len() - made) as u32,
                });
            }
        }
    }

    /// Reports `case A = 1;` where neither an `enum` nor a `switch` is around it.
    fn lost_case(&mut self) {
        self.fail(|p| {
            Diag::error(30015, p.span(), "nothing here can have a `case`").help(
                "cases belong to a `switch` in a function, and those of an `enum` have no word before them: `enum E { A = 1 }`",
            )
        });
    }

    /// Reads a declaration after its modifiers, which are `mods[mods..]`. `start` is the first token of them.
    /// `ty` is the type of the variables, if it has been read already.
    pub(super) fn declaration_with(&mut self, start: usize, mods: usize, ty: Option<ExprId>) {
        let scope = self.locals.len();
        let first = self.members.len();
        let head = Head {
            start,
            mods,
            generic: None,
        };
        self.declaration_after(head, ty);
        self.mods.truncate(mods);
        // Names become visible after their declaration, and they hide words from then on.
        self.forget(scope);
        for i in first..self.members.len() {
            self.publish(self.members[i]);
        }
    }

    /// Makes the names of a declaration visible to what follows.
    fn publish(&mut self, id: DeclId) {
        let d = self.ast.decls[id];
        let class = |is_type, is_generic| NameClass {
            is_type,
            is_generic,
        };
        let class = match d.kind {
            DeclKind::Struct | DeclKind::Class | DeclKind::Enum | DeclKind::Interface => {
                class(true, true)
            }
            DeclKind::Func => class(false, true),
            DeclKind::TypeAlias => class(true, !d.generics.is_empty()),
            DeclKind::AssocType | DeclKind::GlobalTypeParam => class(true, false),
            DeclKind::Var
            | DeclKind::Let
            | DeclKind::Namespace
            | DeclKind::GlobalValueParam
            | DeclKind::Property => class(false, false),
            DeclKind::CBuffer | DeclKind::TBuffer | DeclKind::Block => {
                if let Some(instance) = d.init {
                    let mut e = self.ast.exprs[instance];
                    if let Expr::Index { base, .. } = e {
                        e = self.ast.exprs[base];
                    }
                    if let Expr::Name(name) = e {
                        self.declare(name, NameClass::default());
                    }
                } else {
                    for m in d.members.iter() {
                        self.publish(self.ast.members[m]);
                    }
                }
                return;
            }
            _ => return,
        };
        let unscoped = self.cx.names.lookup(UNSCOPED);
        if d.kind == DeclKind::Enum && unscoped.is_some_and(|n| self.ast.attr(id, n).is_some()) {
            for m in d.members.iter() {
                let case = self.ast.decls[self.ast.members[m]].name;
                self.declare(case, NameClass::default());
            }
        }
        self.declare(d.name, class);
    }

    pub(super) fn declaration_after(&mut self, head: Head, ty: Option<ExprId>) {
        if ty.is_some() {
            return self.variables_or_function(head, ty);
        }
        if let Key::Start(start) = self.keyword() {
            return self.word_declaration(head, start);
        }
        if self.options.glsl && self.is_glsl_block(head) {
            return self.glsl_block(head);
        }
        if self.options.glsl && self.is_said_later(head) {
            return self.said_later(head);
        }
        match self.kind {
            Kind::Semi => {
                self.advance();
                if self.mods.len() > head.mods {
                    let id = self.begin(head, DeclKind::Modifiers, Name::NONE, self.previous());
                    self.end(head, id);
                }
            }
            Kind::LBrace | Kind::LParen => {
                let help = "a declaration starts with a type, or with a word such as `struct`";
                self.fail(|p| {
                    let message = text!("{} starts no declaration", p.found());
                    Diag::error(20003, p.span(), message).help(help)
                });
            }
            _ => self.variables_or_function(head, None),
        }
    }

    /// Creates the declaration, or completes the one that `__generic` has begun.
    pub(super) fn begin(
        &mut self,
        head: Head,
        kind: DeclKind,
        name: Name,
        name_span: Span,
    ) -> DeclId {
        let mut d = Decl::new(kind, name, name_span);
        d.parent = Some(self.container);
        self.count();
        match head.generic {
            Some(id) => {
                d.generics = self.ast.decls[id].generics;
                self.ast.decls[id] = d;
                id
            }
            None => self.ast.decls.push(d),
        }
    }

    /// Stores the modifiers and the extent of a declaration, and adds it to its container.
    pub(super) fn end(&mut self, head: Head, id: DeclId) {
        let mods = self.take_mods(head.mods);
        let span = self.span_from(head.start);
        let d = &mut self.ast.decls[id];
        d.mods = mods;
        d.span = span;
        self.members.push(id);
        self.check_place(id, head.generic.is_some());
    }

    fn word_declaration(&mut self, head: Head, start: Start) {
        let word = self.span();
        let at = self.place.at;
        self.advance();
        match start {
            Start::Typedef => {
                let ty = self.type_or_struct(true);
                let mut wraps = List::new();
                let name = self.declarator(&mut wraps, false);
                self.check_no_operator(name);
                let ty = self.wrap_type(ty, &mut wraps);
                let id = self.begin(head, DeclKind::TypeAlias, name.name, name.span);
                self.ast.decls[id].ty = Some(ty);
                self.eat(Kind::Semi);
                self.end(head, id);
            }
            Start::TypeAlias => {
                self.warn_about_keyword();
                let id = self.begin_named(head, DeclKind::TypeAlias, "a name for the type");
                self.generics(head, id);
                self.wheres(id);
                if self.expect(Kind::Assign) {
                    self.ast.decls[id].ty = Some(self.ty());
                }
                self.expect(Kind::Semi);
                self.end(head, id);
            }
            Start::AssocType => {
                let id = self.begin_named(head, DeclKind::AssocType, "the name of the type");
                self.bases(id);
                self.wheres(id);
                self.expect(Kind::Semi);
                self.end(head, id);
            }
            Start::TypeParam => {
                let id = self.begin_named(head, DeclKind::GlobalTypeParam, "the name of the type");
                self.bases(id);
                self.expect(Kind::Semi);
                self.end(head, id);
            }
            Start::Constraint => {
                let id = self.begin(head, DeclKind::Other, Name::NONE, word);
                let (from, at) = (self.args.len(), self.place.at);
                let left = self.ty();
                // It has no name, so messages lead to the sign in its middle.
                self.ast.decls[id].name_span = self.span();
                let kind = if self.eat(Kind::EqEq) {
                    WhereKind::Equal
                } else {
                    self.expect(Kind::Colon);
                    WhereKind::Conforms
                };
                let right = self.ty();
                self.args.push(right);
                let right = self.take_args(from);
                let span = self.span_from(at);
                self.ast.decls[id].wheres = self.ast.wheres.extend([Where {
                    kind,
                    optional: false,
                    left,
                    right,
                    span,
                    token: self.ast.decls[id].name_span,
                }]);
                self.expect(Kind::Semi);
                self.end(head, id);
            }
            Start::AssocFunc => {
                let ty = self.ty();
                let name = self.declared_name();
                let id = self.begin(head, DeclKind::Other, name.name, name.span);
                self.ast.decls[id].ty = Some(ty);
                self.expect(Kind::Semi);
                self.end(head, id);
            }
            Start::CBuffer | Start::TBuffer => {
                let kind = match start {
                    Start::CBuffer => DeclKind::CBuffer,
                    _ => DeclKind::TBuffer,
                };
                self.buffer(head, kind);
            }
            Start::Generic => self.generic_declaration(head),
            Start::Extension => {
                let id = self.begin(head, DeclKind::Extension, Name::NONE, word);
                self.generics(head, id);
                let ty = self.ty();
                self.ast.decls[id].ty = Some(ty);
                self.ast.decls[id].name_span = self.span_of(ty);
                self.bases(id);
                self.wheres(id);
                self.container_body(head, id);
                self.end(head, id);
            }
            Start::Interface => {
                let id = self.begin_named(head, DeclKind::Interface, "the name of the interface");
                self.generics(head, id);
                self.bases(id);
                self.wheres(id);
                self.container_body(head, id);
                self.end(head, id);
            }
            Start::Func => {
                let id = self.begin_named(head, DeclKind::Func, "the name of the function");
                self.generics(head, id);
                self.signature(id, true);
                self.function_body(head, id);
                self.end(head, id);
            }
            Start::FuncExtension => {
                let id = self.begin(head, DeclKind::FuncExtension, Name::NONE, word);
                self.generics(head, id);
                if !matches!(self.keyword(), Key::Term(_)) {
                    self.unexpected(20003, "`__fwd_diff(f)` or a similar function");
                }
                let target = self.prefix_of_function_extension();
                self.ast.decls[id].init = Some(target);
                self.signature(id, true);
                self.function_body(head, id);
                self.end(head, id);
            }
            Start::Init => {
                let name = self.cx.names.add(CTOR);
                let id = self.begin(head, DeclKind::Ctor, name, word);
                self.generics(head, id);
                self.parameters_of(id, false);
                self.wheres(id);
                self.function_body(head, id);
                self.end(head, id);
            }
            Start::Deinit => {
                let name = self.cx.names.add(DEINIT);
                let id = self.begin(head, DeclKind::Deinit, name, word);
                if self.kind == Kind::LParen {
                    self.complain(|p| {
                        Diag::error(20105, p.span(), "`__deinit` has no parameters")
                            .help("write `__deinit { ... }`, because no program can call it")
                    });
                    self.parameters_of(id, false);
                }
                if self.kind == Kind::LBrace {
                    self.body_of(id);
                } else {
                    self.unexpected(20001, "`{`");
                }
                self.end(head, id);
            }
            Start::Subscript => {
                let name = self.cx.names.add(SUBSCRIPT);
                let id = self.begin(head, DeclKind::Subscript, name, word);
                self.generics(head, id);
                let open = self.span();
                self.parameters_of(id, false);
                if self.eat(Kind::Arrow) {
                    self.ast.decls[id].ty = Some(self.ty());
                } else {
                    self.complain(|p| {
                        Diag::error(
                            30901,
                            p.after_previous(),
                            "`__subscript` needs a result type",
                        )
                        .label(open, "it stands behind these parameters")
                        .help("write it after the parameters: `-> float`")
                    });
                    self.ast.decls[id].ty = Some(self.error_expr());
                }
                self.wheres(id);
                self.accessors(head, id);
                self.end(head, id);
            }
            Start::Property => {
                let (name, ty) = if self.is_modern_variable() {
                    let name = self.declared_name();
                    self.expect(Kind::Colon);
                    (name, self.ty())
                } else {
                    let ty = self.ty();
                    let mut wraps = List::new();
                    let name = self.declarator(&mut wraps, false);
                    (name, self.wrap_type(ty, &mut wraps))
                };
                self.check_no_operator(name);
                let id = self.begin(head, DeclKind::Property, name.name, name.span);
                self.ast.decls[id].ty = Some(ty);
                self.accessors(head, id);
                self.end(head, id);
            }
            Start::Semantic => {
                let id = self.begin_named(head, DeclKind::Semantic, "the name of the semantic");
                self.resume(head.start, Until::Head);
                self.accessors(head, id);
                self.end(head, id);
            }
            Start::Let | Start::Var => {
                let kind = match start {
                    Start::Let => DeclKind::Let,
                    _ => DeclKind::Var,
                };
                let mut d = self.modern_variable(kind);
                self.expect(Kind::Semi);
                let id = self.begin(head, kind, d.name, d.name_span);
                let begun = self.ast.decls[id];
                (d.parent, d.generics) = (begun.parent, begun.generics);
                self.ast.decls[id] = d;
                self.end(head, id);
            }
            Start::ValueParam => {
                let id = self.begin_named(head, DeclKind::GlobalValueParam, "a name");
                if self.eat(Kind::Colon) {
                    self.ast.decls[id].ty = Some(self.ty());
                }
                if self.eat(Kind::Assign) {
                    self.ast.decls[id].init = Some(self.argument());
                }
                self.expect(Kind::Semi);
                self.end(head, id);
            }
            Start::Namespace => self.namespace(head),
            Start::Using => {
                if self.keyword() == Key::Start(Start::Namespace) {
                    self.advance();
                }
                let used = self.expression();
                let id = self.begin(head, DeclKind::Using, Name::NONE, self.span_of(used));
                self.ast.decls[id].ty = Some(used);
                self.expect(Kind::Semi);
                self.end(head, id);
            }
            Start::Import => self.file_reference(head, DeclKind::Import),
            Start::Include => {
                self.becomes_module_of_2025();
                self.file_reference(head, DeclKind::Include);
            }
            Start::Implementing => self.file_reference(head, DeclKind::Implementing),
            Start::Module => {
                let (name, span) = match self.kind {
                    Kind::Str => (self.file_name(), self.previous()),
                    Kind::Ident => {
                        let name = self.name();
                        self.advance();
                        (name, self.previous())
                    }
                    _ => (Name::NONE, word),
                };
                let id = self.begin(head, DeclKind::ModuleName, name, span);
                self.expect(Kind::Semi);
                self.becomes_module_of_2025();
                self.end(head, id);
            }
            Start::RequireCapability => {
                let id = self.begin(head, DeclKind::RequireCapability, Name::NONE, word);
                let from = self.args.len();
                while self.kind == Kind::Ident {
                    let (at, name) = (self.place.at, self.name());
                    self.advance();
                    let name = self.add_from(at, Expr::Name(name));
                    self.args.push(name);
                    if !self.eat(Kind::Plus) {
                        self.eat(Kind::Comma);
                    }
                }
                self.ast.decls[id].bases = self.take_args(from);
                self.expect(Kind::Semi);
                self.end(head, id);
            }
            Start::Syntax => {
                let id = self.begin_named(head, DeclKind::Syntax, "a word");
                if self.eat(Kind::Colon) {
                    self.ast.decls[id].ty = Some(self.plain_name("the name of a class"));
                }
                let old = self.next_word(1);
                if self.eat(Kind::Assign) {
                    self.ast.decls[id].init = Some(self.plain_name("a word"));
                }
                self.expect(Kind::Semi);
                self.end(head, id);
                self.new_word(id, old);
            }
            Start::AttributeSyntax => self.attribute_declaration(head),
            Start::IgnoredBlock => {
                self.braces();
            }
            Start::TransparentBlock | Start::FileDecl => {
                // The members count as members of what is around the block.
                if self.kind == Kind::LBrace {
                    self.advance();
                    self.declarations(Some(at + 1));
                } else {
                    self.unexpected(20001, "`{`");
                }
            }
        }
    }

    /// Gives a word the meaning that its `syntax` declaration asks for. `old` is the word that it copies.
    fn new_word(&mut self, id: DeclId, old: Key) {
        let d = self.ast.decls[id];
        let class = match d.ty.map(|ty| self.ast.exprs[ty]) {
            Some(Expr::Name(class)) => self.cx.names.get(class),
            _ => "",
        };
        // The words of the core library have their meaning already.
        if Key::find(self.cx.names.get(d.name)) != Key::None {
            return;
        }
        if d.init.is_some() {
            self.new_words.insert(d.name, old);
        } else if class.ends_with("Modifier") {
            self.new_words.insert(d.name, Key::Library);
        }
    }

    pub(super) fn begin_named(&mut self, head: Head, kind: DeclKind, what: &str) -> DeclId {
        let (name, span) = (self.name(), self.span());
        let read = self.expect_name(what);
        self.begin(head, kind, if read { name } else { Name::NONE }, span)
    }

    pub(super) fn plain_name(&mut self, what: &str) -> ExprId {
        let (at, name) = (self.place.at, self.name());
        self.expect_name(what);
        self.add_from(at, Expr::Name(name))
    }

    /// `__fwd_diff(f)` in `__func_extension __fwd_diff(f)(...)`, without the parameters that follow it.
    fn prefix_of_function_extension(&mut self) -> ExprId {
        let start = self.place.at;
        let Key::Term(Term::Special(what)) = self.word() else {
            self.unexpected(20003, "`__fwd_diff(f)` or a similar function");
            return self.error_expr();
        };
        self.advance();
        let e = self.special(what);
        self.add_from(start, e)
    }

    /// `import a.b;` or `import "a/b";`
    fn file_reference(&mut self, head: Head, kind: DeclKind) {
        let at = self.place.at;
        let name = if self.kind == Kind::Str {
            self.file_name()
        } else {
            let mut path = Text::new();
            loop {
                path.push_str(self.cx.names.get(self.name()));
                if !self.expect_name("the name of a module") || !self.eat(Kind::Dot) {
                    break;
                }
                path.push('/');
            }
            self.cx.names.add(&path)
        };
        let id = self.begin(head, kind, name, self.span_from(at));
        if kind == DeclKind::Import && self.cx.names.get(name) == "glsl" {
            self.check_glsl_import(at);
        }
        self.expect(Kind::Semi);
        self.end(head, id);
    }

    fn check_glsl_import(&mut self, at: usize) {
        let span = self.span_from(at);
        if self.options.glsl {
            self.push(Diag::warning(
                119,
                span,
                "GLSL source always imports the module `glsl`, so this `import` can go",
            ));
        } else if self.options.hlsl {
            let d = Diag::warning(125, span, "the module `glsl` changes operators of HLSL");
            self.push(d.help(
                "its declarations and its rules for operators can conflict with those of HLSL",
            ));
        } else if self.options.version >= 2027 {
            let d = Diag::error(124, span, "Slang 202c cannot import the module `glsl`");
            self.push(d.help("make the file a GLSL file instead"));
        }
    }

    /// `attribute_syntax [name(param : type = value)] : Class;`, where the class may be missing.
    fn attribute_declaration(&mut self, head: Head) {
        let open = self.place.at;
        if self.kind != Kind::LBracket {
            return self.unexpected(20001, "`[` and the name of the attribute");
        }
        self.advance();
        let id = self.begin_named(head, DeclKind::Attribute, "the name of the attribute");
        let own = self.ast.decls[id].name;
        if !own.is_none() {
            let key = attribute_key(self.cx.names.get(own));
            self.ast.decls[id].name = self.cx.names.add(&key);
        }
        if self.kind == Kind::LParen {
            let open = self.place.at;
            self.advance();
            let from = self.members.len();
            while !matches!(self.kind, Kind::RParen | Kind::End) {
                let start = self.place.at;
                let (name, span) = (self.name(), self.span());
                self.expect_name("the name of a parameter");
                let mut d = Decl::new(DeclKind::Param, name, span);
                d.parent = Some(id);
                if self.eat(Kind::Colon) {
                    d.ty = Some(self.ty());
                }
                if self.eat(Kind::Assign) {
                    d.init = Some(self.argument());
                }
                d.span = self.span_from(start);
                let param = self.ast.decls.push(d);
                self.members.push(param);
                if !self.eat(Kind::Comma) {
                    break;
                }
            }
            self.close(open);
            self.ast.decls[id].params = self.take_members(from);
        }
        self.close(open);
        if self.eat(Kind::Colon) {
            let class = self.name();
            if let Some(known) = attribute_of_class(self.cx.names.get(class)) {
                let known = self.cx.names.add(known);
                self.respelled.push((own, known));
            }
            self.ast.decls[id].ty = Some(self.plain_name("the name of a class"));
        }
        self.expect(Kind::Semi);
        self.end(head, id);
    }
}
