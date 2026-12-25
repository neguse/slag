//! Directives and macros.

use crate::condition::Condition;
use crate::expand::{Busy, Macro, MacroId, MacroKind, Param, Stream, plain_text, spelling};
use crate::macros::{GIVEN, Macros};
use crate::token::{Kind, Token, Tokens, flags};
use crate::warnings::{Effect, Warnings};
use crate::{Context, lex, literal};
use slag_base::{Diag, List, Loc, Map, Name, Set, SourceId, Span, Stop, Table, Text, text};

/// Answers `#include`. The session implements this on top of the sources that the host has provided.
pub trait Files {
    /// Finds a file. `None` means that the host has said that it does not exist.
    fn include(
        &mut self,
        path: &str,
        quoted: bool,
        from: SourceId,
        cx: &mut Context,
    ) -> Result<Option<SourceId>, Stop>;
    /// The same file reached through two paths has one identity, which `#pragma once` compares.
    fn identity(&self, source: SourceId) -> u64;
}

/// A translation unit after its directives have been followed.
#[derive(Debug)]
pub struct Unit {
    pub tokens: Tokens,
    /// What the source itself says about its language.
    pub language: Option<Language>,
    pub warnings: Warnings,
    pub macros: Macros,
}

/// The language that `#version` or `#lang` names. It wins over what the host has asked for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Language {
    /// `#version` means GLSL, `#lang` means Slang.
    pub glsl: bool,
    /// The version of the language: 450 or 460 for GLSL, 2018, 2025, 2026 or 2027 for Slang.
    pub version: u32,
    pub span: Span,
}

/// How deeply calls of macros and parts of conditions may be nested.
///
/// The compiler runs on threads with half a megabyte of stack, and even a build without optimizations has to fit.
pub(crate) const MAX_DEPTH: u32 = 128;

/// How many tokens the macros of a translation unit may make. A short chain of macros could otherwise fill all memory.
pub(crate) const MAX_MADE: usize = 2_000_000;

/// Macros that every translation unit has. The host may set them to something else.
const PREDEFINED: [(&str, &str); 4] = [
    ("__HLSL_VERSION", "2018"),
    ("__SLANG_COMPILER__", "1"),
    ("__SLANG__", "1"),
    ("__HLSL__", "0"),
];

/// Follows the directives of a file and of everything it includes, and expands macros.
///
/// `defines` are the macros that the host sets, in order.
/// For HLSL sources they have to contain `__HLSL__` as 1 and `__SLANG__` as 0, and for GLSL sources both as 0.
pub fn preprocess(
    source: SourceId,
    defines: &[(&str, &str)],
    files: &mut dyn Files,
    cx: &mut Context,
) -> Result<Unit, Stop> {
    preprocess_after(None, source, defines, files, cx)
}

/// The same for a further file of a module. Warnings that the file before it has turned off at its end stay off.
pub fn preprocess_after(
    before: Option<&Warnings>,
    source: SourceId,
    defines: &[(&str, &str)],
    files: &mut dyn Files,
    cx: &mut Context,
) -> Result<Unit, Stop> {
    let mut p = Preprocessor {
        cx,
        files,
        stack: List::new(),
        macros: Table::new(),
        by_name: Map::new(),
        busy: Busy::default(),
        depth: 0,
        gave_up: false,
        made: 0,
        has_enough: false,
        once: Set::new(),
        language: None,
        warnings: Warnings::following(before),
    };
    for (name, kind) in [("__FILE__", MacroKind::File), ("__LINE__", MacroKind::Line)] {
        let m = Macro::new(Span::NONE, kind, List::new(), p.cx);
        p.define(name, m);
    }
    for (name, value) in defines {
        p.define_text(name, value);
    }
    for (name, value) in PREDEFINED {
        let known = p.cx.names.lookup(name);
        if known.is_none_or(|n| !p.by_name.contains_key(&n)) {
            p.define_text(name, value);
        }
    }
    p.enter(source);
    let tokens = p.run()?;
    p.warnings.finish(p.cx.diags);
    Ok(Unit {
        tokens,
        language: p.language,
        warnings: p.warnings,
        macros: Macros(p.macros),
    })
}

