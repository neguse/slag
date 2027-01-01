//! Tokens to a syntax tree.
//!
//! The parser is one pass of recursive descent. Two things about it are not obvious.
//!
//! An error moves the cursor to the end of the input. Everything that is being read then ends by itself, because nothing continues at the end.
//! The nearest list, statement or declaration around the error puts the cursor back behind the error and goes on, which [`Parser::resume`] does.
//! So one mistake gives one message, and no function has to return an error.
//!
//! Where the grammar is ambiguous, the parser tries one reading and takes everything back when it fails, which [`Parser::attempt`] does.
//! A failed attempt is an error without a message. It is remembered, because attempts inside of attempts would otherwise take exponential time.

mod asm;
mod container;
mod decl;
mod expr;
mod func;
mod generic;
mod modifier;
mod native;
mod place;
mod stmt;
mod types;
mod words;

pub use modifier::{SPELLINGS, attribute_name};

use crate::ast::*;
use crate::token::{Kind, Token, TokenId, TokenRange, Tokens, flags};
use crate::{Context, codes};
use slag_base::{
    Diag, Diags, List, Map, Name, Range, Set, Severity, Span, Stop, Table, Text, text,
};
use words::{Key, is_numeric_type};

/// What the source language is like in one translation unit.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Options {
    /// The language version: 2018, 2025, 2026 or 2027. A body needs [`Ast::version`] of its module.
    pub version: u32,
    /// Words and forms that only GLSL has are accepted.
    pub glsl: bool,
    /// Forms that only HLSL has are accepted: `unsigned int`, declarations as conditions, and `class` for `struct`.
    pub hlsl: bool,
    /// The core library may use words that other modules may not.
    pub library: bool,
    /// Forms that may still change have a meaning: `__func_extension`.
    pub experimental: bool,
    pub dialect: Dialect,
}

/// Rules of older sources that a host asks for. The core library never has them.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Dialect {
    /// A shader can assign to what the host sets, if the source is HLSL. Each run changes a copy of its own.
    pub mutable_parameters: bool,
    /// An `enum` without `class` puts its cases into the scope around it.
    pub unscoped_enums: bool,
    /// Methods of HLSL that do not say what they do with `this` may change it.
    pub mutating_methods: bool,
    /// `<string name = "x";>` after the name of a variable tells something to a tool and has no meaning here.
    pub annotations: bool,
    /// Every interface and type can be used with `dyn`, whatever the version of the language says.
    pub free_dyn: bool,
    /// A block such as a `cbuffer` that names no variable is a variable with its own name. Its members are still visible beside it.
    pub named_blocks: bool,
    /// A variable without an initial value starts with zeros, or with what its type says about its fields.
    pub zeroed_variables: bool,
}

impl Dialect {
    pub const NONE: Dialect = Dialect {
        mutable_parameters: false,
        unscoped_enums: false,
        mutating_methods: false,
        annotations: false,
        free_dyn: false,
        named_blocks: false,
        zeroed_variables: false,
    };
}

/// What a name stands for, as far as the parser needs to know.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct NameClass {
    pub is_type: bool,
    /// `<` after the name starts a list of arguments.
    ///
    /// This holds for everything with generic parameters, and also for every function, structure, class, enumeration and interface without them.
    /// Nobody compares those, so upstream reports a wrong list of arguments instead.
    pub is_generic: bool,
}

/// Tells the parser of a body what the names outside the body are.
pub trait Oracle {
    /// `None` when the name is not declared. Names of the core library are declared too.
    ///
    /// The words that the core library declares with `syntax`, such as `const`, do not count.
    /// Any other answer than `None` for them takes away their special meaning.
    fn classify(&mut self, name: Name) -> Option<NameClass>;

    /// Whether `<` after this expression compares it, although it could also start a list of arguments.
    /// This matters for members of values, of which the parser knows nothing.
    fn is_compared(&self, value: Span) -> bool {
        let _ = value;
        false
    }
    /// What `a::b::c` stands for, when the first name is not declared in the body.
    /// Without an answer, the white space in `(a::b) - c` decides whether it is a cast.
    fn classify_path(&mut self, path: &[Name]) -> Option<NameClass> {
        let _ = path;
        None
    }
}

/// Reads all declarations of a translation unit. Bodies of functions are only skipped.
pub fn parse_module(tokens: &Tokens, options: Options, cx: &mut Context) -> Result<Ast, Stop> {
    let mut p = Parser::new(tokens, 0..tokens.len(), options, None, cx);
    let root = p.new_root(DeclKind::Module);
    let members = p.members.len();
    p.declarations(None);
    p.ast.decls[root].members = p.take_members(members);
    p.ast.version = p.options.version;
    p.finish().map(|(ast, _)| ast)
}

