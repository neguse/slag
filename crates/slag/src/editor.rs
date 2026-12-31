//! What an editor asks about a source while somebody writes it.
//!
//! A [`View`] is one look at a file. It is made for one question and then thrown away, so nothing in it can become outdated.
//! Unlike the compiler it goes on after every mistake, because the text is unfinished most of the time.
//! All places are bytes in the text of a file. Nothing here knows how an editor counts or talks.

mod calls;
mod colors;
mod comments;
mod outline;
mod suggest;
mod vocabulary;

pub use calls::{Hint, Signature, Signatures};
pub use colors::{Color, Colored};
pub use comments::markdown;
pub use outline::{Shape, Symbol};
pub use suggest::{Files, Suggestion, Suggestions, file_place};

use crate::load::{self, Modules, Reading, Store, Typed};
use crate::{Missing, ModuleRequest, Request, Session, Status, path};
use slag_base::{
    Diag, Diags, Id, List, Loc, Map, Names, Severity, SourceId, Span, Stop, Text, text,
};
use slag_ir::Sym;
use slag_sema::describe::Brackets;
use slag_sema::notes::{Callee, Meant, Note, Notes, Used, Variable};
use slag_sema::{Kind, ModuleId, World};
use slag_syntax::{Context, DeclKind, Tokens, Word, lex};

/// How much work goes into one answer. Without a limit, a source that takes forever would silence the editor.
const MAX_WORK: u64 = 400_000_000;

/// A part of a file, in bytes.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Spot {
    pub path: Text,
    pub start: u32,
    pub end: u32,
}

/// A message about the sources, with places that an editor can go to.
#[derive(Clone, PartialEq, Debug)]
pub struct Report {
    pub severity: Severity,
    pub code: Text,
    pub text: Text,
    /// `None` when it has nothing to do with a file.
    pub at: Option<Spot>,
    /// Other places that belong to it, each with what it says about them.
    pub related: List<(Spot, Text)>,
    pub help: List<Text>,
    /// Edits that solve the problem together.
    pub fixes: List<(Spot, Text)>,
}

/// The messages of a request with the files that they depend on.
#[derive(Clone, Default, Debug)]
pub struct Reports {
    pub list: List<Report>,
    pub files: List<Text>,
}

/// Everything that is worth showing about a name.
#[derive(Clone, Default, Debug)]
pub struct About {
    /// What it is, as a program would write it.
    pub code: Text,
    /// It could have comments of its own, unlike a name inside of a function.
    pub is_declaration: bool,
    /// The comments of its declaration, as Markdown.
    pub docs: Text,
    /// What the checker knows besides.
    pub remark: Text,
    pub declared: Option<Spot>,
    /// The name of a declaration of the library with those around it, which has no file to show.
    pub library: Option<Text>,
    /// How many other declarations could be meant.
    pub others: usize,
}

/// The parts of a file that an answer depends on.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Part {
    All,
    /// The declarations that touch a range of bytes.
    Touching(u32, u32),
}

/// A file with everything that was found out about its names.
pub struct View {
    world: World,
    loaded: Modules,
    file: SourceId,
    main: Option<ModuleId>,
    /// The tokens of the text as it is written, before any directive or macro.
    tokens: Tokens,
    notes: Notes,
    /// What each name means, by its first byte.
    names: Map<u32, Note>,
}

/// A path as the compiler writes it: with `/` between its parts, and without a step that leads back or nowhere.
///
/// An editor names files in the way of its machine, and has to know them again in what the compiler says.
pub fn normal_path(path: &str) -> Text {
    path::normal(path)
}