pub(crate) struct Preprocessor<'c, 'a> {
    pub cx: &'c mut Context<'a>,
    files: &'c mut dyn Files,
    /// The file that is being read, on top of the ones that include it.
    pub stack: List<File>,
    pub macros: Table<MacroId, Macro>,
    /// `None` after `#undef`.
    pub by_name: Map<Name, Option<MacroId>>,
    pub busy: Busy,
    /// How many arguments are being expanded inside each other.
    pub depth: u32,
    /// The limit of nesting has been reached and reported.
    pub gave_up: bool,
    /// How many tokens macros have made.
    pub made: usize,
    /// They have made too many, and that has been reported.
    pub has_enough: bool,
    once: Set<u64>,
    language: Option<Language>,
    warnings: Warnings,
}

pub(crate) struct File {
    source: SourceId,
    identity: u64,
    pub tokens: Tokens,
    pub at: usize,
    problems: List<(u32, Diag)>,
    /// How many of the problems have been dealt with.
    seen: usize,
    conditions: List<Branches>,
}

/// An `#if` with its `#elif` and `#else`.
struct Branches {
    /// The word after `#`.
    directive: Token,
    state: State,
    otherwise: Option<Span>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    /// No branch has been taken yet.
    Before,
    Taken,
    /// All other branches are left out.
    After,
}

impl File {
    fn skipping(&self) -> bool {
        self.conditions
            .last()
            .is_some_and(|c| c.state != State::Taken)
    }
    fn next(&self) -> Token {
        self.tokens.as_slice()[self.at]
    }
    fn end(&self) -> Token {
        self.tokens.as_slice()[self.tokens.len() - 1]
    }
}

/// The line of a directive, without its `#`.
struct Line {
    name: Token,
    /// What follows the name.
    rest: List<Token>,
    /// The place after the last token.
    end: Span,
}

impl Preprocessor<'_, '_> {
    fn define(&mut self, name: &str, m: Macro) {
        let name = self.cx.names.add(name);
        let id = self.macros.push(m);
        self.by_name.insert(name, Some(id));
    }
    /// Defines a macro that is written in no file.
    fn define_text(&mut self, name: &str, value: &str) {
        let source = self
            .cx
            .sources
            .add_file(&text!("{GIVEN}{name}"), Text::from(value));
        let span = Span::at(self.cx.sources.start_of(source), value.len());
        let body = lex::lex(source, self.cx);
        let body = List::from(&body.as_slice()[..body.len() - 1]);
        let m = Macro::new(span, MacroKind::Object, body, self.cx);
        self.define(name, m);
    }

    fn enter(&mut self, source: SourceId) {
        let start = self.cx.sources.start_of(source);
        let from = self.stack.last().map_or(start, |f| f.next().loc);
        self.warnings.jump(from, start);
        let lexed = lex::read(source, self.cx);
        self.stack.push(File {
            source,
            identity: self.files.identity(source),
            tokens: lexed.tokens,
            at: 0,
            problems: lexed.problems,
            seen: 0,
            conditions: List::new(),
        });
    }
    /// Goes back to the file that includes the current one. Returns false at the end of the outermost file.
    fn leave(&mut self) -> bool {
        self.settle_problems();
        let Some(file) = self.stack.pop() else {
            return false;
        };
        for c in &file.conditions {
            let name = spelling(&c.directive, self.cx);
            let d = Diag::error(
                15000,
                c.directive.span(),
                text!("this `#{name}` has no `#endif`"),
            )
            .label(file.end().span(), "the file ends here")
            .help("add `#endif` where the condition should end");
            self.cx.diags.push(d);
        }
        match self.stack.last() {
            Some(f) => {
                self.warnings.jump(file.end().loc, f.next().loc);
                true
            }
            None => false,
        }
    }
    /// Reports what is wrong with the tokens up to here, unless they are left out.
    fn settle_problems(&mut self) {
        let Some(f) = self.stack.last_mut() else {
            return;
        };
        let keep = !f.skipping();
        while let Some((at, d)) = f.problems.get(f.seen) {
            if *at as usize >= f.at && f.next().kind != Kind::End {
                break;
            }
            if keep {
                self.cx.diags.push(d.clone());
            }
            f.seen += 1;
        }
    }

