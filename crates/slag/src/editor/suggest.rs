//! What could stand at the cursor.
//!
//! The text there is unfinished, so the compiler reads the file with another word in it.
//! The checker notes what it could find at the place of that word.

use super::outline::Shape;
use super::vocabulary::{self, DECLARATIONS, SEMANTICS, STATEMENTS};
use super::{About, Part, View};
use crate::load::{self, Typed};
use crate::{Missing, Request, Session, path};
use slag_base::{List, Name, Set, Text, text};
use slag_ir::{Cap, Sym, System, Term, TermId};
use slag_sema::describe::Brackets;
use slag_sema::notes::{Callee, Offer, Offered, Used};
use slag_sema::{GenericsId, Kind, flag};
use slag_syntax::{Kind as Token, SPELLINGS, Token as Piece, Tokens, lex};

/// Names, and the look at the file that explains them.
pub struct Suggestions {
    pub list: List<Suggestion>,
    /// They belong to what stands before a dot.
    pub is_member: bool,
    view: View,
    cx: GenericsId,
    /// Where the word starts that they replace.
    start: u32,
}

/// One thing that could stand at the cursor.
#[derive(Clone, Debug)]
pub struct Suggestion {
    pub label: Text,
    pub shape: Shape,
    /// What can be said without looking it up.
    pub detail: Text,
    /// What fits the place best has the lowest number.
    pub rank: Option<u32>,
    source: Option<Offered>,
}

impl Suggestion {
    fn word(label: &str, shape: Shape) -> Suggestion {
        Suggestion {
            label: Text::from(label),
            shape,
            detail: Text::new(),
            rank: None,
            source: None,
        }
    }
}

/// A place where the name of a file or module stands.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Files {
    /// It is a file for `#include`, and not a module.
    pub is_include: bool,
    /// The folder that is already written, with its last `/`.
    pub folder: Text,
    /// Which bytes the name of the file takes the place of.
    pub start: u32,
    pub end: u32,
    /// What has to be added behind a name.
    pub closing: &'static str,
}

/// What the text before the cursor says about the place.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Context {
    /// A name of the program, or a word of the language.
    Any,
    /// Behind a dot, so no word of the language fits.
    Member,
    Attribute,
    Capability,
    Semantic,
    /// A member that takes the place of one from an interface.
    Override,
    /// Inside of a number, a comment or a text.
    Nothing,
}

/// The word at the cursor and the tokens before it.
struct Cursor<'a> {
    text: &'a str,
    start: usize,
    end: usize,
    before: &'a [Piece],
    base: u32,
}