impl Session {
    /// The messages for the module that the first file of a request belongs to.
    pub fn reports(&mut self, request: &Request) -> Result<Reports, List<Missing>> {
        let Some(first) = request.modules.first().and_then(|m| m.files.first()) else {
            return Ok(Reports::default());
        };
        let first = path::normal(first);
        if let Some(owner) = self.owner_of(request)? {
            // Alone it would lack what the other files of its module declare.
            let mut request = request.clone();
            request.modules[0].files[0] = owner;
            let found = self.reports_of(&request)?;
            // The module may not know of the file yet.
            if found.files.contains(&first) {
                return Ok(found);
            }
        }
        self.reports_of(request)
    }
    fn reports_of(&mut self, request: &Request) -> Result<Reports, List<Missing>> {
        let (status, shown, _) = self.attempt(request);
        let Some(front) = &mut self.front else {
            return Ok(Reports::default());
        };
        if status == Status::NeedSource {
            return Err(front.loaded.take_missing());
        }
        let sources = &front.world.sources;
        Ok(Reports {
            list: shown.iter().map(|d| report(sources, d)).collect(),
            files: front.loaded.files(sources),
        })
    }
    /// The first file of the module that the first file of a request belongs to, if that is another one.
    fn owner_of(&mut self, request: &Request) -> Result<Option<Text>, List<Missing>> {
        let first = request.modules.first();
        let Some((m, path)) = first.and_then(|m| Some((m, m.files.first()?))) else {
            return Ok(None);
        };
        // Few files have the word, and only they are worth reading twice.
        let content = self.store.content(path);
        if !content.is_some_and(|c| c.contains("implementing")) {
            return Ok(None);
        }
        let mut world = self.library.clone();
        let mut loaded = Modules::default();
        let reading = reading_of(request, None);
        let (w, store) = (&mut world, &self.store);
        let owner = loaded
            .read(w, store, &reading, &m.files, m.language)
            .and_then(|files| match files.first() {
                Some(&file) => {
                    let owner = loaded.owner(w, store, &reading, file)?;
                    Ok(owner.filter(|&o| o != file))
                }
                None => Ok(None),
            });
        match owner {
            Err(Stop::NeedSource) => Err(loaded.take_missing()),
            Ok(Some(owner)) => Ok(Some(world.sources.get(owner).path.clone())),
            _ => Ok(None),
        }
    }
    /// Looks at the first file of a request. `None` when it does not exist.
    pub fn view(&mut self, request: &Request, part: Part) -> Result<Option<View>, List<Missing>> {
        self.look(request, part, None)
    }
    /// Does the same with another word at a place that is being written.
    fn look(
        &mut self,
        request: &Request,
        part: Part,
        typed: Option<Typed>,
    ) -> Result<Option<View>, List<Missing>> {
        let Some(m) = request.modules.first() else {
            return Ok(None);
        };
        let cursor = typed.as_ref().map(|t| t.start);
        let reading = reading_of(request, typed);
        let waiting = self.look.take().filter(|l| {
            l.reading == reading && l.module == *m && !l.loaded.is_outdated(&self.store)
        });
        let mut look = waiting.unwrap_or_else(|| Look {
            reading,
            module: m.clone(),
            world: self.library.clone(),
            loaded: Modules::default(),
        });
        look.world.notes = Some(Notes::default());
        look.world.meter.begin_request(Some(MAX_WORK));
        let (file, main) = match look.read(&self.store) {
            Err(Stop::NeedSource) => {
                let missing = look.loaded.take_missing();
                self.look = Some(look);
                return Err(missing);
            }
            Err(_) | Ok(None) => return Ok(None),
            Ok(Some(found)) => found,
        };
        let Look {
            mut world, loaded, ..
        } = look;
        let w = &mut world;
        let mut names = Names::new();
        let tokens = lex::lex(
            file,
            &mut Context {
                names: &mut names,
                sources: &mut w.sources,
                diags: &mut Diags::new(),
                meter: &mut w.meter,
            },
        );
        if let (Some(notes), Some(at)) = (&mut w.notes, cursor) {
            notes.cursor = w.sources.start_of(file).offset(at);
        }
        let mut view = View {
            world,
            loaded,
            file,
            main,
            tokens,
            notes: Notes::default(),
            names: Map::new(),
        };
        view.check(part);
        Ok(Some(view))
    }
}

/// The files that a look at one of them needs. It is kept while some are missing, because each of them can ask for more.
pub(crate) struct Look {
    reading: Reading,
    module: ModuleRequest,
    world: World,
    loaded: Modules,
}