    fn run(&mut self) -> Result<Tokens, Stop> {
        let mut out = Tokens::new();
        let mut s = Stream::of_file();
        while let Some(f) = self.stack.last_mut() {
            if s.is_clear() {
                self.busy.clear();
                let t = f.next();
                if t.kind == Kind::End {
                    if !self.leave() {
                        out.push(t);
                    }
                    continue;
                }
                if t.kind == Kind::Hash && t.flags & flags::LINE_START != 0 {
                    self.settle_problems();
                    self.directive()?;
                    self.cx.meter.check()?;
                    continue;
                }
                if f.skipping() {
                    f.at += 1;
                    while f.next().kind != Kind::End && f.next().flags & flags::LINE_START == 0 {
                        f.at += 1;
                    }
                    continue;
                }
                if self.find(&t).is_none() {
                    if let Some(f) = self.stack.last_mut() {
                        f.at += 1;
                    }
                    // Characters that start no token have been reported, and the rest is read best as if they were not there.
                    if t.kind != Kind::Invalid {
                        out.push(t);
                    }
                    continue;
                }
            }
            // An expansion can be empty, and what follows it in the file can be a directive, so this must not read on until there is a token.
            if let Some(t) = self.step(&mut s)? {
                out.push(t);
            }
        }
        Ok(out)
    }

    fn report(&mut self, d: Diag) {
        self.cx.diags.push(d);
    }
    fn skipping(&self) -> bool {
        self.stack.last().is_some_and(File::skipping)
    }

    /// Reads the line of a directive and does what it says.
    fn directive(&mut self) -> Result<(), Stop> {
        let Some(f) = self.stack.last_mut() else {
            return Ok(());
        };
        let start = f.at + 1;
        f.at = start;
        while f.next().kind != Kind::End && f.next().flags & flags::LINE_START == 0 {
            f.at += 1;
        }
        let tokens = &f.tokens.as_slice()[start..f.at];
        let (Some(&name), Some(last)) = (tokens.first(), tokens.last()) else {
            return Ok(());
        };
        let line = Line {
            name,
            rest: List::from(&tokens[1..]),
            end: Span::at(last.span().end, 0),
        };
        let word = match name.kind {
            Kind::Ident => Text::from(self.cx.names.get(name.text)),
            _ => Text::new(),
        };
        let skipping = self.skipping();
        if matches!(&*word, "error" | "warning") {
            // The line is a message for people, in which an apostrophe is not the start of a literal.
            if let Some(f) = self.stack.last_mut() {
                while f
                    .problems
                    .get(f.seen)
                    .is_some_and(|p| (p.0 as usize) < f.at)
                {
                    f.seen += 1;
                }
            }
        } else {
            self.settle_problems();
        }
        match &*word {
            "if" => {
                let taken = !skipping && self.condition(&line)?;
                self.open(&line, taken);
            }
            "ifdef" | "ifndef" => self.if_defined(&line, &word),
            "elif" => self.elif(&line)?,
            "else" => {
                if self.otherwise(&line) {
                    self.expect_end(&line, &line.rest);
                }
            }
            "endif" => {
                let open = self.stack.last_mut().and_then(|f| f.conditions.pop());
                if open.is_none() {
                    self.without_if(&line);
                } else {
                    self.expect_end(&line, &line.rest);
                }
            }
            _ if skipping => {}
            "include" => self.include(&line)?,
            "define" => self.define_line(&line),
            "undef" => self.undefine(&line),
            "error" | "warning" => {
                let message = plain_text(&line.rest, self.cx);
                let d = if word.starts_with('e') {
                    Diag::error(15900, name.span(), text!("#error: {message}"))
                } else {
                    Diag::warning(15901, name.span(), text!("#warning: {message}"))
                };
                self.report(d);
            }
            "line" => self.line(&line)?,
            "pragma" => self.pragma(&line)?,
            "lang" | "language" => self.language_line(&line)?,
            "version" => self.version(&line)?,
            // Slang has the features that the extensions of GLSL add.
            "extension" => {}
            "" => self.report(
                Diag::error(15100, name.span(), "`#` must be followed by the name of a directive")
                    .help("the directives are `#include`, `#define`, `#undef`, `#if`, `#ifdef`, `#ifndef`, `#elif`, `#else`, `#endif`, `#error`, `#warning`, `#line`, `#pragma`, `#lang`, `#version` and `#extension`"),
            ),
            _ => {
                let d = Diag::error(15101, name.span(), text!("unknown directive `#{word}`"));
                self.report(match &*word {
                    "elseif" | "elsif" | "elsefif" => {
                        d.here("write `elif`").fix(name.span(), "elif")
                    }
                    "import" => d.help("write `import name;`, without `#`"),
                    _ => d,
                });
            }
        }
        Ok(())
    }

