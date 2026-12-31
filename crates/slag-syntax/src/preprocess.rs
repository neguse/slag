//! Directives and macros.

use crate::condition::Condition;
use crate::expand::{Busy, Macro, MacroKind, Param, Stream, plain_text, spelling};
use crate::macros::{Given, Macros};
use crate::token::{Kind, Token, Tokens, flags};
use crate::warnings::{Effect, Warnings};
use crate::{Context, lex, literal};
use slag_base::{
    Code, Diag, Diags, List, Loc, Set, Severity, Shared, SourceId, Span, Stop, Text, text,
};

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
    /// What each `#include` led to, in the order in which they were followed: the file with the line, and the one that it names.
    pub includes: List<(SourceId, SourceId)>,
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

/// How many bytes of text such a token may have. A longer one counts for several, because `#` and `##` can double a text, too.
pub(crate) const TEXT_OF_ONE: usize = 16;

/// Reads a translation unit in one go, with the macros that the host sets for it.
pub fn preprocess(
    source: SourceId,
    defines: &[(&str, &str)],
    files: &mut dyn Files,
    cx: &mut Context,
) -> Result<Unit, Stop> {
    let given = Shared::new(Given::new(defines, cx));
    let mut reader = Reader::new(source, given, None);
    reader.read(files, cx)?;
    Ok(reader.finish(cx))
}

/// Follows the directives of a file and of everything it includes, and expands macros.
///
/// A missing file stops it. It keeps what it has read, and goes on from there when it is asked again.
/// Starting over would read all the files before that place once more for each file that is missing.
pub struct Reader {
    /// The file with which the unit begins, until that is read.
    start: Option<SourceId>,
    /// The file that is being read, on top of the ones that include it.
    pub(crate) stack: List<File>,
    tokens: Tokens,
    /// What is wrong with the text so far.
    found: Diags,
    pub(crate) macros: Macros,
    /// The limit of nesting has been reached and reported.
    pub(crate) gave_up: bool,
    /// How many tokens macros have made.
    pub(crate) made: usize,
    /// They have made too many, and that has been reported.
    pub(crate) has_enough: bool,
    once: Set<u64>,
    language: Option<Language>,
    warnings: Warnings,
    includes: List<(SourceId, SourceId)>,
}

impl Reader {
    pub fn bytes(&self) -> usize {
        let Reader {
            start: _,
            stack,
            tokens,
            found,
            macros,
            gave_up: _,
            made: _,
            has_enough: _,
            once,
            language: _,
            warnings,
            includes,
        } = self;
        let files = stack.iter().map(|f| {
            let problems = f.problems.bytes();
            f.tokens.bytes() + problems + f.conditions.bytes()
        });
        let parts = [
            stack.bytes(),
            tokens.bytes(),
            found.bytes(),
            macros.bytes(),
            once.bytes(),
            warnings.bytes(),
            includes.bytes(),
        ];
        parts.into_iter().chain(files).sum()
    }
    /// `before` is about the file that the same module has before this one. Warnings that are off at its end stay off.
    pub fn new(source: SourceId, given: Shared<Given>, before: Option<&Warnings>) -> Reader {
        Reader {
            start: Some(source),
            stack: List::new(),
            tokens: Tokens::new(),
            found: Diags::new(),
            macros: Macros::after(given),
            gave_up: false,
            made: 0,
            has_enough: false,
            once: Set::new(),
            language: None,
            warnings: Warnings::following(before),
            includes: List::new(),
        }
    }
    /// Reads on, up to the end or to a file that is missing.
    pub fn read(&mut self, files: &mut dyn Files, cx: &mut Context) -> Result<(), Stop> {
        let outside = core::mem::take(cx.diags);
        let start = self.start.take();
        let mut p = Preprocessor {
            cx,
            files,
            unit: self,
            busy: Busy::default(),
            depth: 0,
        };
        if let Some(source) = start {
            p.enter(source);
        }
        let r = p.check().and_then(|_| p.run());
        self.found.append(cx.diags);
        *cx.diags = outside;
        r
    }
    /// Where the text goes on that has not been read yet, first in the innermost file.
    pub fn rest(&self) -> impl Iterator<Item = (SourceId, Loc)> {
        self.stack.iter().rev().map(|f| (f.source, f.next().loc))
    }
    pub fn finish(mut self, cx: &mut Context) -> Unit {
        self.warnings.finish(&mut self.found);
        cx.diags.append(&mut self.found);
        Unit {
            tokens: self.tokens,
            language: self.language,
            warnings: self.warnings,
            macros: self.macros,
            includes: self.includes,
        }
    }
}