impl Cursor<'_> {
    fn kind(&self, back: usize) -> Token {
        match self.before.len().checked_sub(back + 1) {
            Some(i) => self.before[i].kind,
            None => Token::Semi,
        }
    }
    fn word(&self, back: usize) -> &str {
        let Some(i) = self.before.len().checked_sub(back + 1) else {
            return "";
        };
        let t = &self.before[i];
        let start = (t.loc.0 - self.base) as usize;
        match t.kind {
            Token::Ident => self.text.get(start..start + t.len as usize).unwrap_or(""),
            _ => "",
        }
    }
    fn context(&self) -> Context {
        let word = &self.text[self.start..self.end];
        if word.starts_with(|c: char| c.is_ascii_digit()) || self.is_in_text() {
            return Context::Nothing;
        }
        // A single colon or a comparison has just been written, and nobody wants a list for that.
        let head = &self.text[..self.start];
        if word.is_empty()
            && (head.ends_with(':') && !head.ends_with("::")
                || head.ends_with('>') && !head.ends_with("->"))
        {
            return Context::Nothing;
        }
        if let Some(c) = self.in_mark() {
            return c;
        }
        match self.kind(0) {
            Token::Dot | Token::Arrow | Token::Scope => Context::Member,
            Token::Colon if self.is_after_declaration() => Context::Semantic,
            _ if self.word(0) == "override" => Context::Override,
            _ if self.word(0) == "case" && self.is_target_switch() => Context::Capability,
            _ => Context::Any,
        }
    }
    /// Whether the cursor stands in a comment or between quotes.
    fn is_in_text(&self) -> bool {
        let Some(t) = self.before.last() else {
            return is_comment(&self.text[..self.start]);
        };
        let end = (t.loc.0 - self.base) as usize + t.len as usize;
        match self.text.get(end.min(self.start)..self.start) {
            Some(between) => is_comment(between) || t.kind == Token::Str && end > self.start,
            None => false,
        }
    }
    /// What the brackets of an attribute ask for, if the cursor is inside of them.
    fn in_mark(&self) -> Option<Context> {
        let mut depth = 0;
        let mut name = "";
        for (i, t) in self.before.iter().enumerate().rev() {
            match t.kind {
                Token::RParen => depth += 1,
                Token::LParen if depth > 0 => depth -= 1,
                Token::LParen => {
                    if !name.is_empty() {
                        return None;
                    }
                    let back = self.before.len() - i;
                    name = self.word(back);
                    if matches!(name, "__requireCapability" | "__require_capability") {
                        return Some(Context::Capability);
                    }
                    if name.is_empty() {
                        return None;
                    }
                }
                Token::LBracket => {
                    let before = i.checked_sub(1).map(|i| self.before[i].kind);
                    let is_mark = before.is_none_or(|k| {
                        matches!(
                            k,
                            Token::Semi | Token::LBrace | Token::RBrace | Token::RBracket
                        )
                    });
                    return match name {
                        _ if !is_mark || depth > 0 => None,
                        "" => Some(Context::Attribute),
                        "require" => Some(Context::Capability),
                        _ => None,
                    };
                }
                Token::Semi | Token::LBrace | Token::RBrace | Token::RBracket => return None,
                _ => {}
            }
        }
        None
    }
    /// Whether the colon before the cursor stands behind a variable, a parameter or a function.
    fn is_after_declaration(&self) -> bool {
        if self.kind(1) == Token::RParen {
            return true;
        }
        if self.kind(1) != Token::Ident && self.kind(1) != Token::RBracket {
            return false;
        }
        let (mut words, mut depth) = (0, 0);
        for back in 1..self.before.len() {
            match self.kind(back) {
                Token::RBracket | Token::Greater | Token::RParen => depth += 1,
                Token::LBracket | Token::Less | Token::LParen if depth > 0 => depth -= 1,
                // The constraint of a generic parameter.
                Token::Less => return false,
                Token::Semi | Token::LBrace | Token::RBrace | Token::LParen => break,
                Token::Comma if depth == 0 => break,
                Token::Question => return false,
                Token::Ident if depth == 0 => match self.word(back) {
                    "struct" | "class" | "interface" | "enum" | "extension" | "let" | "var"
                    | "property" | "associatedtype" | "case" | "func" | "where" => return false,
                    _ => words += 1,
                },
                _ => {}
            }
        }
        words > 1
    }
    /// Whether the cursor stands behind a `<` that nothing has closed, which can be a comparison too.
    fn is_after_less(&self) -> bool {
        let mut depth = 0;
        for back in 0..self.before.len() {
            match self.kind(back) {
                Token::Greater | Token::RParen | Token::RBracket => depth += 1,
                Token::Less | Token::LParen | Token::LBracket if depth > 0 => depth -= 1,
                Token::Less => return !self.word(back + 1).is_empty(),
                Token::Semi | Token::LBrace | Token::RBrace | Token::LParen => return false,
                _ => {}
            }
        }
        false
    }
    fn is_target_switch(&self) -> bool {
        let mut depth = 0;
        for back in 0..self.before.len() {
            match self.kind(back) {
                Token::RBrace => depth += 1,
                Token::LBrace if depth > 0 => depth -= 1,
                Token::LBrace => return self.word(back + 1) == "__target_switch",
                _ => {}
            }
        }
        false
    }
}

/// Whether text between two tokens ends inside of a comment.
fn is_comment(between: &str) -> bool {
    let line = between.rsplit('\n').next().unwrap_or(between);
    let open = between.rfind("/*");
    let is_open = open.is_some_and(|at| !between[at..].contains("*/"));
    is_open || line.contains("//")
}