    /// Reports a line that ends too early or goes on with something else.
    fn expected(&mut self, line: &Line, found: Option<&Token>, what: &str) {
        let name = Text::from(spelling(&line.name, self.cx));
        let d = Diag::error(
            15102,
            found.map_or(line.end, Token::span),
            text!("`#{name}` needs {what}"),
        );
        self.report(d.here(text!("expected {what} here")));
    }
    fn expect_end(&mut self, line: &Line, rest: &[Token]) {
        let (Some(first), Some(last)) = (rest.first(), rest.last()) else {
            return;
        };
        let span = first.span().to(last.span());
        let name = Text::from(spelling(&line.name, self.cx));
        let d = Diag::error(
            15103,
            span,
            text!("unexpected text at the end of `#{name}`"),
        );
        self.report(match &*name {
            "else" | "endif" => d
                .here("only a comment may stand here")
                .fix(Span::at(first.loc, 0), "// "),
            _ => d.here("remove this").fix(span, ""),
        });
    }

    fn condition(&mut self, line: &Line) -> Result<bool, Stop> {
        Condition::new(line.rest.clone(), line.end).evaluate(self)
    }
    fn open(&mut self, line: &Line, taken: bool) {
        let state = match (self.skipping(), taken) {
            (true, _) => State::After,
            (_, true) => State::Taken,
            _ => State::Before,
        };
        if let Some(f) = self.stack.last_mut() {
            f.conditions.push(Branches {
                directive: line.name,
                state,
                otherwise: None,
            });
        }
    }
    fn if_defined(&mut self, line: &Line, word: &str) {
        let mut known = false;
        match line.rest.first() {
            _ if self.skipping() => {}
            Some(t) if t.kind == Kind::Ident => {
                known = self.is_defined(t.text);
                self.expect_end(line, &line.rest[1..]);
            }
            found => self.expected(line, found, "the name of a macro"),
        }
        self.open(line, known == (word == "ifdef"));
    }
    pub(crate) fn is_defined(&self, name: Name) -> bool {
        matches!(self.by_name.get(&name), Some(Some(_)))
    }
    fn elif(&mut self, line: &Line) -> Result<(), Stop> {
        if line.rest.is_empty() {
            let d = Diag::warning(15204, line.name.span(), "`#elif` needs a condition")
                .here("this is read as `#else`")
                .fix(line.name.span(), "else");
            self.report(d);
            self.otherwise(line);
            return Ok(());
        }
        let Some(c) = self.innermost(line) else {
            return Ok(());
        };
        match c.state {
            State::Before => {
                if self.condition(line)?
                    && let Some(c) = self.stack.last_mut().and_then(|f| f.conditions.last_mut())
                {
                    c.state = State::Taken;
                }
            }
            _ => c.state = State::After,
        }
        Ok(())
    }
    /// Starts the last branch.
    fn otherwise(&mut self, line: &Line) -> bool {
        let Some(c) = self.innermost(line) else {
            return false;
        };
        c.otherwise = Some(line.name.span());
        c.state = match c.state {
            State::Before => State::Taken,
            _ => State::After,
        };
        true
    }
    /// The condition that an `#elif` or `#else` belongs to.
    fn innermost(&mut self, line: &Line) -> Option<&mut Branches> {
        let last = self.stack.last().and_then(|f| f.conditions.last());
        let Some(c) = last else {
            self.without_if(line);
            return None;
        };
        if let Some(otherwise) = c.otherwise {
            let name = spelling(&line.name, self.cx);
            let d = Diag::error(
                15002,
                line.name.span(),
                text!("`#{name}` cannot follow `#else`"),
            )
            .note(otherwise, "the `#else` is here");
            self.report(d);
            return None;
        }
        self.stack.last_mut().and_then(|f| f.conditions.last_mut())
    }
    fn without_if(&mut self, line: &Line) {
        let name = Text::from(spelling(&line.name, self.cx));
        self.report(
            Diag::error(
                15001,
                line.name.span(),
                text!("`#{name}` without an `#if` before it"),
            )
            .help("remove the line, or add the `#if` that it belongs to"),
        );
    }