/// Reads the body of a function, which `range` gives with its braces.
pub fn parse_body(
    tokens: &Tokens,
    range: TokenRange,
    options: Options,
    oracle: &mut dyn Oracle,
    cx: &mut Context,
) -> Result<(Ast, StmtId), Stop> {
    let range = range.start as usize..range.end as usize;
    let mut p = Parser::new(tokens, range, options, Some(oracle), cx);
    p.new_root(DeclKind::Scope);
    let body = p.block();
    p.finish().map(|(ast, _)| (ast, body))
}

/// Reads one expression from the front of `range`, and says where it ends.
pub fn parse_expression(
    tokens: &Tokens,
    range: TokenRange,
    options: Options,
    oracle: &mut dyn Oracle,
    cx: &mut Context,
) -> Result<(Ast, ExprId, TokenId), Stop> {
    let range = range.start as usize..range.end as usize;
    let mut p = Parser::new(tokens, range, options, Some(oracle), cx);
    p.new_root(DeclKind::Scope);
    let e = p.expression();
    p.finish()
        .map(|(ast, end)| (ast, e, TokenId(end.at as u32)))
}

/// How much nesting is allowed, where a level counts as much as its [`Nesting`] says.
///
/// The compiler runs on threads with half a megabyte of stack, and the parser must leave half of that to the others.
const MAX_DEPTH: u32 = 200;

/// The share of the stack that a level of nesting takes, compared with a level of an expression.
#[derive(Clone, Copy)]
enum Nesting {
    Expression = 1,
    Statement = 2,
    Declaration = 4,
}

/// After this many errors, more of them do not help.
const MAX_ERRORS: u32 = 100;

/// A place between two tokens, or in the middle of `>>`.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Place {
    at: usize,
    half: bool,
}

/// A reading that may fail.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Guess {
    GenericArgs,
    Parenthesized,
    TypeInParentheses,
    Declaration,
    Condition,
    /// Words before `case` or `default`.
    Label,
}

/// A name that the text read so far declares.
struct Local {
    name: Name,
    class: NameClass,
    /// The entry that this one hides, plus one.
    hides: u32,
    is_word: bool,
}

/// The lengths of everything that grows while the parser reads.
struct Mark {
    place: Place,
    ast: [usize; 15],
    runs: [usize; 5],
    found: usize,
    errors: u32,
    locals: usize,
    depth: u32,
    angles: u32,
    container: DeclId,
}

/// Where to go on after an error.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Until {
    /// The next `,` or the bracket that closes the list.
    Item,
    /// The `{` or `;` after the head of a declaration.
    Head,
    /// The end of a statement or a declaration.
    End,
}

struct Parser<'a, 'b> {
    tokens: &'a [Token],
    cx: &'a mut Context<'b>,
    /// Present while a body is read.
    oracle: Option<&'a mut dyn Oracle>,
    options: Options,

    place: Place,
    /// The input ends before this token.
    end: usize,
    /// The kind of the token at the cursor, and [`Kind::End`] at the end.
    kind: Kind,

    ast: Ast,
    // Lists that are being read. A finished one moves to the tree, where its elements lie next to each other.
    args: List<ExprId>,
    items: List<StmtId>,
    members: List<DeclId>,
    mods: List<Modifier>,
    wheres: List<Where>,

    found: List<Diag>,
    errors: u32,
    /// The place of the last error, which is not reported a second time.
    reported: Option<Place>,
    /// Where the error is, while the cursor is at the end because of it.
    stopped: Option<Place>,
    /// Nothing more is read, because of a limit.
    halted: Option<Halt>,
    /// The number of attempts that are under way.
    trying: u32,
    failed: Set<(u32, Guess)>,

    depth: u32,
    /// The greatest depth so far.
    deepest: u32,
    /// How many expressions lie inside of each other in each expression, itself included.
    ///
    /// `a.b.c` is read in a loop, but whoever walks over the tree goes down from the last name to the first.
    heights: Table<ExprId, u8>,
    /// Inside of `<...>` and not inside of brackets there, where `>` closes the list.
    angles: u32,
    /// The declaration to which new declarations belong.
    container: DeclId,
    /// The attributes that the program has given another name, by that name.
    respelled: List<(Name, Name)>,

    locals: List<Local>,
    /// The index of the innermost entry of a name in `locals`, plus one.
    latest: Map<Name, u32>,
    /// How many of `locals` have the name of a word that can be hidden.
    hidden_words: u32,
    /// What the oracle has said about words.
    asked: List<(Name, bool)>,

    /// One bit for each token from `first` on. See [`Parser::look_ahead`].
    hints: List<u64>,
    first: usize,
    /// The word at the cursor, with the place for which it was looked up.
    word: (usize, Key),
    /// Words that `syntax` declarations have added. They are known only while the module itself is read.
    new_words: Map<Name, Key>,
    unnamed: u32,
}