/// Says what is needed when a file or module is being named at a place. Only the host knows which ones there are.
pub fn file_place(source: &str, at: u32) -> Option<Files> {
    let at = at as usize;
    let line_start = source.get(..at)?.rfind('\n').map_or(0, |n| n + 1);
    let head = &source[line_start..at];
    let rest = source[at..].lines().next().unwrap_or_default();
    let trimmed = head.trim_start();
    let word_end = |rest: &str, ends: &[char]| rest.find(ends).unwrap_or(rest.len());
    if let Some(directive) = trimmed.strip_prefix('#') {
        let name = directive.trim_start().strip_prefix("include")?.trim_start();
        let written = name.strip_prefix(['"', '<'])?;
        let (quote, closing) = match name.starts_with('<') {
            true => ('>', ">"),
            false => ('"', "\""),
        };
        if written.contains(quote) {
            return None;
        }
        let end = word_end(rest, &[quote]);
        let is_closed = rest[end..].starts_with(quote);
        return Some(files(
            true,
            written,
            at,
            at + end,
            if is_closed { "" } else { closing },
        ));
    }
    let trimmed = trimmed
        .strip_prefix("__exported")
        .map_or(trimmed, str::trim_start);
    let mut names = ["import", "__include", "implementing"].iter();
    let name = names.find_map(|w| trimmed.strip_prefix(w))?;
    if !name.starts_with([' ', '\t', '"']) || name.contains(';') {
        return None;
    }
    let name = name.trim_start();
    if let Some(written) = name.strip_prefix('"') {
        if written.contains('"') {
            return None;
        }
        let end = word_end(rest, &['"', ';']);
        let is_closed = rest[end..].starts_with('"');
        let closing = if is_closed { "" } else { "\"" };
        return Some(files(false, written, at, at + end, closing));
    }
    let end = word_end(rest, &[';', ' ', '\t']);
    let written = name.replace('.', "/");
    Some(files(false, &written, at, at + end, ""))
}

fn files(is_include: bool, written: &str, at: usize, end: usize, closing: &'static str) -> Files {
    let folder = written.rfind('/').map_or(0, |n| n + 1);
    Files {
        is_include,
        folder: Text::from(&written[..folder]),
        start: (at - (written.len() - folder)) as u32,
        end: end as u32,
        closing,
    }
}

impl Session {
    /// What could stand at a place in the first file of a request.
    ///
    /// `source` is the text of the file as the host has given it.
    pub fn suggest(
        &mut self,
        request: &Request,
        source: &str,
        at: u32,
    ) -> Result<Option<Suggestions>, List<Missing>> {
        let at = at as usize;
        if !source.is_char_boundary(at) {
            return Ok(None);
        }
        let is_word = |c: char| c.is_alphanumeric() || c == '_';
        let start = source[..at].trim_end_matches(is_word).len();
        let end = source.len() - source[at..].trim_start_matches(is_word).len();
        let (context, is_after_less) = context_at(source, start, end);
        if context == Context::Nothing {
            return Ok(None);
        }
        let Some(file) = request.modules.first().and_then(|m| m.files.first()) else {
            return Ok(None);
        };
        // No program uses this word, and it is as long as the one that it replaces.
        let word: Text = core::iter::repeat_n('_', (end - start).max(1)).collect();
        let place = start as u32;
        let mut found = None;
        // A statement that is not finished can take the next one with it.
        for ending in [">", "", ";"] {
            if ending == ">" && !is_after_less {
                continue;
            }
            let typed = Typed {
                path: path::normal(file),
                start,
                end,
                word: text!("{word}{ending}"),
            };
            let part = Part::Touching(place, place);
            let Some(mut view) = self.look(request, part, Some(typed))? else {
                return Ok(None);
            };
            let is_generic = |v: &View| {
                let mut calls = v.notes.calls.iter();
                calls.any(|c| v.is_angle(c) && v.argument_at(c, place).is_some())
            };
            if ending == ">" && !is_generic(&view) {
                continue;
            }
            let offer = view.notes.offer.take();
            let is_found = offer.is_some();
            found = Some((view, offer));
            if is_found || !matches!(context, Context::Any | Context::Member) {
                break;
            }
        }
        let Some((view, offer)) = found else {
            return Ok(None);
        };
        let typed = &source[start..at];
        Ok(view.suggestions(context, offer, place, typed))
    }
}

/// The context, and whether a list of generic arguments can be open there.
fn context_at(source: &str, start: usize, end: usize) -> (Context, bool) {
    let mut names = slag_base::Names::new();
    let mut sources = slag_base::Sources::new();
    let id = sources.add_file("", Text::from(source));
    let base = sources.start_of(id).0;
    let mut cx = slag_syntax::Context {
        names: &mut names,
        sources: &mut sources,
        diags: &mut slag_base::Diags::new(),
        meter: &mut slag_base::Meter::unlimited(),
    };
    let tokens: Tokens = lex::lex(id, &mut cx);
    let tokens = tokens.as_slice();
    let count = tokens.partition_point(|t| t.loc.0 - base < start as u32);
    let count = count.min(tokens.len().saturating_sub(1));
    let cursor = Cursor {
        text: source,
        start,
        end,
        before: &tokens[..count],
        base,
    };
    (cursor.context(), cursor.is_after_less())
}