    fn include(&mut self, line: &Line) -> Result<(), Stop> {
        let written = line
            .rest
            .first()
            .is_some_and(|t| matches!(t.kind, Kind::Str | Kind::Less));
        // A macro may stand for the path.
        let tokens = match written {
            true => line.rest.clone(),
            false => self.expand_line(line)?,
        };
        let end = tokens.iter().position(|t| t.kind == Kind::Greater);
        let (path, quoted, span, used) = match (tokens.first(), end) {
            (Some(t), _) if t.kind == Kind::Str => {
                let s = self.cx.names.get(t.text);
                let inside = s.strip_prefix('"').unwrap_or("");
                let path = Text::from(inside.strip_suffix('"').unwrap_or(inside));
                (path, true, t.span(), 1)
            }
            (Some(t), Some(end)) if t.kind == Kind::Less => {
                let mut path = Text::new();
                for t in &tokens[1..end] {
                    path.push_str(spelling(t, self.cx));
                }
                (path, false, t.span().to(tokens[end].span()), end + 1)
            }
            (Some(t), None) if t.kind == Kind::Less => {
                self.expected(line, None, "`>` after the path");
                return Ok(());
            }
            (found, _) => {
                self.expected(line, found, "a path in quotes or in `<` and `>`");
                return Ok(());
            }
        };
        self.expect_end(line, &tokens[used..]);
        let Some(from) = self.stack.last().map(|f| f.source) else {
            return Ok(());
        };
        let Some(source) = self.files.include(&path, quoted, from, self.cx)? else {
            let first = tokens.first().map_or(span, Token::span);
            let d = Diag::error(15300, span, text!("cannot find the file `{path}`"))
                .token(first)
                .help("check the path, and that its folder is one of those that are searched");
            self.report(d);
            return Ok(());
        };
        let identity = self.files.identity(source);
        if self.once.contains(&identity) {
            return Ok(());
        }
        if self.stack.iter().any(|f| f.identity == identity) {
            let d = Diag::error(15302, span, text!("the file `{path}` includes itself"))
                .help("add `#pragma once` at the start of the file");
            self.report(d);
            return Ok(());
        }
        self.enter(source);
        Ok(())
    }
    /// The tokens after the name of a directive, with all macros expanded.
    fn expand_line(&mut self, line: &Line) -> Result<List<Token>, Stop> {
        let mut s = Stream::of_list(line.rest.clone());
        let mut out = List::new();
        while let Some(t) = self.next(&mut s)? {
            out.push(t);
        }
        Ok(out)
    }