impl Look {
    pub(crate) fn bytes(&self) -> usize {
        let Look {
            // The host has given these, and has the same itself.
            reading: _,
            module: _,
            world,
            loaded,
        } = self;
        world.bytes() + loaded.bytes()
    }
    /// Reads everything. Gives the file that was asked for, and its module.
    fn read(&mut self, store: &Store) -> Result<Option<(SourceId, Option<ModuleId>)>, Stop> {
        let (w, loaded, reading) = (&mut self.world, &mut self.loaded, &self.reading);
        let m = &self.module;
        let files = loaded.read(w, store, reading, &m.files, m.language)?;
        loaded.name_main(m.files.iter());
        let Some(&file) = files.first() else {
            return Ok(None);
        };
        let mut main = None;
        let mut starts = List::new();
        match loaded.owner(w, store, reading, file) {
            Err(Stop::NeedSource) => return Err(Stop::NeedSource),
            Ok(Some(owner)) if owner != file => starts.push(List::from([owner])),
            _ => {}
        }
        starts.push(files);
        for files in starts {
            // The module may not know of the file yet. Then the file is all that there is.
            if loaded.has_taken(file) {
                break;
            }
            main = loaded.main(w, store, reading, &m.name, files, m.language)?;
        }
        Ok(Some((file, main)))
    }
}

/// How the files of a request are read when nobody wants to hear about mistakes.
fn reading_of(request: &Request, typed: Option<Typed>) -> Reading {
    Reading {
        search: request.search.clone(),
        defines: request.defines.clone(),
        version: request.version,
        complete: request.complete,
        ignore_capabilities: request.ignore_capabilities,
        evaluate_both: request.evaluate_both,
        packing: request.packing,
        // The compiler says what may change. Here it only has to be found.
        experimental: true,
        dialect: request.dialect,
        shows_variables: false,
        only_tokens: false,
        tolerant: true,
        typed,
    }
}

fn spot(sources: &slag_base::Sources, span: Span) -> Option<Spot> {
    // Whoever reads the message can change the call of a macro, and not what came out of it.
    let span = sources.visible(span);
    let (a, b) = (sources.place(span.start)?, sources.place(span.end)?);
    let s = sources.get(a.source);
    (!s.is_library && !s.path.starts_with("-D")).then(|| Spot {
        path: s.path.clone(),
        start: a.offset,
        end: match a.source == b.source {
            true => b.offset.max(a.offset),
            false => a.offset,
        },
    })
}

fn report(sources: &slag_base::Sources, d: &Diag) -> Report {
    let main = d.token.unwrap_or(d.span());
    let labels = d.labels.iter().skip(1).map(|l| (l.span, &l.text));
    let notes = d.notes.iter().map(|n| (n.span, &n.message));
    let mut out = Report {
        severity: d.severity,
        code: text!("{}", d.code),
        text: d.message.clone(),
        at: spot(sources, main),
        related: List::new(),
        help: List::new(),
        fixes: List::new(),
    };
    // What the first label says is about the place of the message itself.
    if let Some(l) = d.labels.first().filter(|l| !l.text.is_empty()) {
        out.text = text!("{}: {}", out.text, l.text);
    }
    for (span, text) in labels.chain(notes) {
        match spot(sources, span) {
            Some(s) => out.related.push((s, text.clone())),
            // A remark without a place belongs to the message.
            None if !text.is_empty() => out.help.push(text.clone()),
            None => {}
        }
    }
    out.help.extend(d.help.iter().cloned());
    let fixes = d.fixes.iter();
    let fixes = fixes.map(|f| {
        let at = spot(sources, sources.editable(f.span)?)?;
        Some((at, f.replacement.clone()))
    });
    // Half of an edit would be worse than none.
    out.fixes = fixes.collect::<Option<List<_>>>().unwrap_or_default();
    out
}