#[derive(Clone, Copy)]
enum Halt {
    Stop(Stop),
    TooManyErrors,
    TooDeep(Span),
}

impl<'a, 'b> Parser<'a, 'b> {
    fn new(
        tokens: &'a Tokens,
        range: core::ops::Range<usize>,
        options: Options,
        oracle: Option<&'a mut dyn Oracle>,
        cx: &'a mut Context<'b>,
    ) -> Self {
        let mut p = Parser {
            tokens: tokens.as_slice(),
            cx,
            oracle,
            options,
            place: Place { at: 0, half: false },
            end: range.end,
            kind: Kind::End,
            ast: Ast::default(),
            args: List::new(),
            items: List::new(),
            members: List::new(),
            mods: List::new(),
            wheres: List::new(),
            found: List::new(),
            errors: 0,
            reported: None,
            stopped: None,
            halted: None,
            trying: 0,
            failed: Set::new(),
            depth: 0,
            deepest: 0,
            heights: Table::new(),
            angles: 0,
            container: DeclId(0),
            respelled: List::new(),
            locals: List::new(),
            latest: Map::new(),
            hidden_words: 0,
            asked: List::new(),
            hints: List::new(),
            first: range.start,
            word: (usize::MAX, Key::None),
            new_words: Map::new(),
            unnamed: 0,
        };
        p.ast.version = options.version;
        p.look_ahead();
        p.go_to(Place {
            at: range.start,
            half: false,
        });
        p
    }

    fn new_root(&mut self, kind: DeclKind) -> DeclId {
        let root = self
            .ast
            .decls
            .push(Decl::new(kind, Name::NONE, self.span()));
        self.ast.root = Some(root);
        self.container = root;
        root
    }

    fn finish(mut self) -> Result<(Ast, Place), Stop> {
        for d in self.ast.decls.ids() {
            let count = self.ast.decls[d].mods.len();
            self.ast.overlook_words(d, count, false, self.options.glsl);
        }
        for d in self.found {
            self.cx.diags.push(d);
        }
        match self.halted {
            Some(Halt::Stop(stop)) => return Err(stop),
            Some(Halt::TooDeep(span)) => {
                let message = "the code is nested too deeply here";
                self.cx.diags.push(
                    Diag::new(Severity::Error, codes::TOO_DEEP, span, message)
                        .help("move the inner part into a variable or a function of its own"),
                );
            }
            Some(Halt::TooManyErrors) | None => {}
        }
        Ok((self.ast, self.stopped.unwrap_or(self.place)))
    }

    /// Answers two questions about brackets for the whole input, in one pass from the back.
    ///
    /// For `<`: does a `>` follow that would close it? Without one, reading a list of arguments cannot succeed.
    /// For `(`: does `=>` follow after the matching `)`? Then it starts the parameters of a lambda.
    /// Searching forward from each of them would take quadratic time.
    fn look_ahead(&mut self) {
        let start = self.first;
        self.hints.resize((self.end - start).div_ceil(64) + 1, 0);
        // The brackets around the current token, each with the number of `>` that are not matched yet.
        let mut around: List<(Kind, bool, u32)> = List::new();
        let mut open = 0u32;
        let mut after = Kind::End;
        for at in (start..self.end).rev() {
            let kind = self.tokens[at].kind;
            let bit = at - start;
            match kind {
                Kind::RParen | Kind::RBracket | Kind::RBrace => {
                    around.push((kind, after == Kind::FatArrow, open));
                    open = 0;
                }
                Kind::LParen | Kind::LBracket | Kind::LBrace => match around.last() {
                    Some(&(closer, lambda, outside)) if closer == closer_of(kind) => {
                        if kind == Kind::LParen && lambda {
                            self.hints[bit / 64] |= 1 << (bit % 64);
                        }
                        around.pop();
                        open = outside;
                    }
                    _ => open = 0,
                },
                Kind::Semi => open = 0,
                Kind::Greater => open += 1,
                Kind::Shr => open += 2,
                Kind::Less if open > 0 => {
                    open -= 1;
                    self.hints[bit / 64] |= 1 << (bit % 64);
                }
                _ => {}
            }
            after = kind;
        }
    }

    fn hint(&self) -> bool {
        let bit = self.place.at - self.first;
        self.hints[bit / 64] >> (bit % 64) & 1 != 0
    }

    // The cursor.

    fn go_to(&mut self, place: Place) {
        self.place = place;
        self.kind = match self.tokens.get(place.at) {
            Some(_) if place.at >= self.end || self.halted.is_some() => Kind::End,
            Some(_) if place.half => Kind::Greater,
            Some(t) => t.kind,
            None => Kind::End,
        };
    }