    fn define_line(&mut self, line: &Line) {
        let Some(name) = line.rest.first().filter(|t| t.kind == Kind::Ident).copied() else {
            return self.expected(line, line.rest.first(), "the name of a macro");
        };
        let mut body = 1;
        let mut kind = MacroKind::Object;
        // With a space before it, the parenthesis is the start of the body.
        if line
            .rest
            .get(1)
            .is_some_and(|t| t.kind == Kind::LParen && t.flags & flags::SPACE == 0)
        {
            let (params, next) = self.parameters(line);
            kind = MacroKind::Function(params);
            body = next;
        }
        let body = List::from(&line.rest[body..]);
        let old = match self.by_name.get(&name.text) {
            Some(Some(id)) => Some(&self.macros[*id]),
            _ => None,
        };
        if let Some(old) = old {
            let word = self.cx.names.get(name.text);
            let d = if old.name.is_none() {
                Diag::warning(
                    15404,
                    name.span(),
                    text!("the macro `{word}` is built in, and is now replaced"),
                )
            } else {
                Diag::warning(
                    15400,
                    name.span(),
                    text!("the macro `{word}` is defined again"),
                )
            };
            let d = match old.name {
                Span::NONE => d,
                old if old == name.span() => d.read_again(self.cx.sources),
                old => d
                    .note_code(15400, old, "it was defined here")
                    .help(text!("add `#undef {word}` before this line")),
            };
            self.report(d);
        }
        let m = Macro::new(name.span(), kind, body, self.cx);
        let id = self.macros.push(m);
        self.by_name.insert(name.text, Some(id));
    }
    /// Reads the parameters of a macro and returns the index of the token after them.
    fn parameters(&mut self, line: &Line) -> (List<Param>, usize) {
        let mut params: List<Param> = List::new();
        let mut i = 2;
        let kind = |i: usize| line.rest.get(i).map(|t| t.kind);
        if kind(i) == Some(Kind::RParen) {
            return (params, i + 1);
        }
        loop {
            let start = line.rest.get(i);
            let mut name = None;
            if let Some(t) = start.filter(|t| t.kind == Kind::Ident) {
                name = Some((t.text, t.span()));
                i += 1;
            }
            let variadic = kind(i) == Some(Kind::Ellipsis);
            i += variadic as usize;
            let (name, span) = match (name, start) {
                (Some(n), _) => n,
                (None, Some(t)) if variadic => (self.cx.names.add("__VA_ARGS__"), t.span()),
                _ => {
                    self.bad_parameters(line, i, "a name or `...`");
                    return (params, line.rest.len());
                }
            };
            if let Some(p) = params.last_mut().filter(|p| p.variadic) {
                p.variadic = false;
                let d = Diag::error(15409, p.span, "`...` must be the last parameter");
                self.cx.diags.push(d);
            }
            if params.iter().any(|p| p.name == name) {
                let word = self.cx.names.get(name);
                let d = Diag::error(
                    15408,
                    span,
                    text!("the macro already has a parameter `{word}`"),
                );
                self.report(d);
            }
            params.push(Param {
                name,
                span,
                variadic,
                expanded: false,
            });
            match kind(i) {
                Some(Kind::Comma) => i += 1,
                Some(Kind::RParen) => return (params, i + 1),
                _ => {
                    self.bad_parameters(line, i, "`,` or `)`");
                    return (params, line.rest.len());
                }
            }
        }
    }
    fn bad_parameters(&mut self, line: &Line, at: usize, what: &str) {
        let d = Diag::error(
            15403,
            line.rest.get(at).map_or(line.end, Token::span),
            text!("expected {what} in the parameters of the macro"),
        )
        .help("parameters are names, separated by commas");
        self.report(d);
    }
    fn undefine(&mut self, line: &Line) {
        let Some(name) = line.rest.first().filter(|t| t.kind == Kind::Ident) else {
            return self.expected(line, line.rest.first(), "the name of a macro");
        };
        self.expect_end(line, &line.rest[1..]);
        if self.is_defined(name.text) {
            self.by_name.insert(name.text, None);
            return;
        }
        let word = self.cx.names.get(name.text);
        let d = Diag::warning(
            15401,
            name.span(),
            text!("the macro `{word}` is not defined, so there is nothing to undo"),
        );
        self.report(d);
    }

    fn line(&mut self, line: &Line) -> Result<(), Stop> {
        let tokens = self.expand_line(line)?;
        let sources = &self.cx.sources;
        let Some(place) = sources.place(line.name.loc) else {
            return Ok(());
        };
        let (number, path, used) = match (tokens.first(), tokens.get(1)) {
            (Some(n), file) if n.kind == Kind::Int => {
                let number = to_int(self.cx.names.get(n.text)) as u32;
                match file {
                    None => (number, None, 1),
                    Some(t) if t.kind == Kind::Str => {
                        let text = Text::from(self.cx.names.get(t.text));
                        let path = literal::string(&text, t.span(), self.cx.diags);
                        (number, Some(path), 2)
                    }
                    Some(t) if t.kind == Kind::Int => {
                        (number, Some(Text::from(self.cx.names.get(t.text))), 2)
                    }
                    found => {
                        self.expected(line, found, "the name of a file in quotes");
                        return Ok(());
                    }
                }
            }
            (Some(t), _) if self.cx.names.get(t.text) != "default" => {
                let d = Diag::error(15104, t.span(), "`#line` needs the number of a line")
                    .help("write `#line default` to go back to the real numbers");
                self.report(d);
                return Ok(());
            }
            (word, _) => {
                let path = sources.get(place.source).path.clone();
                (place.line + 1, Some(path), word.is_some() as usize)
            }
        };
        self.expect_end(line, &tokens[used..]);
        self.cx.sources.set_line(line.name.loc, number, path);
        Ok(())
    }