pub(crate) struct Preprocessor<'c, 'a> {
    pub cx: &'c mut Context<'a>,
    files: &'c mut dyn Files,
    pub unit: &'c mut Reader,
    pub busy: Busy,
    /// How many arguments are being expanded inside each other.
    pub depth: u32,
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
    fn enter(&mut self, source: SourceId) {
        let start = self.cx.sources.start_of(source);
        let from = self.unit.stack.last().map_or(start, |f| f.next().loc);
        self.unit.warnings.jump(from, start);
        let lexed = lex::read(source, self.cx);
        self.unit.stack.push(File {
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
        let Some(file) = self.unit.stack.pop() else {
            return false;
        };
        for c in &file.conditions {
            let name = spelling(&c.directive, self.cx);
            let d = Diag::error(
                15000,
                c.directive.span(),
                text!("this '#{name}' has no '#endif'"),
            )
            .label(file.end().span(), "the file ends here")
            .help("add '#endif' where the condition should end");
            self.cx.diags.push(d);
        }
        match self.unit.stack.last() {
            Some(f) => {
                self.unit.warnings.jump(file.end().loc, f.next().loc);
                true
            }
            None => false,
        }
    }
    /// Reports what is wrong with the tokens up to here, unless they are left out.
    fn settle_problems(&mut self) {
        let Some(f) = self.unit.stack.last_mut() else {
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

    fn run(&mut self) -> Result<(), Stop> {
        let mut s = Stream::of_file();
        while let Some(f) = self.unit.stack.last_mut() {
            if s.is_clear(&mut self.busy) {
                self.busy.clear();
                let t = f.next();
                if t.kind == Kind::End {
                    if !self.leave() {
                        self.unit.tokens.push(t);
                    }
                    continue;
                }
                if t.kind == Kind::Hash && t.flags & flags::LINE_START != 0 {
                    self.settle_problems();
                    let reported = self.cx.diags.len();
                    let line = self.unit.stack.last().map(|f| (f.at, f.seen));
                    if let Err(stop) = self.directive() {
                        // The whole line is read again when the file that it names is there.
                        self.cx.diags.truncate(reported);
                        if let (Some(f), Some(line)) = (self.unit.stack.last_mut(), line) {
                            (f.at, f.seen) = line;
                        }
                        return Err(stop);
                    }
                    self.check()?;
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
                    if let Some(f) = self.unit.stack.last_mut() {
                        f.at += 1;
                    }
                    // Characters that start no token have been reported, and the rest is read best as if they were not there.
                    if t.kind != Kind::Invalid {
                        self.unit.tokens.push(t);
                    }
                    continue;
                }
            }
            // An expansion can be empty, and what follows it in the file can be a directive, so this must not read on until there is a token.
            if let Some(t) = self.step(&mut s)? {
                self.unit.tokens.push(t);
            }
        }
        Ok(())
    }

    pub(crate) fn check(&mut self) -> Result<(), Stop> {
        self.cx.check(|| self.unit.bytes())
    }
    fn report(&mut self, d: Diag) {
        self.cx.diags.push(d);
    }
    fn skipping(&self) -> bool {
        self.unit.stack.last().is_some_and(File::skipping)
    }

    /// Reads the line of a directive and does what it says.
    fn directive(&mut self) -> Result<(), Stop> {
        let Some(f) = self.unit.stack.last_mut() else {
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
            if let Some(f) = self.unit.stack.last_mut() {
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
                let open = self.unit.stack.last_mut().and_then(|f| f.conditions.pop());
                if open.is_none() {
                    self.without_if(&line);
                } else {
                    self.expect_end(&line, &line.rest);
                }
            }
            "elseif" | "elsif" | "elsefif" | "elifdef" | "elifndef" => {
                self.foreign_elif(&line, &word)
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
            "" => {
                let what = "'#' must be followed by the name of a directive";
                let d = Diag::error(15100, name.span(), what);
                self.report(match name.kind {
                    // The preprocessors of C mark the lines of their files this way.
                    Kind::Int => d
                        .here("write 'line' before the number")
                        .fix(Span::at(name.loc, 0), "line "),
                    _ => d.help("the directives are '#include', '#define', '#undef', '#if', '#ifdef', '#ifndef', '#elif', '#else', '#endif', '#error', '#warning', '#line', '#pragma', '#lang', '#version' and '#extension'"),
                });
            }
            _ => {
                let d = Diag::error(15101, name.span(), text!("unknown directive '#{word}'"));
                self.report(match &*word {
                    "import" => d.help("write 'import name;', without '#'"),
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
            text!("'#{name}' needs {what}"),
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
            text!("unexpected text at the end of '#{name}'"),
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
        if let Some(f) = self.unit.stack.last_mut() {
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
                known = self.unit.macros.find(t.text).is_some();
                self.expect_end(line, &line.rest[1..]);
            }
            found => self.expected(line, found, "the name of a macro"),
        }
        self.open(line, known == (word == "ifdef"));
    }
    fn elif(&mut self, line: &Line) -> Result<(), Stop> {
        if line.rest.is_empty() {
            let d = Diag::warning(15204, line.name.span(), "'#elif' needs a condition")
                .here("this is read as '#else'")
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
                    && let Some(c) = self
                        .unit
                        .stack
                        .last_mut()
                        .and_then(|f| f.conditions.last_mut())
                {
                    c.state = State::Taken;
                }
            }
            _ => c.state = State::After,
        }
        Ok(())
    }
    /// Reports a word that other languages have for `#elif`.
    ///
    /// It is unknown here, so the lines after it stay part of the branch before it.
    /// When that branch is skipped, nothing else tells that they are missing.
    fn foreign_elif(&mut self, line: &Line, word: &str) {
        let last = self.unit.stack.last().and_then(|f| f.conditions.last());
        let severity = match last.map(|c| c.state) {
            Some(State::Before) => Severity::Warning,
            Some(State::After) => return,
            Some(State::Taken) | None => Severity::Error,
        };
        let place = line.name.span();
        let what = text!("unknown directive '#{word}'");
        let d = Diag::new(severity, Code::upstream(15101), place, what);
        self.report(match word {
            "elifdef" => d.help("write '#elif defined(NAME)'"),
            "elifndef" => d.help("write '#elif !defined(NAME)'"),
            _ => d.here("write 'elif'").fix(place, "elif"),
        });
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
        let last = self.unit.stack.last().and_then(|f| f.conditions.last());
        let Some(c) = last else {
            self.without_if(line);
            return None;
        };
        if let Some(otherwise) = c.otherwise {
            let name = spelling(&line.name, self.cx);
            let d = Diag::error(
                15002,
                line.name.span(),
                text!("'#{name}' cannot follow '#else'"),
            )
            .note(otherwise, "the '#else' is here");
            self.report(d);
            return None;
        }
        self.unit
            .stack
            .last_mut()
            .and_then(|f| f.conditions.last_mut())
    }
    fn without_if(&mut self, line: &Line) {
        let name = Text::from(spelling(&line.name, self.cx));
        self.report(
            Diag::error(
                15001,
                line.name.span(),
                text!("'#{name}' without an '#if' before it"),
            )
            .help("remove the line, or add the '#if' that it belongs to"),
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
                self.expected(line, None, "'>' after the path");
                return Ok(());
            }
            (found, _) => {
                self.expected(line, found, "a path in quotes or in '<' and '>'");
                return Ok(());
            }
        };
        self.expect_end(line, &tokens[used..]);
        let Some(from) = self.unit.stack.last().map(|f| f.source) else {
            return Ok(());
        };
        let Some(source) = self.files.include(&path, quoted, from, self.cx)? else {
            let first = tokens.first().map_or(span, Token::span);
            let d = Diag::error(15300, span, text!("cannot find the file '{path}'"))
                .token(first)
                .help("check the path, and that its folder is one of those that are searched");
            self.report(d);
            return Ok(());
        };
        self.unit.includes.push((from, source));
        let identity = self.files.identity(source);
        if self.unit.once.contains(&identity) {
            return Ok(());
        }
        if self.unit.stack.iter().any(|f| f.identity == identity) {
            let d = Diag::error(15302, span, text!("the file '{path}' includes itself"))
                .help("add '#pragma once' at the start of the file");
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
        let old = self.unit.macros.find(name.text);
        if let Some(old) = old.map(|id| self.unit.macros.get(id)) {
            let word = self.cx.names.get(name.text);
            let d = if old.name.is_unknown() {
                Diag::warning(
                    15404,
                    name.span(),
                    text!("the macro '{word}' is built in, and is now replaced"),
                )
            } else {
                Diag::warning(
                    15400,
                    name.span(),
                    text!("the macro '{word}' is defined again"),
                )
            };
            let d = match old.name {
                Span::NONE => d,
                old if old == name.span() => d.read_again(self.cx.sources),
                old => d
                    .note_code(15400, old, "it was defined here")
                    .help(text!("add '#undef {word}' before this line")),
            };
            self.report(d);
        }
        let m = Macro::new(name.span(), kind, body, self.cx);
        self.unit.macros.define(name.text, m);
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
                    self.bad_parameters(line, i, "a name or '...'");
                    return (params, line.rest.len());
                }
            };
            if let Some(p) = params.last_mut().filter(|p| p.variadic) {
                p.variadic = false;
                let d = Diag::error(15409, p.span, "'...' must be the last parameter");
                self.cx.diags.push(d);
            }
            if params.iter().any(|p| p.name == name) {
                let word = self.cx.names.get(name);
                let d = Diag::error(
                    15408,
                    span,
                    text!("the macro already has a parameter '{word}'"),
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
                    self.bad_parameters(line, i, "',' or ')'");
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
        if self.unit.macros.find(name.text).is_some() {
            self.unit.macros.undefine(name.text);
            return;
        }
        let word = self.cx.names.get(name.text);
        let d = Diag::warning(
            15401,
            name.span(),
            text!("the macro '{word}' is not defined, so there is nothing to undo"),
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
                let d = Diag::error(15104, t.span(), "'#line' needs the number of a line")
                    .help("write '#line default' to go back to the real numbers");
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
            let d = Diag::error(15600, line.end, "'#pragma' needs a name")
                .token(line.name.span())
                .help("slag knows '#pragma once' and '#pragma warning(...)'");
            self.report(d);
            return Ok(());
        };
        match self.cx.names.get(name.text) {
            "once" => {
                self.expect_end(line, &line.rest[1..]);
                if let Some(f) = self.unit.stack.last() {
                    self.unit.once.insert(f.identity);
                }
            }
            "warning" => self.pragma_warning(line)?,
            word => {
                let d = Diag::warning(
                    15601,
                    name.span(),
                    text!("'#pragma {word}' is unknown and has no effect"),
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
            self.bad_warning(line, all.get(i), "'('");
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
                self.unit.warnings.push(span(i));
                i += 1;
            }
            "pop" => {
                self.unit.warnings.pop(span(i), self.cx.diags);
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
                            "'push', 'pop', 'default', 'disable', 'error', 'once' or 'suppress'";
                        self.bad_warning(line, all.get(i), what);
                        return Ok(());
                    }
                    other => {
                        let d = Diag::warning(
                            15613,
                            place,
                            text!("'{other}' is not a thing that '#pragma warning' can do"),
                        )
                        .help("use 'push', 'pop', 'default', 'disable', 'error', 'once' or 'suppress'");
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
                            "'suppress' is about the next line, but the file ends here",
                        )
                        .help("write 'disable' to turn the warning off for the rest of the file");
                        self.report(d);
                        return Ok(());
                    }
                }
                i += 1;
                if kind(i) != Some(Kind::Colon) {
                    self.bad_warning(line, all.get(i), "':'");
                    return Ok(());
                }
                i += 1;
                while let Some(t) = all.get(i).filter(|t| t.kind == Kind::Int) {
                    let number = to_int(self.cx.names.get(t.text)) as u32;
                    let place = self.cx.sources.visible(t.span());
                    self.unit
                        .warnings
                        .change(number, effect, place, end, self.cx.diags);
                    i += 1;
                }
                match kind(i) {
                    Some(Kind::Semi) => i += 1,
                    Some(Kind::RParen) => break,
                    _ => {
                        self.bad_warning(line, all.get(i), "a number, ';' or ')'");
                        return Ok(());
                    }
                }
            },
        }
        if kind(i) != Some(Kind::RParen) {
            self.bad_warning(line, all.get(i), "')'");
            return Ok(());
        }
        self.expect_end(line, &all[i + 1..]);
        Ok(())
    }
    fn bad_warning(&mut self, line: &Line, found: Option<&Token>, what: &str) {
        let d = Diag::error(
            20002,
            found.map_or(line.end, Token::span),
            text!("expected {what} in '#pragma warning'"),
        )
        .help("write for example '#pragma warning(disable: 30081)'");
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
            let d = Diag::error(15206, place, "'#version' needs the number of a version")
                .help("write for example '#version 460'");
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
        let versions = "the versions are 2018 ('legacy'), 2025 and 2026 ('latest')";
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
                    Diag::error(15208, t.span(), text!("unknown language '{word}'"))
                        .help("write '#lang slang 2026'")
                } else {
                    Diag::error(15207, t.span(), text!("unknown version '{word}' of Slang"))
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
        let Some(old) = self.unit.language else {
            self.unit.language = Some(Language {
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
                "keep only one of '#version' and '#lang'",
            )
        } else if !glsl && old.version != version {
            (
                126,
                "the file names two versions of Slang",
                "keep only one '#lang'",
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