    fn advance(&mut self) {
        if self.kind != Kind::End {
            self.go_to(Place {
                at: self.place.at + 1,
                half: false,
            });
        }
    }

    fn eat(&mut self, kind: Kind) -> bool {
        let found = self.kind == kind;
        if found {
            self.advance();
        }
        found
    }

    /// The token `n` places after the cursor.
    fn next(&self, n: usize) -> Option<&Token> {
        let at = self.place.at + n;
        (at < self.end && self.stopped.is_none())
            .then(|| self.tokens.get(at))
            .flatten()
    }

    fn next_kind(&self, n: usize) -> Kind {
        self.next(n).map_or(Kind::End, |t| t.kind)
    }

    fn next_word(&self, n: usize) -> Key {
        match self.next(n) {
            Some(t) if t.kind == Kind::Ident => {
                let new = self.new_words.get(&t.text);
                new.map_or_else(|| Key::find(self.cx.names.get(t.text)), |key| *key)
            }
            _ => Key::None,
        }
    }

    /// The text of the token at the cursor.
    fn name(&self) -> Name {
        self.next(0).map_or(Name::NONE, |t| t.text)
    }

    /// The word at the cursor, whether the user has hidden its meaning or not.
    fn word(&mut self) -> Key {
        if self.kind != Kind::Ident {
            return Key::None;
        }
        if self.word.0 != self.place.at {
            self.word = (self.place.at, self.next_word(0));
        }
        self.word.1
    }

    fn eat_word(&mut self, key: Key) -> bool {
        let found = self.word() == key;
        if found {
            self.advance();
        }
        found
    }

    /// The word at the cursor. A name that the user has declared is no word.
    fn keyword(&mut self) -> Key {
        let key = self.word();
        if key.can_be_hidden() && self.is_hidden(self.name()) {
            Key::None
        } else {
            key
        }
    }

    fn starts_line(&self) -> bool {
        self.kind == Kind::End
            || self
                .next(0)
                .is_some_and(|t| t.flags & flags::LINE_START != 0)
    }

    // Positions.

    /// Where the cursor would be without an error.
    fn here(&self) -> Place {
        self.stopped.unwrap_or(self.place)
    }

    /// The token at the cursor, or the empty place after the last one.
    fn span(&self) -> Span {
        let Place { at, half } = self.here();
        match self.tokens.get(at) {
            Some(t) if at < self.end && t.kind != Kind::End => {
                Span::at(t.loc.offset(half as usize), t.len as usize - half as usize)
            }
            _ => self.after_previous(),
        }
    }

    fn previous(&self) -> Span {
        let Place { at, half } = self.here();
        match self.tokens.get((at + half as usize).wrapping_sub(1)) {
            Some(t) if half => Span::at(t.loc, 1),
            Some(t) => t.span(),
            None => Span::NONE,
        }
    }

    /// Whether the previous token comes from the call of a macro that is never closed.
    fn is_cut_off(&self) -> bool {
        let last = self.tokens.get(self.here().at.wrapping_sub(1));
        last.is_some_and(|t| t.flags & flags::CUT_OFF != 0)
    }
    /// The empty place after the previous token. After a macro call, that is the end of the call.
    fn after_previous(&self) -> Span {
        let end = self.cx.sources.visible(self.previous()).end;
        Span::new(end, end)
    }

    /// The empty place where the statement ends that was read last.
    ///
    /// `struct A = B` and the attributes on the next line look like an array when the `;` between them is missing.
    fn end_of_statement(&self) -> Span {
        let mut at = self.here().at;
        while let Some(t) = self.tokens.get(at.wrapping_sub(1))
            && t.kind == Kind::RBracket
            && let Some(open) = self.opener_of(at - 1)
            && self.tokens[open].flags & flags::LINE_START != 0
        {
            at = open;
        }
        match at.checked_sub(1).filter(|_| at < self.here().at) {
            Some(before) => {
                let end = self.cx.sources.visible(self.tokens[before].span()).end;
                Span::new(end, end)
            }
            None => self.after_previous(),
        }
    }
    /// The `[` that belongs to the `]` at a token.
    fn opener_of(&self, closer: usize) -> Option<usize> {
        let mut depth = 0u32;
        for at in (0..=closer).rev() {
            match self.tokens[at].kind {
                Kind::RBracket => depth += 1,
                Kind::LBracket if depth == 1 => return Some(at),
                Kind::LBracket => depth -= 1,
                _ => {}
            }
        }
        None
    }