    fn pragma(&mut self, line: &Line) -> Result<(), Stop> {
        let Some(name) = line.rest.first().filter(|t| t.kind == Kind::Ident).copied() else {
            let d = Diag::error(15600, line.end, "`#pragma` needs a name")
                .token(line.name.span())
                .help("slag knows `#pragma once` and `#pragma warning(...)`");
            self.report(d);
            return Ok(());
        };
        match self.cx.names.get(name.text) {
            "once" => {
                self.expect_end(line, &line.rest[1..]);
                if let Some(f) = self.stack.last() {
                    self.once.insert(f.identity);
                }
            }
            "warning" => self.pragma_warning(line)?,
            word => {
                let d = Diag::warning(
                    15601,
                    name.span(),
                    text!("`#pragma {word}` is unknown and has no effect"),
                );
                self.report(d);
            }
        }
        Ok(())
    }
    /// `#pragma warning(push)`, `(pop)`, or `(disable: 1 2; error: 3)`.
    fn pragma_warning(&mut self, line: &Line) -> Result<(), Stop> {
        let all = self.expand_line(line)?;
        // The numbers of codes may be macros, but the pragma is not.
        let mut i = 1;
        let kind = |i: usize| all.get(i).map(|t| t.kind);
        if kind(i) != Some(Kind::LParen) {
            self.bad_warning(line, all.get(i), "`(`");
            return Ok(());
        }
        i += 1;
        let word = |p: &Self, i: usize| match all.get(i) {
            Some(t) if t.kind == Kind::Ident => Text::from(p.cx.names.get(t.text)),
            _ => Text::new(),
        };
        let span = |i: usize| all.get(i).map_or(line.end, Token::span);
        match &*word(self, i) {
            "push" => {
                self.warnings.push(span(i));
                i += 1;
            }
            "pop" => {
                self.warnings.pop(span(i), self.cx.diags);
                i += 1;
            }
            _ => loop {
                let place = span(i);
                let effect = match &*word(self, i) {
                    "default" => Effect::Default,
                    "disable" => Effect::Disable,
                    "suppress" => Effect::Disable,
                    "error" => Effect::Error,
                    "once" => Effect::Once(place.start.0),
                    "" => {
                        let what =
                            "`push`, `pop`, `default`, `disable`, `error`, `once` or `suppress`";
                        self.bad_warning(line, all.get(i), what);
                        return Ok(());
                    }
                    other => {
                        let d = Diag::warning(
                            15613,
                            place,
                            text!("`{other}` is not a thing that `#pragma warning` can do"),
                        )
                        .help("use `push`, `pop`, `default`, `disable`, `error`, `once` or `suppress`");
                        self.report(d);
                        return Ok(());
                    }
                };
                let mut end = None;
                if &*word(self, i) == "suppress" {
                    end = self.end_of_next_line(line);
                    if end.is_none() {
                        let d = Diag::warning(
                            15614,
                            place,
                            "`suppress` is about the next line, but the file ends here",
                        )
                        .help("write `disable` to turn the warning off for the rest of the file");
                        self.report(d);
                        return Ok(());
                    }
                }
                i += 1;
                if kind(i) != Some(Kind::Colon) {
                    self.bad_warning(line, all.get(i), "`:`");
                    return Ok(());
                }
                i += 1;
                while let Some(t) = all.get(i).filter(|t| t.kind == Kind::Int) {
                    let number = to_int(self.cx.names.get(t.text)) as u32;
                    let place = self.cx.sources.visible(t.span());
                    self.warnings
                        .change(number, effect, place, end, self.cx.diags);
                    i += 1;
                }
                match kind(i) {
                    Some(Kind::Semi) => i += 1,
                    Some(Kind::RParen) => break,
                    _ => {
                        self.bad_warning(line, all.get(i), "a number, `;` or `)`");
                        return Ok(());
                    }
                }
            },
        }
        if kind(i) != Some(Kind::RParen) {
            self.bad_warning(line, all.get(i), "`)`");
            return Ok(());
        }
        self.expect_end(line, &all[i + 1..]);
        Ok(())
    }
    fn bad_warning(&mut self, line: &Line, found: Option<&Token>, what: &str) {
        let d = Diag::error(
            20002,
            found.map_or(line.end, Token::span),
            text!("expected {what} in `#pragma warning`"),
        )
        .help("write for example `#pragma warning(disable: 30081)`");
        self.report(d);
    }
    fn end_of_next_line(&self, line: &Line) -> Option<Loc> {
        let place = self.cx.sources.place(line.name.loc)?;
        let text = &self.cx.sources.get(place.source).text;
        let after = |from: usize| text[from..].find(['\n', '\r']).map(|i| from + i);
        let end = after(place.offset as usize)?;
        let pair = text[end..].starts_with("\r\n") || text[end..].starts_with("\n\r");
        let next = end + 1 + pair as usize;
        let start = self.cx.sources.start_of(place.source);
        (next < text.len()).then(|| start.offset(after(next).unwrap_or(text.len())))
    }