impl Suggestions {
    /// The text of any file that was read.
    pub fn text_of(&self, path: &str) -> Option<&str> {
        self.view.text_of(path)
    }
    /// Everything that is known about one of them.
    pub fn explain(&mut self, index: usize) -> Option<About> {
        let s = self.list.get(index)?;
        let Some(source) = s.source else {
            let before = self.view.text().get(..self.start as usize)?;
            return vocabulary::about(before, &s.label);
        };
        let (cx, view) = (self.cx, &mut self.view);
        let w = &mut view.world;
        let code = match source {
            Offered::Decl(u) => {
                let out = About::default();
                return view.about_decl(cx, &u, Brackets::Round, out).map(|a| a.1);
            }
            Offered::Unread(m, _) => {
                let name = w.names.lookup(&s.label)?;
                let sym = w.first_declared(m, name)?;
                let u = Used::plain(w, sym).ok()?;
                let out = About::default();
                return view.about_decl(cx, &u, Brackets::Round, out).map(|a| a.1);
            }
            Offered::Variable(v) => {
                let is_let = view.notes.lets.contains(&v.at.start);
                w.heading_of_variable(cx, &v, is_let)
            }
            Offered::Param(i) => w.heading_of_param(cx, i),
            Offered::Alias(t) => text!("typealias {} = {}", s.label, w.show_full(cx, t)),
            Offered::Part(t) => text!("{} {}", w.show_full(cx, t), s.label),
            Offered::This => return None,
        };
        Some(About {
            code,
            ..About::default()
        })
    }
}