    /// Shows also what stands where something is missing, because the place to add that can be on a line before.
    fn with_next(&self, d: Diag) -> Diag {
        if self.kind == Kind::End {
            return self.with_end(d);
        }
        d.label(self.span(), "this follows instead")
    }
    /// Shows also where the file ends, unless that is the place of the message.
    fn with_end(&self, d: Diag) -> Diag {
        match self.tokens.get(self.tokens.len().wrapping_sub(1)) {
            Some(t) if t.kind == Kind::End && t.loc != d.span().start => {
                d.label(Span::at(t.loc, 0), "the file ends here")
            }
            _ => d,
        }
    }

    /// From the token `start` to the last one that was read.
    fn span_from(&self, start: usize) -> Span {
        if self.here().at <= start {
            return self.span();
        }
        self.tokens[start].span().to(self.previous())
    }

    /// The token at `start`. Nothing is left to read once an error has stopped the parser, and what begins there is empty.
    fn first_at(&self, start: usize) -> Span {
        self.tokens.get(start).map_or(self.span(), Token::span)
    }

    // Nodes.

    /// Adds an expression for which the token `token` stands.
    fn add(&mut self, e: Expr, span: Span, token: Span) -> ExprId {
        let height = |e: ExprId| self.heights[e] as u32;
        let (parts, args) = e.parts();
        let args = self.ast.args(args).iter().map(|&a| height(a)).max();
        let mut tallest = args.unwrap_or(0);
        for (i, part) in parts.into_iter().enumerate() {
            let Some(part) = part else { continue };
            // Chains of operators such as `a + b + c` can be long, so everyone goes through them in a loop.
            let is_chain = i == 0
                && matches!(e, Expr::Binary { .. })
                && matches!(self.ast.exprs[part], Expr::Binary { .. });
            tallest = tallest.max(height(part) - is_chain as u32);
        }
        self.add_over(tallest, e, span, token)
    }

    /// Adds an expression with `inside` levels below it.
    fn add_over(&mut self, inside: u32, e: Expr, span: Span, token: Span) -> ExprId {
        self.count();
        let is_fine = self.depth + inside < MAX_DEPTH;
        if !is_fine {
            self.too_deep(span);
        }
        let (e, height) = if is_fine {
            (e, inside + 1)
        } else {
            (Expr::Error, 1)
        };
        self.heights.push(height as u8);
        self.ast.expr_spans.push(span);
        self.ast.expr_tokens.push(token);
        self.ast.exprs.push(e)
    }

    /// Adds an expression that began at the token `start`.
    fn add_from(&mut self, start: usize, e: Expr) -> ExprId {
        let first = self.first_at(start);
        self.add_with(start, first, e)
    }

    /// Adds an expression that began at the token `start`, and for which another token stands.
    fn add_with(&mut self, start: usize, token: Span, e: Expr) -> ExprId {
        let span = self.span_from(start);
        self.add(e, span, token)
    }

    fn error_expr(&mut self) -> ExprId {
        self.add(Expr::Error, self.span(), self.span())
    }

    fn add_stmt(&mut self, start: usize, s: Stmt) -> StmtId {
        self.count();
        self.ast.stmt_spans.push(self.span_from(start));
        self.ast.stmts.push(s)
    }

    fn span_of(&self, e: ExprId) -> Span {
        self.ast.expr_spans[e]
    }

    fn count(&mut self) {
        self.cx.meter.work(1);
        let bytes = || self.ast.bytes() + size_of_val(self.tokens);
        if let Err(stop) = self.cx.check(bytes)
            && self.halted.is_none()
        {
            self.halted = Some(Halt::Stop(stop));
            self.stop();
        }
    }

    fn take_args(&mut self, from: usize) -> Range<ArgId> {
        let taken = self.ast.args.extend(self.args[from..].iter().copied());
        self.args.truncate(from);
        taken
    }

    fn take_items(&mut self, from: usize) -> Range<ItemId> {
        let taken = self.ast.items.extend(self.items[from..].iter().copied());
        self.items.truncate(from);
        taken
    }

    fn take_members(&mut self, from: usize) -> Range<MemberId> {
        let taken = self
            .ast
            .members
            .extend(self.members[from..].iter().copied());
        self.members.truncate(from);
        taken
    }

    fn take_mods(&mut self, from: usize) -> Range<ModId> {
        let taken = self.ast.mods.extend(self.mods[from..].iter().copied());
        self.mods.truncate(from);
        taken
    }

    // Names.

    fn is_hidden(&mut self, word: Name) -> bool {
        if self.hidden_words > 0 && self.local(word).is_some() {
            return true;
        }
        let Some(oracle) = &mut self.oracle else {
            return false;
        };
        if let Some((_, answer)) = self.asked.iter().find(|(name, _)| *name == word) {
            return *answer;
        }
        let answer = oracle.classify(word).is_some();
        self.asked.push((word, answer));
        answer
    }

    fn local(&self, name: Name) -> Option<NameClass> {
        let at = *self.latest.get(&name)?;
        Some(self.locals[at.checked_sub(1)? as usize].class)
    }