impl View {
    /// Checks the parts that were asked for, and sorts what came out by place.
    fn check(&mut self, part: Part) {
        let Some(m) = self.main else {
            return;
        };
        let w = &mut self.world;
        w.checking = Some(m);
        // Every mistake is reported elsewhere, and none of them ends this.
        let _ = w.run(|w| w.check_declarations(m));
        let mut code = List::new();
        let mut before = None;
        for s in load::written(&self.world, m) {
            let Some((start, end)) = self.range_of(s) else {
                continue;
            };
            let w = &mut self.world;
            let mut own = List::new();
            let _ = w.run(|w| {
                own.clear();
                load::code_of(w, s, &mut own)
            });
            let touches = match part {
                Part::All => true,
                Part::Touching(from, to) => start <= to && from <= end,
            };
            if touches {
                code.append(&mut own);
            } else if let Part::Touching(from, _) = part
                && end < from
                && !own.is_empty()
            {
                before = Some(own);
            }
        }
        // A bracket that is missing can end a function too early.
        if code.is_empty() {
            code.extend(before.into_iter().flatten());
        }
        let mut known = self.world.syms.len();
        for s in code {
            let _ = self.world.run(|w| w.check_body(s).map(|_| ()));
        }
        // A body can declare variables that are kept between calls, whose values are code of their own.
        while known < self.world.syms.len() {
            let mut inside = load::written(&self.world, m);
            inside.retain(|s| s.index() >= known);
            known = self.world.syms.len();
            for s in inside {
                let _ = self.world.run(|w| {
                    let mut own = List::new();
                    load::code_of(w, s, &mut own)?;
                    own.iter().try_for_each(|&s| w.check_body(s).map(|_| ()))
                });
            }
        }
        self.world.checking = None;
        self.notes = self.world.notes.take().unwrap_or_default();
        self.collect(m);
    }
    /// The bytes of a declaration, if it stands in the file.
    fn range_of(&self, s: Sym) -> Option<(u32, u32)> {
        let span = self.world.decl(s).span;
        let start = self.offset(self.world.sources.visible(span).start)?;
        let end = self.offset(self.world.sources.visible(span).end);
        Some((start, end.unwrap_or(start)))
    }
    /// The byte of the file at a place, if that is where the place is.
    fn offset(&self, at: Loc) -> Option<u32> {
        let start = self.world.sources.start_of(self.file);
        let len = self.text().len() as u32;
        let offset = at.0.checked_sub(start.0)?;
        (!at.is_unknown() && offset <= len).then_some(offset)
    }
    /// The text of the file, with the word that was put in for the cursor.
    pub fn text(&self) -> &str {
        &self.world.sources.get(self.file).text
    }
    /// The text of any file that was read.
    pub fn text_of(&self, path: &str) -> Option<&str> {
        let id = self.loaded.source(path)?;
        Some(&self.world.sources.get(id).text)
    }
    /// The files that were read, first the main one.
    pub fn files(&self) -> List<Text> {
        self.loaded.files(&self.world.sources)
    }

    // What names mean.