    fn version(&mut self, line: &Line) -> Result<(), Stop> {
        let tokens = self.expand_line(line)?;
        let Some(t) = tokens.first().filter(|t| t.kind == Kind::Int) else {
            let place = tokens.first().map_or(line.end, Token::span);
            let d = Diag::error(15206, place, "`#version` needs the number of a version")
                .help("write for example `#version 460`");
            self.report(d.token(line.name.span()));
            return Ok(());
        };
        let version = to_int(self.cx.names.get(t.text)) as u32;
        // The rest of the line names a profile, which makes no difference here.
        match version {
            100 | 110 | 120 | 130 | 140 | 150 | 300 | 310 | 320 | 330 | 400 | 410 | 420 | 430
            | 440 | 450 | 460 => self.set_language(line, true, version),
            _ => {
                let d = Diag::error(
                    15207,
                    t.span(),
                    text!("there is no version {version} of GLSL"),
                )
                .help("the newest version is 460");
                self.report(d.token(line.name.span()));
            }
        }
        Ok(())
    }
    /// `#lang slang 2026`, or without `slang`.
    fn language_line(&mut self, line: &Line) -> Result<(), Stop> {
        let tokens = self.expand_line(line)?;
        let named = tokens.first().is_some_and(|t| {
            t.kind == Kind::Ident && self.cx.names.get(t.text).eq_ignore_ascii_case("slang")
        });
        let versions = "the versions are 2018 (`legacy`), 2025 and 2026 (`latest`)";
        let version = tokens.get(named as usize);
        let Some(t) = version.filter(|t| matches!(t.kind, Kind::Int | Kind::Ident)) else {
            let place = version.map_or(line.end, Token::span);
            let d = Diag::error(15206, place, "the version of the language is missing here");
            self.report(d.help(versions).token(line.name.span()));
            return Ok(());
        };
        let word = self.cx.names.get(t.text);
        let version = match word {
            "2018" | "legacy" | "default" => 2018,
            "2025" | "202a" => 2025,
            "2026" | "202b" | "latest" => 2026,
            "202c" | "next" => 2027,
            _ => {
                let d = if t.kind == Kind::Ident && !named {
                    Diag::error(15208, t.span(), text!("unknown language `{word}`"))
                        .help("write `#lang slang 2026`")
                } else {
                    Diag::error(15207, t.span(), text!("unknown version `{word}` of Slang"))
                        .help(versions)
                };
                self.report(d.token(line.name.span()));
                return Ok(());
            }
        };
        self.set_language(line, false, version);
        Ok(())
    }
    fn set_language(&mut self, line: &Line, glsl: bool, version: u32) {
        let span = line.name.span();
        let Some(old) = self.language else {
            self.language = Some(Language {
                glsl,
                version,
                span,
            });
            return;
        };
        let (code, what, help) = if old.glsl != glsl {
            (
                121,
                "one file cannot be both GLSL and Slang",
                "keep only one of `#version` and `#lang`",
            )
        } else if !glsl && old.version != version {
            (
                126,
                "the file names two versions of Slang",
                "keep only one `#lang`",
            )
        } else {
            return;
        };
        let d = Diag::error(code, span, what).help(help);
        self.report(d.note_code(code, old.span, "the language was chosen here"));
    }
}

/// The value of an integer as conditions and directives read it.
///
/// Upstream knows only decimal numbers and `0x` here, so `010` is ten and `0b11` is zero.
/// A program must not take another branch than it does there, so this does the same.
pub(crate) fn to_int(spelling: &str) -> i32 {
    let (digits, base) = match spelling.strip_prefix("0x") {
        Some(d) => (d, 16),
        None => (spelling, 10),
    };
    let value = digits
        .chars()
        .map_while(|c| c.to_digit(base))
        .fold(0i64, |v, d| {
            v.saturating_mul(base as i64).saturating_add(d as i64)
        });
    value as i32
}