    fn declare(&mut self, name: Name, class: NameClass) {
        if name.is_none() {
            return;
        }
        let is_word = Key::find(self.cx.names.get(name)).can_be_hidden();
        self.hidden_words += is_word as u32;
        let latest = self.latest.get_or_insert_with(name, || 0);
        self.locals.push(Local {
            name,
            class,
            hides: *latest,
            is_word,
        });
        *latest = self.locals.len() as u32;
    }

    /// Ends the scope that began when `locals` had this length.
    fn forget(&mut self, from: usize) {
        while self.locals.len() > from {
            if let Some(l) = self.locals.pop() {
                self.hidden_words -= l.is_word as u32;
                self.latest.insert(l.name, l.hides);
            }
        }
    }

    /// What a name stands for, as far as it is known here.
    fn class_of(&mut self, name: Name) -> Option<NameClass> {
        if let Some(class) = self.local(name) {
            return Some(class);
        }
        match &mut self.oracle {
            Some(oracle) => oracle.classify(name),
            None => is_numeric_type(self.cx.names.get(name)).then_some(NameClass {
                is_type: true,
                is_generic: false,
            }),
        }
    }

    // Errors.

    /// Leaves everything that is being read, up to the next [`Parser::resume`] or [`Parser::attempt`].
    fn stop(&mut self) {
        if self.stopped.is_none() {
            self.stopped = Some(self.place);
            self.place = Place {
                at: self.end,
                half: false,
            };
            self.kind = Kind::End;
        }
    }

    /// Reports an error and goes on as if it were not there.
    fn complain(&mut self, problem: impl FnOnce(&mut Self) -> Diag) {
        if self.stopped.is_some() {
            return;
        }
        if self.trying > 0 {
            self.stop();
        } else if self.reported != Some(self.place) {
            self.reported = Some(self.place);
            let d = problem(self);
            self.push(d);
        }
    }

    /// Reports an error after which nobody can tell what the code means.
    fn fail(&mut self, problem: impl FnOnce(&mut Self) -> Diag) {
        // An invalid token has been reported by the stage that made it.
        if self.kind != Kind::Invalid {
            self.complain(problem);
        }
        self.stop();
    }

    fn push(&mut self, d: Diag) {
        self.errors += (d.severity == Severity::Error) as u32;
        self.found.push(d);
        if self.errors >= MAX_ERRORS && self.trying == 0 && self.halted.is_none() {
            self.halted = Some(Halt::TooManyErrors);
            self.stop();
        }
    }

    /// Passes on what a function of [`crate::literal`] has reported.
    fn push_all(&mut self, diags: Diags) {
        for d in diags.iter() {
            self.push(d.clone());
        }
    }

    /// The token at the cursor, as a message names it.
    fn found(&self) -> Text {
        match self.next(0) {
            Some(t) if !t.text.is_none() => text!("'{}'", self.cx.names.get(t.text)),
            Some(t) if t.kind != Kind::End => text!("'{}'", t.kind.text()),
            _ => Text::from("the end of the file"),
        }
    }

    /// Reports that something else has to follow. `expected` says what, with an article.
    fn unexpected(&mut self, code: u32, expected: &str) {
        self.fail(|p| {
            // What is missing at the end of a line is added there. The next line has nothing to do with it.
            let before = p.place.at.checked_sub(1).map(|at| &p.tokens[at]);
            if let Some(t) = before.filter(|t| p.starts_line() && is_unfinished(t.kind)) {
                let message = text!("expected {expected} after '{}'", t.kind.text());
                return p.with_next(Diag::error(code, p.after_previous(), message));
            }
            let message = text!("expected {expected}, found {}", p.found());
            let d = Diag::error(code, p.span(), message);
            match p.kind {
                Kind::At => d.help(
                    "Slang has no '@': it writes '[shader(\"vertex\")]' for '@vertex', and 'uint i : SV_VertexID' for '@builtin(vertex_index) i: u32'",
                ),
                _ => d,
            }
        });
    }

    /// Reads a token that has to be here.
    ///
    /// When it was only left out, that is reported and the result is true, as if it were there.
    fn expect(&mut self, kind: Kind) -> bool {
        self.expect_after(kind, None)
    }

    /// Reads the bracket that closes the one at the token `open`.
    fn close(&mut self, open: usize) -> bool {
        self.expect_after(closer_of(self.tokens[open].kind), Some(open))
    }