    fn collect(&mut self, m: ModuleId) {
        for i in 0..self.notes.names.len() {
            let note = self.notes.names[i];
            self.add(note, true);
        }
        for i in 0..self.notes.calls.len() {
            let call = self.notes.calls[i].clone();
            let Callee::Any(all, best) = &call.what else {
                continue;
            };
            let choice = self.notes.choices.iter();
            // The checker can put a function of its own in place of the one that is written.
            let is_written = |s: Sym| all.iter().any(|u| u.sym == s);
            let mut choice = choice.rev().filter(|c| c.at == call.whole);
            let choice = choice.find(|c| is_written(c.used.sym));
            let used = choice.map_or(all[*best], |c| c.used);
            let is_function = match self.world.kind(used.sym) {
                Kind::Func => true,
                // A conversion can look like the call of a constructor. Between scalars the checker converts by itself, and the closest constructor would name a wrong type.
                Kind::Ctor => {
                    let is_call = choice.is_some()
                        || !call.is_converted && self.takes(used.sym, call.given.len());
                    is_call && !self.has_own_type(call.callee, used.sym)
                }
                _ => false,
            };
            if is_function {
                let what = Meant::Decl(used, all.len() - 1);
                let (at, cx) = (call.callee, call.cx);
                // An object that is called has a name of its own.
                let is_name = self
                    .offset(at.start)
                    .and_then(|o| self.names.get(&o))
                    .is_none_or(|n| matches!(n.what, Meant::Decl(..)));
                if is_name {
                    self.add(Note { at, cx, what }, true);
                }
            }
        }
        for s in load::written(&self.world, m) {
            self.add_own(s);
        }
    }
    /// Whether the program declares the type at a place itself, and the library its constructor. What the program says about it is more useful.
    fn has_own_type(&self, at: Span, ctor: Sym) -> bool {
        let is_library = |s: Sym| self.world.has(s, slag_sema::world::flag::LIBRARY);
        let note = self.offset(at.start).and_then(|o| self.names.get(&o));
        let is_own = note.is_some_and(|n| match n.what {
            Meant::Decl(u, _) => !is_library(u.sym),
            _ => false,
        });
        is_own && is_library(ctor)
    }
    fn takes(&mut self, s: Sym, count: usize) -> bool {
        let w = &mut self.world;
        let sig = w.run(|w| w.sig(s));
        sig.is_ok_and(|s| w.sig_table[s].params.len() == count)
    }
    fn add(&mut self, note: Note, replaces: bool) {
        // What a macro makes has no place of its own in the file.
        let is_plain = self.world.sources.find(note.at.start) == Some(self.file);
        if let Some(at) = self.offset(note.at.start)
            && is_plain
            && (replaces || !self.names.contains_key(&at))
        {
            self.names.insert(at, note);
        }
    }
    /// Adds the names that a declaration gives to itself and to its parameters.
    fn add_own(&mut self, s: Sym) {
        let w = &mut self.world;
        let Ok(cx) = w.run(|w| w.generics(s)) else {
            return;
        };
        let g = w.generics_table[cx].clone();
        let at = w.syms[s].span;
        let named = !matches!(
            w.kind(s),
            Kind::Module | Kind::Base | Kind::Constraint | Kind::Other | Kind::Extension
        ) && !w.kind(s).is_accessor();
        let own = Used {
            sym: s,
            args: w.terms.identity(g.outer),
            proof: None,
        };
        let what = Meant::Decl(own, 0);
        let mut found = List::new();
        if named {
            found.push(Note { at, cx, what });
        }
        let first = g.outer..g.outer + g.own;
        for (i, p) in first.zip(g.params.iter().skip(g.outer as usize)) {
            let what = Meant::Param(i);
            found.push(Note {
                at: p.span,
                cx,
                what,
            });
        }
        let kind = w.kind(s);
        if matches!(kind, Kind::Func | Kind::Ctor | Kind::Subscript)
            && let Ok(sig) = w.run(|w| w.sig(s))
        {
            let ast = w.ast_of(s);
            for p in w.sig_table[sig].params.iter() {
                let is_const = |d| ast.has(d, Word::Const);
                let what = Meant::Variable(Variable {
                    name: p.name,
                    ty: p.ty,
                    pass: Some(p.pass),
                    is_fixed: p.decl.is_some_and(is_const),
                    value: None,
                    at: p.span,
                });
                found.push(Note {
                    at: p.span,
                    cx,
                    what,
                });
            }
        }
        for n in found {
            if !n.at.is_unknown() {
                self.add(n, false);
            }
        }
    }
    /// The word at a place, or right before it.
    fn word_at(&self, at: u32) -> Option<(u32, u32)> {
        let text = self.text();
        let at = at as usize;
        let is_word = |c: char| c.is_alphanumeric() || c == '_';
        let (before, after) = (text.get(..at)?, text.get(at..)?);
        let start = before.trim_end_matches(is_word).len();
        let end = text.len() - after.trim_start_matches(is_word).len();
        (start < end).then_some((start as u32, end as u32))
    }
    /// What an editor shows when somebody points at a place, with the range of the word there.
    pub fn hover(&mut self, at: u32) -> Option<(u32, u32, About)> {
        if let Some((start, end, module)) = self.import_at(at) {
            let mut about = About {
                code: text!("module {}", path::stem(&module.path)),
                ..About::default()
            };
            about.declared = Some(module);
            return Some((start, end, about));
        }
        let (start, end) = self.word_at(at)?;
        if let Some(note) = self.names.get(&start).copied() {
            let about = self.about(&note);
            return about.map(|a| (start, end, a));
        }
        let first = self
            .world
            .sources
            .start_of(self.file)
            .offset(start as usize);
        // The words of a comment mean nothing.
        if !self.tokens.as_slice().iter().any(|t| t.loc == first) {
            return None;
        }
        let about = match self.macro_at(start, end) {
            Some((code, declared)) => About {
                code,
                declared,
                ..About::default()
            },
            None => {
                let (before, rest) = self.text().split_at(start as usize);
                vocabulary::about(before, &rest[..(end - start) as usize])?
            }
        };
        Some((start, end, about))
    }
    /// Where what stands at a place is declared.
    pub fn definition(&mut self, at: u32) -> Option<Spot> {
        if let Some((_, _, file)) = self.import_at(at).or_else(|| self.include_at(at)) {
            return Some(file);
        }
        let (start, end) = self.word_at(at)?;
        match self.names.get(&start).copied() {
            Some(note) => self.declared(&note),
            None => self.macro_at(start, end)?.1,
        }
    }
    /// The declaration of the name at a place, and whether other files can use the name too.
    ///
    /// `None` for what the program does not declare.
    pub fn declaration(&self, at: u32) -> Option<(Spot, bool)> {
        let (start, _) = self.word_at(at)?;
        let note = self.names.get(&start)?;
        let is_shared = matches!(note.what, Meant::Decl(..) | Meant::Alias(..));
        Some((self.declared(note)?, is_shared))
    }
    /// All places in the file that mean what is declared at a spot, the declaration included.
    pub fn uses(&mut self, of: &Spot) -> List<Spot> {
        let mut out = List::new();
        let path = self.world.sources.get(self.file).path.clone();
        let all: List<(u32, Note)> = self.names.iter().map(|(&at, &n)| (at, n)).collect();
        for (at, note) in all {
            if self.declared(&note).as_ref() == Some(of)
                && let Some((start, end)) = self.word_at(at)
            {
                let path = path.clone();
                out.push(Spot { path, start, end });
            }
        }
        out.sort_by_key(|s| s.start);
        out
    }
    /// Where the name in a note was declared, unless the library has it.
    fn declared(&self, note: &Note) -> Option<Spot> {
        let w = &self.world;
        let span = match note.what {
            // The name of a constructor is a word of the language, which stands where it is declared.
            Meant::Decl(u, _) => w.syms[u.sym].span,
            Meant::Variable(v) => v.at,
            Meant::Param(i) => w.generics_table[note.cx].params.get(i as usize)?.span,
            Meant::Alias(_, at) => at,
            Meant::Part { .. } | Meant::This(_) => return None,
        };
        spot(&w.sources, span)
    }
    fn about(&mut self, note: &Note) -> Option<About> {
        let mut out = About {
            declared: self.declared(note),
            ..About::default()
        };
        let cx = note.cx;
        // The parameters of a function have no owner, and neither have those of a generic.
        out.is_declaration = match note.what {
            Meant::Variable(v) => v.pass.is_some(),
            Meant::Param(_) | Meant::Alias(..) => true,
            _ => false,
        };
        let w = &mut self.world;
        let word = text!("{}", w.sources.text(note.at));
        out.code = match note.what {
            Meant::Decl(u, others) => {
                out.others = others;
                return self.about_decl(cx, &u, Brackets::Round, out).map(|a| a.1);
            }
            Meant::Variable(v) => {
                let is_let = self.notes.lets.contains(&v.at.start);
                w.heading_of_variable(cx, &v, is_let)
            }
            Meant::Param(i) => w.heading_of_param(cx, i),
            Meant::Alias(t, _) => text!("typealias {word} = {}", w.show_full(cx, t)),
            Meant::Part { of, ty } => {
                let (of, ty) = (w.show_full(cx, of), w.show_full(cx, ty));
                text!("{ty} {of}.{word}")
            }
            Meant::This(t) => text!("{} this", w.show_full(cx, t)),
        };
        Some(out)
    }
    /// Fills in what is known about a declaration. The first result has the places of its parameters.
    fn about_decl(
        &mut self,
        cx: slag_sema::GenericsId,
        u: &Used,
        brackets: Brackets,
        mut out: About,
    ) -> Option<(List<(u32, u32)>, About)> {
        let w = &mut self.world;
        let s = u.sym;
        let heading = w.run(|w| w.heading(cx, u, brackets)).ok()?;
        out.code = heading.text;
        out.remark = Text::from(w.run(|w| w.derivatives_of(s)).unwrap_or_default());
        if w.is_library(s) {
            out.library = Some(w.library_path(s));
            return Some((heading.params, out));
        }
        out.is_declaration = true;
        out.declared = spot(&w.sources, w.syms[s].span);
        let span = w.sources.visible(w.decl(s).span);
        if let (Some(a), Some(b)) = (w.sources.place(span.start), w.sources.place(span.end))
            && a.source == b.source
        {
            let is_short = matches!(
                w.kind(s),
                Kind::Case | Kind::Field | Kind::Bits | Kind::Global
            );
            let text = &w.sources.get(a.source).text;
            out.docs = comments::about(text, a.offset as usize, b.offset as usize, is_short);
        }
        Some((heading.params, out))
    }