impl View {
    fn suggestions(
        mut self,
        context: Context,
        offer: Option<Offer>,
        at: u32,
        typed: &str,
    ) -> Option<Suggestions> {
        let mut out = Suggestions {
            list: List::new(),
            is_member: context == Context::Member,
            cx: GenericsId(0),
            start: at,
            view: self,
        };
        let words = |list: &[&str], shape| {
            let words = list.iter().map(|w| Suggestion::word(w, shape));
            words.collect::<List<_>>()
        };
        match context {
            Context::Nothing => return None,
            Context::Semantic => {
                out.list = words(SEMANTICS, Shape::Keyword);
                let all = System::ALL.iter().map(|s| s.name());
                let all = all.filter(|s| System::from_semantic(s).is_some());
                out.list
                    .extend(all.map(|s| Suggestion::word(s, Shape::Keyword)));
            }
            Context::Capability => {
                let all = Cap::all().filter(|c| !c.is_internal());
                out.list = all
                    .map(|c| Suggestion::word(c.public_name(), Shape::EnumCase))
                    .collect();
            }
            Context::Attribute => {
                let known = slag_sema::attributes::attributes().map(|a| a.0);
                // Those that start like this are for the library, but for the one that declares others.
                let known = known.filter(|n| !n.starts_with("__") || *n == "__AttributeUsage");
                let others = SPELLINGS.iter().map(|s| s.0);
                let all = known.chain(others);
                out.list = all.map(|n| Suggestion::word(n, Shape::Keyword)).collect();
                let own = out.view.own_attributes();
                out.list.extend(own);
                let declared = out.view.main.map(|m| out.view.world.declared_attributes(m));
                let declared = declared.unwrap_or_default().into_iter();
                out.list
                    .extend(declared.map(|n| Suggestion::word(&n, Shape::Keyword)));
            }
            Context::Override => {
                let list = out.view.overrides(at);
                out.list = list;
            }
            Context::Member | Context::Any => {
                self = out.view;
                let around = self.innermost(at);
                let is_in_code = matches!(self.world.kind(around), Kind::Func | Kind::Ctor)
                    || self.world.kind(around).is_accessor();
                let offer = match offer {
                    Some(offer) => offer,
                    None if context == Context::Any => {
                        self.world.run(|w| w.names_inside(around)).ok()?
                    }
                    None => return None,
                };
                out.is_member = offer.is_member;
                out.cx = offer.cx;
                out.list = self.ranked(&offer, at, typed);
                if !offer.is_member {
                    let list = if is_in_code { STATEMENTS } else { DECLARATIONS };
                    let mut known: Set<Text> = out.list.iter().map(|s| s.label.clone()).collect();
                    let mut more = words(list, Shape::Keyword);
                    more.extend(self.macro_names());
                    more.retain(|s| known.insert(s.label.clone()));
                    out.list.append(&mut more);
                }
                out.view = self;
            }
        }
        Some(out)
    }
    fn macro_names(&self) -> List<Suggestion> {
        let macros = self.loaded.macros.get(&self.file);
        let all = macros.iter().flat_map(|m| m.iter(&self.world.sources));
        let own = all.filter(|d| d.at.is_some());
        own.map(|d| Suggestion::word(d.name, Shape::Macro))
            .collect()
    }
    /// The structs with which the program adds attributes of its own.
    fn own_attributes(&self) -> List<Suggestion> {
        let w = &self.world;
        let mut out = List::new();
        let Some(usage) = w.names.lookup("__AttributeUsage") else {
            return out;
        };
        for (s, d) in w.syms.iter() {
            if d.kind == Kind::Struct
                && !w.is_library(s)
                && w.ast_of(s).attr(d.decl, usage).is_some()
            {
                let name = w.sym_name(s);
                let name = name.strip_suffix("Attribute").unwrap_or(name);
                out.push(Suggestion::word(name, Shape::Keyword));
            }
        }
        out
    }
    /// The declaration around a place that has the shortest text.
    fn innermost(&self, at: u32) -> Sym {
        let Some(m) = self.main else {
            return Sym::NONE;
        };
        let mut best = (self.world.modules[m].root, u32::MAX);
        for s in load::written(&self.world, m) {
            let kind = self.world.kind(s);
            let is_scope = kind.has_members()
                || kind.is_accessor()
                || matches!(kind, Kind::Func | Kind::Ctor | Kind::Namespace);
            if let Some((a, b)) = self.range_of(s)
                && is_scope
                && (a..=b).contains(&at)
                && b - a < best.1
            {
                best = (s, b - a);
            }
        }
        best.0
    }
    /// The types that would fit at the cursor: the one of a variable, or those of the parameter of each function that the call can mean.
    fn wanted(&mut self, offer: &Offer, at: u32) -> List<TermId> {
        let mut out = List::new();
        out.extend(offer.wanted);
        let calls = self.notes.calls.iter();
        let around = calls.filter_map(|c| Some((c, self.argument_at(c, at)?)));
        let around = around.max_by_key(|(c, _)| c.open);
        let Some((call, argument)) = around.map(|(c, i)| (c.clone(), i)) else {
            return out;
        };
        let Callee::Any(all, _) = &call.what else {
            return out;
        };
        let is_angle = self.is_angle(&call);
        for u in all {
            let w = &mut self.world;
            let ty = w.run(|w| {
                if is_angle {
                    let g = w.generics(u.sym)?;
                    let g = &w.generics_table[g];
                    let p = g.params.get(g.outer as usize + argument);
                    let p = p.filter(|p| p.kind == slag_sema::ParamKind::Value);
                    return Ok(p.map(|p| p.ty));
                }
                let sig = w.sig(u.sym)?;
                let ty = w.sig_table[sig].params.get(argument).map(|p| p.ty);
                ty.map(|t| w.fill(t, u.args)).transpose()
            });
            if let Ok(Some(ty)) = ty
                && !out.contains(&ty)
            {
                out.push(ty);
            }
        }
        out
    }
    /// The names in an offer, each once. When it is known what is needed, what fits comes first.
    fn ranked(&mut self, offer: &Offer, at: u32, typed: &str) -> List<Suggestion> {
        let wanted = match offer.is_member {
            true => List::new(),
            false => self.wanted(offer, at),
        };
        let mut seen: Set<Name> = Set::new();
        let mut out = List::new();
        for item in offer.items.iter() {
            let is_inner = self.world.name(item.name).starts_with("__") && !typed.starts_with('_');
            let mut what = item.what;
            if let Offered::Unread(m, _) = what {
                if is_inner || seen.contains(&item.name) {
                    continue;
                }
                if let Some(s) = self.world.first_declared(m, item.name)
                    && let Ok(u) = Used::plain(&mut self.world, s)
                {
                    what = Offered::Decl(u);
                }
            }
            let (shape, ty, is_library) = self.look_of(what);
            if is_inner && is_library || !seen.insert(item.name) {
                continue;
            }
            let label = text!("{}", self.world.name(item.name));
            let mut rank = None;
            let mut detail = Text::new();
            if let Offered::Part(t) = what {
                detail = self.world.show_full(offer.cx, t);
                // They come in the order of the type.
                rank = self.world.as_vector(t).is_none().then_some(0);
            } else if let Some(ty) = ty {
                rank = self.rank_of(what, ty, &wanted, is_library);
            }
            out.push(Suggestion {
                label,
                shape,
                detail,
                rank,
                source: Some(what),
            });
        }
        out
    }
    /// How well something fits one of the types, or nothing if it does not.
    fn rank_of(
        &self,
        what: Offered,
        ty: TermId,
        wanted: &[TermId],
        is_library: bool,
    ) -> Option<u32> {
        let w = &self.world;
        let is_type = match what {
            Offered::Decl(u) => w.kind(u.sym).is_type() && w.kind(u.sym) != Kind::Interface,
            Offered::Alias(_) => true,
            _ => false,
        };
        let head = |t| match w.terms.get(t) {
            Term::Ref { sym, .. } => Some(sym),
            _ => None,
        };
        let one = |&t: &TermId| {
            if t == ty {
                return Some(match (is_type, w.is_enum(t)) {
                    // Only its name leads to its cases.
                    (true, Some(_)) => 0,
                    _ => 1,
                });
            }
            (head(t).is_some() && head(t) == head(ty)).then_some(2)
        };
        let best = wanted.iter().filter_map(one).min()?;
        let far = match what {
            Offered::Decl(u) => Some(w.module_of(u.sym)) != self.main,
            _ => false,
        };
        Some(best + far as u32 + is_library as u32)
    }
    /// The picture for something, and its type or what a call of it gives.
    fn look_of(&mut self, what: Offered) -> (Shape, Option<TermId>, bool) {
        let w = &mut self.world;
        let u = match what {
            Offered::Decl(u) => u,
            Offered::Variable(v) => return (Shape::Variable, Some(v.ty), false),
            Offered::Param(_) => return (Shape::TypeParameter, None, false),
            Offered::Part(t) => return (Shape::Variable, Some(t), false),
            Offered::Alias(t) => return (Shape::Alias, Some(t), false),
            Offered::This => return (Shape::Keyword, None, false),
            Offered::Unread(..) => return (Shape::Function, None, true),
        };
        let s = u.sym;
        let shape = match w.kind(s) {
            Kind::Namespace | Kind::Module => Shape::Namespace,
            Kind::Struct | Kind::Block => Shape::Struct,
            Kind::Class => Shape::Class,
            Kind::Interface => Shape::Interface,
            Kind::Enum => Shape::Enum,
            Kind::Case => Shape::EnumCase,
            Kind::Alias => Shape::Alias,
            Kind::Assoc => Shape::AssociatedType,
            Kind::Property => Shape::Property,
            Kind::Field | Kind::Bits => Shape::Field,
            Kind::Global => Shape::Variable,
            Kind::Func if w.owner(s).is_some() => Shape::Method,
            _ => Shape::Function,
        };
        let is_library = w.is_library(s);
        let ty = w.run(|w| {
            let t = match shape {
                Shape::Function | Shape::Method | Shape::Property => {
                    let sig = w.sig(s)?;
                    w.sig_table[sig].result
                }
                Shape::Namespace | Shape::AssociatedType | Shape::Interface => return Ok(None),
                Shape::Struct | Shape::Class | Shape::Enum => w.self_ref(s)?,
                _ => w.type_of(s)?,
            };
            w.fill(t, u.args).map(Some)
        });
        (shape, ty.ok().flatten(), is_library)
    }
    /// The members that the interfaces of the type at the cursor ask for, ready to be written.
    fn overrides(&mut self, at: u32) -> List<Suggestion> {
        let mut out: List<Suggestion> = List::new();
        let around = self.innermost(at);
        if !self.world.kind(around).has_members() {
            return out;
        }
        let w = &mut self.world;
        let found = w.run(|w| {
            let mut found = List::new();
            let cx = w.inner_generics(around)?;
            let ty = w.this_type(around)?;
            for u in w.requirements(cx, ty)? {
                found.push((w.requirement(cx, &u)?, w.has(u.sym, flag::STATIC), u));
            }
            Ok(found)
        });
        for ((before, rest), is_static, u) in found.unwrap_or_default() {
            let own = Suggestion::word("static", Shape::Keyword);
            let mut results = List::from([
                own,
                Suggestion {
                    source: Some(Offered::Decl(u)),
                    ..Suggestion::word(&text!("{before} {rest}"), Shape::Method)
                },
                Suggestion {
                    rank: Some(1),
                    ..Suggestion::word(&before, Shape::Struct)
                },
            ]);
            if !is_static {
                results.remove(0);
            }
            for r in results {
                if !out.iter().any(|o| o.label == r.label) {
                    out.push(r);
                }
            }
        }
        out
    }
}