    fn expect_after(&mut self, kind: Kind, open: Option<usize>) -> bool {
        if self.eat(kind) {
            return true;
        }
        if self.stopped.is_some() || self.trying > 0 {
            self.stop();
            return false;
        }
        let new_line = self.starts_line();
        let left_out = match kind {
            // Two names in a row start a declaration.
            Kind::Semi if self.kind == Kind::Ident && self.next_kind(1) == Kind::Ident => true,
            Kind::Semi | Kind::Colon => new_line || self.kind == Kind::RBrace,
            Kind::RParen | Kind::RBracket | Kind::RBrace => matches!(
                self.kind,
                Kind::Semi | Kind::LBrace | Kind::RBrace | Kind::End
            ),
            _ => false,
        };
        let name = kind.text();
        let extra = self.kind == Kind::RParen && kind == Kind::Semi;
        let problem = |p: &mut Self| {
            // What is missing at the end of a line is added there, and not at the next token.
            let place = match kind {
                Kind::Semi => p.end_of_statement(),
                _ => p.after_previous(),
            };
            let mut d = if left_out {
                let d = Diag::error(20001, place, text!("missing '{name}'"))
                    .here(text!("add '{name}' here"));
                p.with_next(match p.is_cut_off() {
                    true => d,
                    false => d.fix(place, name),
                })
            } else if extra {
                Diag::error(20001, p.span(), "this ')' closes nothing")
                    .here("remove this")
                    .fix(p.span(), "")
            } else {
                let what = match (kind, open) {
                    (Kind::RParen | Kind::RBracket | Kind::RBrace, Some(_)) => {
                        text!("expected ',' or '{name}'")
                    }
                    _ => text!("expected '{name}'"),
                };
                let message = text!("{what}, found {}", p.found());
                match new_line {
                    true => p.with_next(Diag::error(20001, place, message)),
                    false => Diag::error(20001, p.span(), message),
                }
            };
            if let Some(open) = open {
                let span = p.tokens[open].span();
                d = d.label(
                    span,
                    text!("this '{}' is still open", p.tokens[open].kind.text()),
                );
            }
            d
        };
        if left_out {
            self.complain(problem);
            return self.stopped.is_none();
        }
        if extra {
            self.complain(problem);
            while self.eat(Kind::RParen) {}
            return self.eat(Kind::Semi) || self.starts_line();
        }
        self.fail(problem);
        false
    }

    /// Goes on after an error, if there was one.
    ///
    /// `start` is the first token of the list item, statement or declaration that contains the error.
    fn resume(&mut self, start: usize, until: Until) {
        // An attempt has to end first.
        if self.trying > 0 || self.halted.is_some() {
            return;
        }
        let Some(error) = self.stopped.take() else {
            return;
        };
        let column = self.column(start);
        let mut open: List<Kind> = List::new();
        // How many of each closer are in `open`, so that no token has to search it in vain.
        let mut waiting = [0u32; 3];
        let index = |kind| match kind {
            Kind::RParen => 0,
            Kind::RBracket => 1,
            _ => 2,
        };
        let mut at = start;
        while let Some(t) = self.tokens.get(at).filter(|_| at < self.end) {
            let after = at >= error.at;
            let in_braces = waiting[index(Kind::RBrace)] > 0;
            match t.kind {
                Kind::End => break,
                Kind::LBrace if after && open.is_empty() && until == Until::Head => break,
                Kind::LParen | Kind::LBracket | Kind::LBrace => {
                    let closer = closer_of(t.kind);
                    waiting[index(closer)] += 1;
                    open.push(closer);
                }
                Kind::RParen | Kind::RBracket | Kind::RBrace => {
                    if waiting[index(t.kind)] > 0 {
                        // Brackets inside that are still open have no partner.
                        while let Some(closer) = open.pop() {
                            waiting[index(closer)] -= 1;
                            if closer == t.kind {
                                break;
                            }
                        }
                        let is_end = open.is_empty() && t.kind == Kind::RBrace;
                        if after && is_end && until == Until::End {
                            at += 1;
                            if self.tokens.get(at).is_some_and(|t| t.kind == Kind::Semi) {
                                at += 1;
                            }
                            break;
                        }
                    } else if after && (t.kind == Kind::RBrace || until == Until::Item) {
                        break;
                    }
                }
                Kind::Comma if after && open.is_empty() && until == Until::Item => break,
                // Only the head of a `for` has `;` in parentheses, and it takes care of itself.
                Kind::Semi if after && !in_braces => {
                    at += (until == Until::End) as usize;
                    break;
                }
                // A line that is indented no more than the first one starts something new.
                Kind::Ident
                    if after
                        && !in_braces
                        && at > start
                        && t.flags & flags::LINE_START != 0
                        && self.column(at) <= column =>
                {
                    break;
                }
                _ => {}
            }
            at += 1;
        }
        self.go_to(Place { at, half: false });
    }

    /// The column of a token in the text that the user sees.
    fn column(&self, at: usize) -> u32 {
        let span = self.cx.sources.visible(self.tokens[at].span());
        self.cx.sources.place(span.start).map_or(0, |p| p.column)
    }