    // Names that the checker does not see.

    /// The last macro with this name that is defined before its use, as text and with its place.
    fn macro_at(&self, start: u32, end: u32) -> Option<(Text, Option<Spot>)> {
        let word = self.text().get(start as usize..end as usize)?;
        let (sources, macros) = (&self.world.sources, self.loaded.macros.get(&self.file)?);
        let at = sources.start_of(self.file).offset(start as usize);
        let mut found = None;
        for d in macros.iter(sources).filter(|d| d.name == word) {
            // Files that are included get their places after the file itself.
            let is_later =
                d.at.is_some_and(|d| d.start > at && sources.find(d.start) == Some(self.file));
            if found.is_none() || !is_later {
                found = Some(d);
            }
        }
        let d = found?;
        let code = text!("#define {word}{}\n", d.text(&self.world.names));
        Some((code, d.at.and_then(|at| spot(sources, at))))
    }
    /// The name of a module in an `import` or `__include` at a place, and the start of its first file.
    fn import_at(&self, at: u32) -> Option<(u32, u32, Spot)> {
        let unit = self
            .world
            .units
            .iter()
            .filter(|(_, u)| Some(u.module) == self.main);
        for (_, u) in unit {
            for (_, d) in u.ast.decls.iter() {
                let is_file = matches!(
                    d.kind,
                    DeclKind::Import | DeclKind::Include | DeclKind::Implementing
                );
                let start = self.offset(d.name_span.start);
                let (Some(start), Some(end)) = (start, self.offset(d.name_span.end)) else {
                    continue;
                };
                if !is_file || !(start..=end).contains(&at) {
                    continue;
                }
                let name = self.world.name(d.name).replace('_', "-");
                let sources = &self.world.sources;
                let files = self.loaded.imported(self.file).iter();
                let fits = |f: &SourceId| {
                    let path = &sources.get(*f).path;
                    let path = path.strip_suffix(".md").unwrap_or(path);
                    let path = path.strip_suffix(".slang").unwrap_or(path);
                    let name = name.strip_suffix(".slang").unwrap_or(&name);
                    let path = path.replace('_', "-");
                    path == name || path.ends_with(&*text!("/{name}"))
                };
                let found = files.copied().find(fits)?;
                return Some((start, end, self.first_of(found)));
            }
        }
        None
    }
    fn first_of(&self, file: SourceId) -> Spot {
        Spot {
            path: self.world.sources.get(file).path.clone(),
            start: 0,
            end: 0,
        }
    }
    /// The file that an `#include` on the line of a place means.
    fn include_at(&self, at: u32) -> Option<(u32, u32, Spot)> {
        let text = self.text();
        let at = at as usize;
        let start = text.get(..at)?.rfind('\n').map_or(0, |n| n + 1);
        let line = text[start..].lines().next()?;
        let rest = line.trim_start().strip_prefix('#')?;
        let rest = rest.trim_start().strip_prefix("include")?;
        let name = rest.trim_start().strip_prefix(['"', '<'])?;
        let name = path::normal(name.split(['"', '>']).next()?);
        let files = self.loaded.included(self.file).iter().copied();
        let found = files.into_iter().find(|&f| {
            let path = &self.world.sources.get(f).path;
            *path == name || path.ends_with(&*text!("/{name}"))
        })?;
        Some((
            start as u32,
            (start + line.len()) as u32,
            self.first_of(found),
        ))
    }
}