    // Attempts.

    fn mark(&self) -> Mark {
        let a = &self.ast;
        Mark {
            place: self.place,
            ast: [
                a.exprs.len(),
                a.expr_spans.len(),
                a.expr_tokens.len(),
                a.args.len(),
                a.stmts.len(),
                a.stmt_spans.len(),
                a.items.len(),
                a.cases.len(),
                a.decls.len(),
                a.members.len(),
                a.mods.len(),
                a.wheres.len(),
                a.asm.blocks.len(),
                a.asm.insts.len(),
                a.asm.operands.len(),
            ],
            runs: [
                self.args.len(),
                self.items.len(),
                self.members.len(),
                self.mods.len(),
                self.wheres.len(),
            ],
            found: self.found.len(),
            errors: self.errors,
            locals: self.locals.len(),
            depth: self.depth,
            angles: self.angles,
            container: self.container,
        }
    }

    fn take_back(&mut self, m: Mark) {
        let a = &mut self.ast;
        a.exprs.truncate(m.ast[0]);
        self.heights.truncate(m.ast[0]);
        a.expr_spans.truncate(m.ast[1]);
        a.expr_tokens.truncate(m.ast[2]);
        a.args.truncate(m.ast[3]);
        a.stmts.truncate(m.ast[4]);
        a.stmt_spans.truncate(m.ast[5]);
        a.items.truncate(m.ast[6]);
        a.cases.truncate(m.ast[7]);
        a.decls.truncate(m.ast[8]);
        a.members.truncate(m.ast[9]);
        a.mods.truncate(m.ast[10]);
        a.wheres.truncate(m.ast[11]);
        a.asm.blocks.truncate(m.ast[12]);
        a.asm.insts.truncate(m.ast[13]);
        a.asm.operands.truncate(m.ast[14]);
        self.args.truncate(m.runs[0]);
        self.items.truncate(m.runs[1]);
        self.members.truncate(m.runs[2]);
        self.mods.truncate(m.runs[3]);
        self.wheres.truncate(m.runs[4]);
        self.found.truncate(m.found);
        self.errors = m.errors;
        self.forget(m.locals);
        self.depth = m.depth;
        self.angles = m.angles;
        self.container = m.container;
        self.stopped = None;
        self.go_to(m.place);
        if self.halted.is_some() {
            self.stop();
        }
    }

    /// Reads something in one of several possible ways. When it fails, nothing has happened.
    fn attempt<T>(&mut self, guess: Guess, read: impl FnOnce(&mut Self) -> Option<T>) -> Option<T> {
        let at = self.place.at as u32;
        if self.stopped.is_some() || self.failed.contains(&(at, guess)) {
            return None;
        }
        let mark = self.mark();
        self.trying += 1;
        let result = read(self);
        self.trying -= 1;
        if result.is_some() && self.stopped.is_none() {
            return result;
        }
        self.take_back(mark);
        self.failed.insert((at, guess));
        None
    }

    /// Enters one level of nesting. When the result is true, [`Parser::leave`] has to follow.
    ///
    /// At the limit everything ends, even in an attempt, because another reading would be as deep.
    /// Trying all readings on every level would never come to an end.
    fn enter(&mut self, level: Nesting) -> bool {
        if self.depth + level as u32 > MAX_DEPTH {
            self.too_deep(self.span());
            return false;
        }
        self.depth += level as u32;
        self.deepest = self.deepest.max(self.depth);
        true
    }

    fn too_deep(&mut self, span: Span) {
        if self.halted.is_none() && self.stopped.is_none() {
            self.halted = Some(Halt::TooDeep(span));
            self.stop();
        }
    }

    fn leave(&mut self, level: Nesting) {
        self.depth -= level as u32;
    }

    /// Reads something in which `>` is an operator again, because brackets surround it.
    fn inside_brackets<T>(&mut self, read: impl FnOnce(&mut Self) -> T) -> T {
        let angles = core::mem::take(&mut self.angles);
        let result = read(self);
        self.angles = angles;
        result
    }
}

/// Whether something has to follow this token, so that a line that ends with it is not complete.
fn is_unfinished(kind: Kind) -> bool {
    !matches!(
        kind,
        Kind::Ident
            | Kind::Int
            | Kind::Float
            | Kind::Str
            | Kind::Char
            | Kind::Invalid
            | Kind::Semi
            | Kind::LBrace
            | Kind::RBrace
            | Kind::RParen
            | Kind::RBracket
            | Kind::PlusPlus
            | Kind::MinusMinus
    )
}

fn closer_of(open: Kind) -> Kind {
    match open {
        Kind::LParen => Kind::RParen,
        Kind::LBracket => Kind::RBracket,
        _ => Kind::RBrace,
    }
}
