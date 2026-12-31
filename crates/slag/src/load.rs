//! The sources that the host has given, and the modules that are made of them.

use crate::path;
use crate::{Language, Missing, Need};
use slag_base::source::Content;
use slag_base::{
    Diag, Diags, Holder, Id, List, Map, Name, Set, Shared, SourceId, Span, Stop, Text, bytes_in,
    text,
};
use slag_ir::{Body, Generic, Sym, Term};
use slag_sema::{File, Kind, Made, ModuleId, World, flag};
use slag_syntax::ahead::{Wanted, wanted};
use slag_syntax::macros::{Given as GivenMacros, Macros};
use slag_syntax::{DeclKind, Options, Reader, Word};

/// How many modules may import each other in a row. Every level takes stack.
const MAX_IMPORTS: usize = 200;

/// What the host has said about a path.
#[derive(Clone, Debug)]
enum Given {
    Absent,
    Source {
        content: Shared<Text>,
        identity: Text,
    },
}

/// Everything that the host has said about files.
#[derive(Clone, Default, Debug)]
pub(crate) struct Store {
    /// By normal path. The number grows with every change, so that work that used an older answer can be recognized.
    files: Map<Text, (u32, Given)>,
    changes: u32,
}

impl Store {
    pub(crate) fn bytes(&self) -> usize {
        let Store { files, changes: _ } = self;
        let paths = files.keys().map(Text::bytes);
        let given = files.values().map(|(_, g)| match g {
            Given::Source { content, identity } => content.bytes(Text::bytes) + identity.bytes(),
            Given::Absent => 0,
        });
        files.bytes() + paths.chain(given).sum::<usize>()
    }
    fn give(&mut self, path: &str, given: Given) {
        self.changes += 1;
        self.files.insert(path::normal(path), (self.changes, given));
    }
    pub(crate) fn provide(&mut self, path: &str, identity: &str, content: &str) {
        if let Some((
            _,
            Given::Source {
                content: old,
                identity: i,
            },
        )) = self.files.get(path::normal(path).as_str())
            && old.as_str() == content
            && i.as_str() == identity
        {
            return;
        }
        self.give(
            path,
            Given::Source {
                content: Shared::new(Text::from(content)),
                identity: Text::from(identity),
            },
        );
    }
    pub(crate) fn provide_absent(&mut self, path: &str) {
        if !matches!(
            self.files.get(path::normal(path).as_str()),
            Some((_, Given::Absent))
        ) {
            self.give(path, Given::Absent);
        }
    }
    /// Forgets the files, but not how many changes there were. What was read before is then outdated.
    pub(crate) fn forget(&mut self) {
        self.files = Map::new();
    }
    #[cfg(feature = "editor")]
    pub(crate) fn content(&self, path: &str) -> Option<&str> {
        match self.files.get(path::normal(path).as_str()) {
            Some((_, Given::Source { content, .. })) => Some(content),
            _ => None,
        }
    }
    fn change_of(&self, path: &str) -> u32 {
        self.files.get(path).map_or(0, |f| f.0)
    }
}

/// How sources are looked for and read. Everything that was read depends on it.
#[derive(Clone, PartialEq, Debug, Default)]
pub(crate) struct Reading {
    pub search: List<Text>,
    pub defines: List<(Text, Text)>,
    /// The language version for sources that do not name one.
    pub version: u32,
    /// The host has given everything that there is.
    pub complete: bool,
    pub ignore_capabilities: bool,
    pub evaluate_both: bool,
    pub packing: slag_sema::Packing,
    pub experimental: bool,
    pub dialect: slag_syntax::Dialect,
    /// Some output describes the variables of the program, so its functions keep all of them.
    pub shows_variables: bool,
    /// Only the tokens are wanted, so nothing is parsed or imported.
    pub only_tokens: bool,
    /// Goes on with what is there when a file is missing or has mistakes. Only an editor wants that.
    pub tolerant: bool,
    /// Replaces the word that the cursor of an editor touches in a file.
    pub typed: Option<Typed>,
}

/// A word that stands in a file while it is read, but not in what the host has given.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Typed {
    pub path: Text,
    /// What it replaces, in bytes.
    pub start: usize,
    pub end: usize,
    pub word: Text,
}

/// Looks for files among those that the host has given.
struct Finder<'a> {
    store: &'a Store,
    reading: &'a Reading,
    found: &'a mut Found,
}

/// What came out of looking for files.
#[derive(Default)]
struct Found {
    ids: Map<Text, SourceId>,
    /// The same number means the same file.
    identities: Map<SourceId, u64>,
    numbers: Map<Text, u64>,
    /// The answers of the host that were used, each with its number in the store.
    used: Map<Text, u32>,
    /// What came out for the names that the files of each folder have: first those of files, then those of modules.
    ///
    /// They are asked for again with every call, and each question has to try all folders.
    answers: Map<Text, [Map<Text, Option<SourceId>>; 2]>,
    missing: List<Missing>,
    /// The files that only [`Finder::guess`] has looked into since the host was asked last.
    guessed: Set<Text>,
    /// The files that each file includes, in the order of its text.
    includes: Map<SourceId, List<SourceId>>,
    /// The files that each file imports, or adds to its module.
    imports: Map<SourceId, List<SourceId>>,
}

/// What the texts hold that are keys of a table.
fn keys<'a>(all: impl Iterator<Item = &'a Text>) -> usize {
    all.map(Text::bytes).sum()
}

impl Found {
    fn bytes(&self) -> usize {
        let Found {
            ids,
            identities,
            numbers,
            used,
            answers,
            missing,
            guessed,
            includes,
            imports,
        } = self;
        let by_folder = answers.iter().map(|(folder, a)| {
            let names = a.iter().map(|m| m.bytes() + keys(m.keys()));
            folder.bytes() + names.sum::<usize>()
        });
        let asked = missing.iter().map(|m| {
            let texts = keys([&m.written, &m.from].into_iter().chain(m.candidates.iter()));
            m.candidates.bytes() + texts
        });
        let tables = [
            ids.bytes() + keys(ids.keys()),
            identities.bytes(),
            numbers.bytes() + keys(numbers.keys()),
            used.bytes() + keys(used.keys()),
            answers.bytes(),
            missing.bytes(),
            guessed.bytes() + keys(guessed.iter()),
            includes.bytes() + bytes_in(includes.values()),
            imports.bytes() + bytes_in(imports.values()),
        ];
        tables.into_iter().chain(by_folder).chain(asked).sum()
    }
    /// All files of the program: first a file, then what it includes, then what it imports.
    ///
    /// The order in which the host gave them must not show, so the order of reading would not do.
    fn in_order(&self, main: &[SourceId]) -> Map<SourceId, u32> {
        let mut out: Map<SourceId, u32> = Map::new();
        let mut open: List<SourceId> = main.iter().rev().copied().collect();
        while let Some(f) = open.pop() {
            if out.contains_key(&f) {
                continue;
            }
            out.insert(f, out.len() as u32);
            for edges in [&self.imports, &self.includes] {
                if let Some(l) = edges.get(&f) {
                    open.extend(l.iter().rev().copied());
                }
            }
        }
        out
    }
}

/// The names that a file can have, the best one first.
fn names_of(written: &str, need: Need) -> List<Text> {
    let is_file = matches!(need, Need::Main | Need::Include);
    if is_file || written.ends_with(".slang") || path::is_markdown(written) {
        return List::from([Text::from(written)]);
    }
    let mut names = List::new();
    for end in [".slang", ".slang.md"] {
        names.push(text!("{written}{end}"));
        if written.contains('_') {
            names.push(Text::from(&*text!("{written}{end}").replace('_', "-")));
        }
    }
    names
}

/// The paths of files with these names, seen from the file `from` and then from the folders to search.
fn places<'a>(
    names: &'a [Text],
    from: &'a str,
    reading: &'a Reading,
) -> impl Iterator<Item = Text> {
    names.iter().flat_map(move |name| {
        let folders: &[Text] = match path::is_absolute(name) {
            true => &[],
            false => &reading.search,
        };
        let folders = folders.iter().map(|f| f.as_str());
        let mut all = core::iter::once(path::folder(from)).chain(folders);
        core::iter::from_fn(move || Some(path::join(all.next()?, name)))
    })
}

/// The place of the answers for such names among those of a folder.
fn of_module(need: Need) -> usize {
    matches!(need, Need::Import | Need::Part) as usize
}

impl Finder<'_> {
    /// What came out for a name before.
    fn answer(&self, written: &str, from: &str, need: Need) -> Option<Option<SourceId>> {
        let answers = self.found.answers.get(path::folder(from))?;
        answers[of_module(need)].get(written).copied()
    }
    /// The first file with a name that a file asks for.
    fn find(
        &mut self,
        written: &str,
        from: &str,
        need: Need,
        sources: &mut slag_base::Sources,
    ) -> Result<Option<SourceId>, Stop> {
        if let Some(known) = self.answer(written, from, need) {
            return Ok(known);
        }
        let mut found = None;
        let mut unknown = List::new();
        for p in places(&names_of(written, need), from, self.reading) {
            match self.store.files.get(p.as_str()) {
                Some((change, Given::Source { content, identity })) => {
                    if unknown.is_empty() {
                        self.found.used.insert(p.clone(), *change);
                        found = Some(self.source(p, content, identity, sources));
                    } else if !unknown.contains(&p) {
                        // It is only needed when the ones before it do not exist, which the host has to say first.
                        unknown.push(p);
                    }
                    break;
                }
                Some((change, Given::Absent)) => _ = self.found.used.insert(p, *change),
                // It may be given later, for another request.
                None if self.reading.complete => _ = self.found.used.insert(p, 0),
                None => {
                    if !unknown.contains(&p) {
                        unknown.push(p);
                    }
                }
            }
        }
        if unknown.is_empty() {
            let answers = &mut self.found.answers;
            let folder = Text::from(path::folder(from));
            let answers = answers.get_or_insert_with(folder, Default::default);
            answers[of_module(need)].insert(Text::from(written), found);
            return Ok(found);
        }
        let m = Missing {
            written: Text::from(written),
            from: Text::from(from),
            need,
            candidates: unknown,
            is_guess: false,
        };
        let missing = &mut self.found.missing;
        missing.retain(|x| !x.is_guess || x.candidates != m.candidates);
        if !missing.contains(&m) {
            missing.push(m);
        }
        Err(Stop::NeedSource)
    }
    /// Takes over a file of the host.
    fn source(
        &mut self,
        path: Text,
        content: &Shared<Text>,
        identity: &Text,
        sources: &mut slag_base::Sources,
    ) -> SourceId {
        if let Some(&id) = self.found.ids.get(path.as_str()) {
            return id;
        }
        let content = match path::is_markdown(&path) {
            true => Content::Own(slag_syntax::markdown::code_of(content)),
            false => Content::Shared(content.clone()),
        };
        let content = match &self.reading.typed {
            Some(t) if t.path == path => Content::Own(typed(&content, t)),
            _ => content,
        };
        let id = sources.add_file(&path, content);
        let identity = match identity.as_str() {
            "" => path.clone(),
            i => text!("\0{i}"),
        };
        let next = self.found.numbers.len() as u64;
        let number = *self.found.numbers.get_or_insert_with(identity, || next);
        self.found.identities.insert(id, number);
        self.found.ids.insert(path, id);
        id
    }
    /// Asks for the files that a text names behind the place at which a missing file has stopped the reading, and for those that these name in turn.
    ///
    /// What is in the missing file decides whether they are needed.
    /// But a host that has to wait for every file would wait once for each of them if it did not hear of them now.
    fn guess(&mut self, from: &str, text: &str) {
        let mut open: List<(Text, Text)> = List::from([(Text::from(from), Text::from(text))]);
        while let Some((from, text)) = open.pop() {
            for w in wanted(&text) {
                let (written, need) = match w {
                    Wanted::Include(path) => (path, Need::Include),
                    // Only the tokens of this file are wanted, or the library has the module.
                    Wanted::Import(_) | Wanted::Part(_) if self.reading.only_tokens => continue,
                    Wanted::Import(name) if matches!(name.as_str(), GLSL | CORE) => continue,
                    Wanted::Import(name) => (name, Need::Import),
                    Wanted::Part(name) => (name, Need::Part),
                };
                // Whoever has asked for the file reads it too.
                if self.answer(&written, &from, need).is_some() {
                    continue;
                }
                let mut unknown = List::new();
                for p in places(&names_of(&written, need), &from, self.reading) {
                    match self.store.files.get(p.as_str()) {
                        Some((_, Given::Source { content, .. })) => {
                            if !unknown.is_empty() {
                                unknown.push(p);
                            } else if !self.found.ids.contains_key(p.as_str())
                                && self.found.guessed.insert(p.clone())
                            {
                                open.push((p, Text::clone(content)));
                            }
                            break;
                        }
                        Some((_, Given::Absent)) => {}
                        None => unknown.push(p),
                    }
                }
                let mut asked = self.found.missing.iter();
                if !unknown.is_empty() && !asked.any(|m| m.candidates == unknown) {
                    self.found.missing.push(Missing {
                        written,
                        from: from.clone(),
                        need,
                        candidates: unknown,
                        is_guess: true,
                    });
                }
            }
        }
    }
}

/// What says in which language a file is, before a line in it does.
#[derive(Clone, Copy)]
enum Asked {
    Name,
    Options(Language),
    /// The first file of the module that the file is a part of. A line in that one may have chosen the language.
    Module(Language, Option<Span>),
}

/// A line in a file chooses another language than the one that was expected.
fn another_language(own: &slag_syntax::Language, expected: Language, asked: Asked) -> Diag {
    let written = if own.glsl { "GLSL" } else { "Slang" };
    let expected = match expected {
        Language::Slang => "Slang",
        Language::Hlsl => "HLSL",
        Language::Glsl => "GLSL",
    };
    let begin = text!("this line makes the file one of {written}, although");
    match asked {
        Asked::Name => {
            let what = text!("{begin} its name is that of a file of {expected}");
            Diag::warning(120, own.span, what)
                .help("rename the file, or say with '-lang' what it contains")
        }
        Asked::Options(_) => {
            let what = text!("{begin} the options ask for {expected}");
            Diag::warning(120, own.span, what).help(text!("ask for {written}, or remove the line"))
        }
        Asked::Module(_, chosen) => {
            let what = text!("{begin} it is a part of a module in {expected}");
            let help = "remove the line, or import the file as a module of its own";
            match chosen {
                Some(at) => Diag::error(121, own.span, what).note_code(
                    121,
                    at,
                    "the language of the module was chosen here",
                ),
                None => Diag::error(123, own.span, what),
            }
            .help(help)
        }
    }
}

fn typed(content: &str, t: &Typed) -> Text {
    let (before, after) = (content.get(..t.start), content.get(t.end..));
    let mut out = Text::from(before.unwrap_or(content));
    out.push_str(&t.word);
    out.push_str(after.unwrap_or_default());
    out
}

impl slag_syntax::Files for Finder<'_> {
    fn include(
        &mut self,
        path: &str,
        _quoted: bool,
        from: SourceId,
        cx: &mut slag_syntax::Context,
    ) -> Result<Option<SourceId>, Stop> {
        let file = cx.sources.get(from).path.clone();
        let r = self.find(path, &file, Need::Include, cx.sources);
        if let Ok(Some(id)) = r {
            self.found
                .includes
                .get_or_insert_with(from, List::new)
                .push(id);
        }
        r
    }
    fn identity(&self, source: SourceId) -> u64 {
        self.found
            .identities
            .get(&source)
            .copied()
            .unwrap_or(u64::MAX - source.0 as u64)
    }
}

/// What went into the tokens of a file, besides its own text.
pub(crate) struct Inputs {
    /// What each `#include` led to: the file with the line, and the one that it names.
    pub includes: List<(SourceId, SourceId)>,
    /// The macros of the host and of the language whose values it has seen.
    pub defined: List<(Name, Text)>,
    /// It uses `__FILE__`, so the paths of its files are a part of it.
    pub knows_paths: bool,
}

impl Inputs {
    fn bytes(&self) -> usize {
        let Inputs {
            includes,
            defined,
            knows_paths: _,
        } = self;
        let values = defined.iter().map(|(_, v)| v.bytes());
        includes.bytes() + defined.bytes() + values.sum::<usize>()
    }
}

/// The modules of a request and everything that they import.
#[derive(Default)]
pub(crate) struct Modules {
    found: Found,
    /// Files that have been read and do not belong to a module yet.
    read: Map<SourceId, Option<File>>,
    /// Files that are read up to a place where another one is missing.
    waiting: Map<SourceId, Option<Reader>>,
    inputs: Map<SourceId, Inputs>,
    /// The macros that files in a language start with, and whether they have mistakes.
    given: List<(Language, Shared<GivenMacros>, bool)>,
    /// In which language each file was read, and the line in it that chose that.
    languages: Map<SourceId, (Language, Option<Span>)>,
    /// Files with mistakes that leave open what is declared in them. What they import is not needed before these are gone.
    broken: Set<SourceId>,
    /// By the identity of the first file.
    done: Map<u64, ModuleId>,
    /// The files of each module, in the order in which it has them.
    files: Map<ModuleId, List<SourceId>>,
    /// In an order in which every module comes after those that it imports. Empty until all of them are there.
    pub order: List<ModuleId>,
    /// A file is missing or broken. Nothing after it makes sense.
    pub failed: bool,
    /// A module of the request lacks something that it imports. Its own declarations are known.
    pub lacks_import: bool,
    /// Where each import stands, by the importing and the imported module.
    pub import_spans: Map<(ModuleId, ModuleId), Span>,
    /// What `#pragma warning` says in each file that was read on its own.
    warnings: List<(SourceId, slag_syntax::warnings::Warnings)>,
    /// The files that the request names.
    pub main: List<SourceId>,
    /// The tokens of the files, when somebody only wants these.
    pub spelled: Map<SourceId, Text>,
    /// What each file defines, when somebody asks about the sources themselves.
    pub macros: Map<SourceId, Shared<Macros>>,
}

impl Modules {
    /// The bytes of what has been read and is not in the world yet, and of what is known about files.
    pub(crate) fn bytes(&self) -> usize {
        let Modules {
            found,
            read,
            waiting,
            inputs,
            given,
            languages,
            broken,
            done,
            files,
            order,
            failed: _,
            lacks_import: _,
            import_spans,
            warnings,
            main,
            spelled,
            macros,
        } = self;
        let units = read.values().flatten().map(File::bytes);
        let readers = waiting.values().flatten().map(Reader::bytes);
        let tables = [
            found.bytes(),
            read.bytes() + units.sum::<usize>(),
            waiting.bytes() + readers.sum::<usize>(),
            inputs.bytes() + inputs.values().map(Inputs::bytes).sum::<usize>(),
            given.bytes()
                + given
                    .iter()
                    .map(|g| g.1.bytes(GivenMacros::bytes))
                    .sum::<usize>(),
            languages.bytes(),
            broken.bytes(),
            done.bytes(),
            files.bytes() + bytes_in(files.values()),
            order.bytes(),
            import_spans.bytes(),
            warnings.bytes() + warnings.iter().map(|w| w.1.bytes()).sum::<usize>(),
            main.bytes(),
            spelled.bytes() + spelled.values().map(Text::bytes).sum::<usize>(),
            macros.bytes()
                + macros
                    .values()
                    .map(|m| m.bytes(Macros::bytes))
                    .sum::<usize>(),
        ];
        tables.into_iter().sum()
    }
    /// What went into the tokens of a file that has been read.
    pub(crate) fn inputs_of(&self, file: SourceId) -> &Inputs {
        &self.inputs[&file]
    }
    /// The files of a module, without those that they include.
    pub(crate) fn files_of(&self, m: ModuleId) -> &[SourceId] {
        self.files.get(&m).map_or(&[], |l| l)
    }
    /// Files with the same number are the same file, also when their paths are not.
    pub(crate) fn identity_of(&self, file: SourceId) -> Option<u64> {
        self.found.identities.get(&file).copied()
    }
    /// Tells apart what the host has given for a path at different times.
    pub(crate) fn change_of(&self, path: &str) -> u32 {
        self.found.used.get(path).copied().unwrap_or(0)
    }
    /// Whether the host has changed something since it was read.
    pub(crate) fn is_outdated(&self, store: &Store) -> bool {
        self.found
            .used
            .iter()
            .any(|(path, &change)| store.change_of(path) != change)
    }
    /// What the host has to look for: first what is needed, then the guesses.
    pub(crate) fn take_missing(&mut self) -> List<Missing> {
        self.found.guessed = Set::new();
        let mut missing = core::mem::take(&mut self.found.missing);
        missing.sort_by_key(|m| m.is_guess);
        missing
    }
    /// The files that were read, first those of the request, each followed by what it includes and imports.
    pub(crate) fn files(&self, sources: &slag_base::Sources) -> List<Text> {
        let order = self.found.in_order(&self.main);
        let mut files: List<(u32, SourceId)> = order.iter().map(|(&f, &n)| (n, f)).collect();
        files.sort_by_key(|(n, _)| *n);
        files
            .iter()
            .map(|&(_, f)| sources.get(f).path.clone())
            .collect()
    }
    /// The files that were read, each below the one that includes it, with their depth.
    pub(crate) fn reads(&self, sources: &slag_base::Sources) -> List<(Text, u32)> {
        let order = self.found.in_order(&self.main);
        let included = |f: &SourceId| {
            let mut all = self.found.includes.values();
            all.any(|l| l.contains(f))
        };
        let mut roots = self.main.clone();
        let mut others: List<(u32, SourceId)> = order.iter().map(|(&f, &n)| (n, f)).collect();
        others.sort_by_key(|(n, _)| *n);
        let others = others.iter().map(|&(_, f)| f);
        roots.extend(others.filter(|f| !self.main.contains(f) && !included(f)));
        let mut out = List::new();
        let mut open: List<(SourceId, u32)> = roots.iter().rev().map(|&f| (f, 0)).collect();
        let mut seen: List<SourceId> = List::new();
        while let Some((f, depth)) = open.pop() {
            out.push((sources.get(f).path.clone(), depth));
            // What a file includes is listed once, because files that include each other would go on forever.
            if seen.contains(&f) {
                continue;
            }
            seen.push(f);
            let inside = self.found.includes.get(&f).map_or(&[][..], |l| l);
            open.extend(inside.iter().rev().map(|&i| (i, depth + 1)));
        }
        out
    }
    /// The messages as the host gets them: in the order of the files, and without the warnings that the source turns off.
    pub(crate) fn shown(&self, messages: Diags, sources: &slag_base::Sources) -> Diags {
        let order = self.found.in_order(&self.main);
        let rank = |s| order.get(&s).copied().unwrap_or(u32::MAX - 1);
        self.allowed(messages.sorted(sources, rank), sources)
    }
    /// The messages without the warnings that the source turns off.
    pub(crate) fn allowed(&self, mut messages: Diags, sources: &slag_base::Sources) -> Diags {
        for (_, w) in self.warnings.iter() {
            messages = w.filter(messages, sources);
        }
        messages
    }

    /// Reads the files of a module that the request names, and nothing that they import.
    pub(crate) fn read(
        &mut self,
        w: &mut World,
        store: &Store,
        reading: &Reading,
        files: &[Text],
        language: Option<Language>,
    ) -> Result<List<SourceId>, Stop> {
        let mut ids: List<SourceId> = List::new();
        let mut stop = None;
        let mut l = Loader {
            w,
            store,
            reading,
            m: self,
            open: List::new(),
        };
        for f in files {
            let (mut finder, sources) = l.finder();
            let id = match finder.find(f, "", Need::Main, sources) {
                Ok(Some(id)) => id,
                Ok(None) => {
                    let what = text!("the file '{f}' does not exist");
                    l.w.diags.push(Diag::error(1, Span::NONE, what));
                    l.m.failed = true;
                    continue;
                }
                Err(s) => {
                    stop = Some(s);
                    continue;
                }
            };
            if stop.is_some() {
                // The warnings that are off at the end of a file stay off in the next one, so that one has to wait.
                l.guess(id);
                continue;
            }
            let before = ids.last().copied();
            ids.push(id);
            match l.read(id, language.map_or(Asked::Name, Asked::Options), before) {
                Err(Stop::NeedSource) => stop = Some(Stop::NeedSource),
                r => r?,
            }
            l.m.failed |= l.m.broken.contains(&id);
        }
        stop.map_or(Ok(ids), Err)
    }
    /// Remembers the files that the request names, as far as they are there.
    ///
    /// Some come later than others, and the order of the request has to stay.
    pub(crate) fn name_main<'a>(&mut self, files: impl Iterator<Item = &'a Text>) {
        self.main = List::new();
        let Some(known) = self.found.answers.get("") else {
            return;
        };
        for f in files {
            if let Some(&Some(id)) = known[of_module(Need::Main)].get(f.as_str())
                && !self.main.contains(&id)
            {
                self.main.push(id);
            }
        }
    }
    /// Says in which order the modules are checked. The first one with mistakes ends that, so the order in which they came must not show.
    pub(crate) fn arrange(&mut self, w: &World, main: &[ModuleId]) {
        self.order = List::new();
        let mut open: List<(ModuleId, usize)> = main.iter().rev().map(|&m| (m, 0)).collect();
        while let Some((m, at)) = open.pop() {
            if self.order.contains(&m) || w.modules[m].library {
                continue;
            }
            match w.modules[m].imports.get(at) {
                Some(&next) => {
                    open.push((m, at + 1));
                    open.push((next, 0));
                }
                None => self.order.push(m),
            }
        }
    }
    /// Loads a module that the request names, made of all these files.
    pub(crate) fn main(
        &mut self,
        w: &mut World,
        store: &Store,
        reading: &Reading,
        name: &str,
        files: List<SourceId>,
        language: Option<Language>,
    ) -> Result<Option<ModuleId>, Stop> {
        let Some(&first) = files.first() else {
            return Ok(None);
        };
        let name = match name {
            "" => Text::from(path::stem(&w.sources.get(first).path)),
            n => Text::from(n),
        };
        let mut l = Loader {
            w,
            store,
            reading,
            m: self,
            open: List::new(),
        };
        l.module(files, &name, language, Span::NONE)
    }
}

#[cfg(feature = "editor")]
impl Modules {
    /// The first file of the module that a file says it belongs to, with `implementing`.
    pub(crate) fn owner(
        &mut self,
        w: &mut World,
        store: &Store,
        reading: &Reading,
        file: SourceId,
    ) -> Result<Option<SourceId>, Stop> {
        let ast = self.read.get(&file).and_then(|f| f.as_ref());
        let mut all = ast.into_iter().flat_map(|f| f.ast.decls.iter());
        let Some((_, d)) = all.find(|(_, d)| d.kind == DeclKind::Implementing) else {
            return Ok(None);
        };
        let name = text!("{}", w.name(d.name));
        drop(all);
        let mut l = Loader {
            w,
            store,
            reading,
            m: self,
            open: List::new(),
        };
        l.file_of(&name, file, Need::Part)
    }
    /// Whether a file has become a part of a module.
    pub(crate) fn has_taken(&self, file: SourceId) -> bool {
        matches!(self.read.get(&file), Some(None))
    }
    /// The files that a file includes.
    pub(crate) fn included(&self, file: SourceId) -> &[SourceId] {
        self.found.includes.get(&file).map_or(&[], |l| l)
    }
    /// The files of the modules that a file imports, and those that it adds to its own.
    pub(crate) fn imported(&self, file: SourceId) -> &[SourceId] {
        self.found.imports.get(&file).map_or(&[], |l| l)
    }
    /// The source with this path, if it was read.
    pub(crate) fn source(&self, path: &str) -> Option<SourceId> {
        self.found.ids.get(path::normal(path).as_str()).copied()
    }
}

struct Loader<'a> {
    w: &'a mut World,
    store: &'a Store,
    reading: &'a Reading,
    m: &'a mut Modules,
    /// The modules whose imports are being followed, from the outside in, with the import that led to each.
    open: List<(u64, Span)>,
}

impl Loader<'_> {
    fn finder(&mut self) -> (Finder<'_>, &mut slag_base::Sources) {
        let finder = Finder {
            store: self.store,
            reading: self.reading,
            found: &mut self.m.found,
        };
        (finder, &mut self.w.sources)
    }
    /// Looks for the files that one names which cannot be read before another one is there.
    fn guess(&mut self, id: SourceId) {
        if self.m.read.contains_key(&id) {
            return;
        }
        let (mut finder, sources) = self.finder();
        let source = sources.get(id);
        finder.guess(&source.path, &source.text);
    }
    /// The macros that a file starts with, and whether something is wrong with them. All files of a language share them.
    fn given(&mut self, language: Language) -> Result<(Shared<GivenMacros>, bool), Stop> {
        let mut known = self.m.given.iter();
        if let Some((_, given, is_broken)) = known.find(|g| g.0 == language) {
            return Ok((given.clone(), *is_broken));
        }
        let mut defines: List<(&str, &str)> = List::from(language.defines());
        let own = self.reading.defines.iter();
        defines.extend(own.map(|(n, v)| (n.as_str(), v.as_str())));
        let given = self.w.settle(|w| {
            let mut cx = slag_syntax::Context {
                names: &mut w.names,
                sources: &mut w.sources,
                diags: &mut w.diags,
                meter: &mut w.meter,
            };
            let given = GivenMacros::new(&defines, &mut cx);
            Ok((Shared::new(given), w.diags.has_errors()))
        })?;
        self.m.given.push((language, given.0.clone(), given.1));
        Ok(given)
    }
    /// Reads a file, unless that has been done.
    ///
    /// `before` is the file of the same module that was read before it.
    fn read(&mut self, id: SourceId, asked: Asked, before: Option<SourceId>) -> Result<(), Stop> {
        if self.m.read.contains_key(&id) {
            return Ok(());
        }
        let ext = Text::from(path::extension(&self.w.sources.get(id).path));
        let language = match asked {
            Asked::Name => Language::of_extension(&ext),
            Asked::Options(l) | Asked::Module(l, _) => l,
        };
        let (given, given_are_broken) = self.given(language)?;
        let waiting = self.m.waiting.get_mut(&id);
        let mut reader = match waiting.and_then(Option::take) {
            Some(reader) => reader,
            None => {
                // An earlier attempt may have stopped in the middle.
                self.m.found.includes.insert(id, List::new());
                let before = before.and_then(|b| self.m.warnings.iter().find(|(f, _)| *f == b));
                Reader::new(id, given.clone(), before.map(|(_, w)| w))
            }
        };
        let reading = self.reading;
        let mut finder = Finder {
            store: self.store,
            reading,
            found: &mut self.m.found,
        };
        let w = &mut *self.w;
        let mut cx = slag_syntax::Context {
            names: &mut w.names,
            sources: &mut w.sources,
            diags: &mut w.diags,
            meter: &mut w.meter,
        };
        match reader.read(&mut finder, &mut cx) {
            Err(Stop::NeedSource) => {
                for (file, at) in reader.rest() {
                    let source = w.sources.get(file);
                    let read = at.0.saturating_sub(w.sources.start_of(file).0);
                    let rest = source.text.get(read as usize..).unwrap_or_default();
                    finder.guess(&source.path, rest);
                }
                self.m.waiting.insert(id, Some(reader));
                return Err(Stop::NeedSource);
            }
            r => r?,
        }
        let mut spelled = None;
        let mut inputs = Inputs {
            includes: List::new(),
            defined: List::new(),
            knows_paths: false,
        };
        let (file, warnings, macros, read_as, is_broken) = self.w.settle(|w| {
            let mut cx = slag_syntax::Context {
                names: &mut w.names,
                sources: &mut w.sources,
                diags: &mut w.diags,
                meter: &mut w.meter,
            };
            let mut unit = reader.finish(&mut cx);
            inputs.includes = unit.includes;
            let names = unit.macros.asked.iter();
            let defined = names.filter_map(|n| Some((n, Text::from(given.value(n)?))));
            inputs.defined = defined.collect();
            let path = cx.names.lookup("__FILE__");
            inputs.knows_paths = path.is_some_and(|n| unit.macros.asked.contains(n));
            if reading.only_tokens {
                spelled = Some(slag_syntax::spelled(&unit.tokens, cx.names));
                unit.tokens = slag_syntax::Tokens::default();
            }
            let own = unit.language;
            let glsl = own.map_or(language == Language::Glsl, |l| l.glsl);
            let is_other = |l: &slag_syntax::Language| match l.glsl {
                true => language != Language::Glsl,
                false => language != Language::Slang,
            };
            if let Some(l) = own.filter(is_other) {
                cx.diags.push(another_language(&l, language, asked));
            }
            let options = Options {
                version: match own {
                    Some(l) if !l.glsl => l.version,
                    _ => reading.version,
                },
                glsl,
                hlsl: language == Language::Hlsl && !glsl,
                library: false,
                experimental: reading.experimental,
                dialect: reading.dialect,
            };
            #[cfg_attr(not(feature = "editor"), allow(unused_mut))]
            let mut ast = slag_syntax::parse_module(&unit.tokens, options, &mut cx)?;
            // Somebody who is writing a function wants to know what its names mean before its end is there.
            #[cfg(feature = "editor")]
            if reading.tolerant {
                for &(d, body) in &ast.open_bodies {
                    ast.decls[d].body = Some(body);
                }
            }
            let options = Options {
                version: ast.version,
                ..options
            };
            let file = File {
                ast,
                tokens: unit.tokens,
                options,
            };
            let read_as = match own {
                Some(l) if l.glsl => Language::Glsl,
                Some(_) => Language::Slang,
                None => language,
            };
            let read_as = (read_as, own.map(|l| l.span));
            let is_broken = given_are_broken || w.diags.has_errors();
            Ok((file, unit.warnings, unit.macros, read_as, is_broken))
        })?;
        if let Some(text) = spelled {
            self.m.spelled.insert(id, text);
        }
        self.m.inputs.insert(id, inputs);
        self.m.languages.insert(id, read_as);
        self.m.warnings.push((id, warnings));
        if reading.tolerant {
            self.m.macros.insert(id, Shared::new(macros));
        } else if is_broken {
            self.m.broken.insert(id);
        }
        self.m.read.insert(id, Some(file));
        if self.w.meter.is_due() {
            let files = self.m.bytes();
            self.w
                .meter
                .hold(&[(Holder::File, 0), (Holder::Files, files)]);
        } else if self.w.meter.has_size() {
            self.w.meter.hold(&[(Holder::File, 0)]);
        }
        self.w.meter.check()
    }
    /// Finds files of one module whose first lines choose different languages or versions.
    ///
    /// Each file could be read as its line says, but the declarations of a module see each other, and the same word would mean two things there.
    fn check_directives(&mut self, files: &[SourceId]) {
        let chosen = |&id: &SourceId| {
            let &(language, at) = self.m.languages.get(&id)?;
            let file = self.m.read.get(&id)?.as_ref()?;
            let version = match language {
                Language::Glsl => 0,
                _ => file.options.version,
            };
            Some((language, version, at?))
        };
        let mut all = files.iter().filter_map(chosen);
        let Some((language, version, first)) = all.next() else {
            return;
        };
        for (other, its_version, at) in all {
            let is_glsl = |l| l == Language::Glsl;
            let (code, what, note) = if is_glsl(other) != is_glsl(language) {
                let written = if is_glsl(other) { "GLSL" } else { "Slang" };
                let first = if is_glsl(language) { "GLSL" } else { "Slang" };
                let what = text!(
                    "this line chooses {written}, but another file of the module chooses {first}"
                );
                (121, what, "the language of the module was chosen here")
            } else if its_version != version {
                let what = text!(
                    "this line chooses version {its_version} of Slang, but another file of the module chooses {version}"
                );
                (126, what, "the version of the module was chosen here")
            } else {
                continue;
            };
            let d = Diag::error(code, at, what)
                .note_code(code, first, note)
                .help("make both lines equal, or compile the files as modules of their own");
            self.w.diags.push(d);
        }
    }
    /// The file behind the name of a module.
    fn file_of(
        &mut self,
        name: &str,
        from: SourceId,
        need: Need,
    ) -> Result<Option<SourceId>, Stop> {
        let from = self.w.sources.get(from).path.clone();
        let (mut finder, sources) = self.finder();
        finder.find(name, &from, need, sources)
    }
    /// Loads a module and everything that it imports. `None` when an import cannot be followed, which has been reported.
    fn module(
        &mut self,
        mut files: List<SourceId>,
        name: &str,
        language: Option<Language>,
        by: Span,
    ) -> Result<Option<ModuleId>, Stop> {
        let key = self.m.found.identities.get(&files[0]).copied().unwrap_or(0);
        if let Some(&m) = self.m.done.get(&key) {
            return Ok(Some(m));
        }
        let mut name = self.w.names.add(name);
        // `__include` adds files, which can include others.
        let mut imports: List<(SourceId, Name, Span, bool)> = List::new();
        let (mut stop, mut is_broken) = (None, false);
        let mut i = 0;
        let (named, mut asked) = (files.len(), language.map_or(Asked::Name, Asked::Options));
        while i < files.len() {
            let id = files[i];
            // The files that others bring in follow the first one, which chose how the module is read.
            if i == named
                && let Some(&(language, chosen)) = self.m.languages.get(&files[0])
            {
                asked = Asked::Module(language, chosen);
            }
            i += 1;
            let before = i.checked_sub(2).map(|i| files[i]);
            match self.read(id, asked, before) {
                Err(Stop::NeedSource) => {
                    // What the files before it import is needed in any case.
                    stop = Some(Stop::NeedSource);
                    break;
                }
                r => r?,
            }
            if self.m.broken.contains(&id) {
                is_broken = true;
                continue;
            }
            self.m.found.imports.insert(id, List::new());
            let Some(Some(f)) = self.m.read.get(&id) else {
                continue;
            };
            let mut includes = List::new();
            for (d, decl) in f.ast.decls.iter() {
                match decl.kind {
                    DeclKind::ModuleName if i == 1 => name = decl.name,
                    DeclKind::Import => {
                        let exported = f.ast.has(d, Word::Exported);
                        imports.push((id, decl.name, decl.name_span, exported));
                    }
                    DeclKind::Include => includes.push((decl.name, decl.name_span)),
                    DeclKind::Implementing => {
                        let (written, own) = (self.w.name(decl.name), self.w.name(name));
                        if let Some(stem) = written.strip_suffix(".slang")
                            && stem.eq_ignore_ascii_case(own)
                        {
                            let d = Diag::warning(
                                30506,
                                decl.name_span,
                                text!("'{written}' names a file, but a module is meant"),
                            )
                            .help(text!("write 'implementing {stem};'"));
                            self.w.diags.push(d);
                        }
                    }
                    _ => {}
                }
            }
            for (n, span) in includes {
                let text = text!("{}", self.w.name(n));
                match self.file_of(&text, id, Need::Part) {
                    Ok(Some(f)) => {
                        self.follows(id, f);
                        if !files.contains(&f) {
                            files.push(f);
                        }
                    }
                    Ok(None) => {
                        self.no_file(&text, span);
                        is_broken |= !self.reading.tolerant;
                    }
                    Err(s) => stop = Some(s),
                }
            }
        }
        let is_main = self.open.is_empty();
        self.open.push((key, by));
        let mut inside: List<(ModuleId, Span, bool)> = List::new();
        let mut lacks_import = false;
        for (from, n, span, exported) in imports {
            let text = text!("{}", self.w.name(n));
            // Every module sees the core library anyway.
            if text.as_str() == CORE {
                continue;
            }
            match self.import(&text, from, span) {
                Ok(Some(m)) => inside.push((m, span, exported)),
                Ok(None) if self.reading.tolerant => {}
                Ok(None) if is_main => lacks_import = true,
                Ok(None) => is_broken = true,
                Err(Stop::NeedSource) => stop = Some(Stop::NeedSource),
                Err(s) => {
                    stop = Some(s);
                    break;
                }
            }
        }
        self.open.pop();
        if let Some(s) = stop {
            return Err(s);
        }
        self.m.failed |= is_broken || lacks_import;
        if is_broken {
            return Ok(None);
        }
        self.m.lacks_import |= lacks_import;
        self.check_directives(&files[..named]);
        let mut parts = List::new();
        // A GLSL file has the names of GLSL without an import.
        let is_glsl = |id| matches!(self.m.read.get(id), Some(Some(f)) if f.options.glsl);
        let glsl = match files.iter().any(is_glsl) {
            true => self.w.library_module(GLSL),
            false => None,
        };
        for id in &files {
            parts.extend(self.m.read.get_mut(id).and_then(Option::take));
        }
        let mut all: List<ModuleId> = glsl.into_iter().collect();
        let mut exports = List::new();
        for &(m, _, exported) in inside.iter() {
            if !all.contains(&m) {
                all.push(m);
            }
            if exported && !exports.contains(&m) {
                exports.push(m);
            }
        }
        let id = self.w.add_module(name, false, parts, all, exports);
        for (m, span, _) in inside {
            self.m.import_spans.get_or_insert_with((id, m), || span);
        }
        self.m.done.insert(key, id);
        self.m.files.insert(id, files);
        Ok(Some(id))
    }
    fn import(&mut self, name: &str, from: SourceId, span: Span) -> Result<Option<ModuleId>, Stop> {
        // Like upstream, this one module of the library comes before the files of the program.
        if name == GLSL {
            return Ok(self.w.library_module(name));
        }
        let Some(file) = self.file_of(name, from, Need::Import)? else {
            // Like upstream, a file of the program comes before a module of the library.
            let Some(m) = self.w.library_module(name) else {
                self.no_file(name, span);
                return Ok(None);
            };
            return Ok(self.is_allowed(m, name, span).then_some(m));
        };
        self.follows(from, file);
        let key = self.m.found.identities.get(&file).copied().unwrap_or(0);
        if let Some(start) = self.open.iter().position(|&(k, _)| k == key) {
            let what = text!("the module '{name}' imports itself, directly or through others");
            let mut d = Diag::error(38200, span, what);
            for &(_, by) in &self.open[start + 1..] {
                d = d.label(by, "this is on the way there");
            }
            self.w
                .diags
                .push(d.help("move what both need to a module of its own"));
            return Ok(None);
        }
        if self.open.len() >= MAX_IMPORTS {
            self.w.diags.push(Diag::unsupported(
                span,
                text!("more than {MAX_IMPORTS} modules that import each other in a row"),
                "import the modules from fewer levels",
            ));
            return Ok(None);
        }
        let m = self.module(List::from([file]), name, None, span)?;
        if m.is_none() {
            self.w.diags.push(not_checked(name, span));
        }
        Ok(m.filter(|&m| self.is_allowed(m, name, span)))
    }
    /// Whether the program may import a module. One that says that it may still change needs an option, which is reported.
    fn is_allowed(&mut self, m: ModuleId, name: &str, span: Span) -> bool {
        if self.reading.experimental || !self.w.is_experimental(m) {
            return true;
        }
        let what = text!("the module '{name}' is experimental and may change");
        let token = self.w.sources.first_word(span);
        self.w.diags.push(
            Diag::error(104, span, what)
                .token(token)
                .help("allow such modules with '-experimental-feature'"),
        );
        false
    }
    fn follows(&mut self, file: SourceId, next: SourceId) {
        self.m
            .found
            .imports
            .get_or_insert_with(file, List::new)
            .push(next);
    }
    fn no_file(&mut self, name: &str, span: Span) {
        let d = Diag::error(1, span, text!("there is no file for the module '{name}'"));
        self.w
            .diags
            .push(d.help("add its folder to the ones that are searched"));
    }
}

/// The module with the names of GLSL.
const GLSL: &str = "glsl";

/// The module that every other one has without an import.
const CORE: &str = "core";

/// Says at an import why the file with the import was not checked.
pub(crate) fn not_checked(module: &str, import: Span) -> Diag {
    Diag::error(
        39999,
        import,
        text!("this file was not checked, because the module '{module}' has mistakes"),
    )
}

/// The modules that are a part of the compiler. Nothing of them has been read yet.
pub(crate) fn library() -> World {
    let image = slag_image::Image::open(slag_library::IMAGE);
    image.map_or_else(World::new, World::with_library)
}

/// The texts in the code of a function.
pub(crate) fn texts_in(w: &World, body: &Body<Generic>) -> List<Name> {
    let mut out = List::new();
    for i in body.walk() {
        for a in body.args(i) {
            if let Some(t) = a.as_const()
                && let Term::Text(text) = w.terms.get(t)
            {
                out.push(text);
            }
        }
    }
    out
}

/// All code of a module in the order of the source: functions, and the initial values of variables, fields and parameters.
///
/// Declarations before the number `from` do not count.
pub(crate) fn functions(w: &mut World, m: ModuleId, from: usize) -> Result<List<Sym>, Stop> {
    let mut out = List::new();
    for s in written(w, m).into_iter().filter(|s| s.index() >= from) {
        // A function in a body is refused, and what is wrong in it follows from that.
        if w.kind(s) == Kind::Func && w.has(s, flag::LOCAL) {
            continue;
        }
        code_of(w, s, &mut out)?;
    }
    Ok(out)
}

/// The declarations of a module in the order of the source.
///
/// Nobody wrote the functions that were made, so their mistakes are reported where they are needed.
pub(crate) fn written(w: &World, m: ModuleId) -> List<Sym> {
    w.syms
        .iter()
        .filter(|(s, d)| !s.is_none() && w.units[d.unit].module == m && !w.is_made(*s))
        .map(|(s, _)| s)
        .collect()
}

/// Adds the code of one declaration, without that of the declarations in it.
pub(crate) fn code_of(w: &mut World, s: Sym, out: &mut List<Sym>) -> Result<(), Stop> {
    let (kind, decl) = (w.kind(s), w.decl(s));
    let has_body = decl.body.is_some();
    // When the value of a variable in a function comes is only known when all bodies are checked.
    if matches!(kind, Kind::Global | Kind::Field) && (w.may_start_early(s) || w.starts_early(s)?) {
        out.extend(w.start_function(s)?);
    }
    // The braces of a subscript and of a property enclose accessors, which are functions of their own.
    if !kind.is_callable() || matches!(kind, Kind::Subscript | Kind::Property) {
        return Ok(());
    }
    let sig = w.sig(s)?;
    for i in 0..w.sig_table[sig].params.len() {
        if w.sig_table[sig].params[i].has_default {
            out.push(w.value_function(Made::Default(s, i as u32))?);
        }
    }
    if has_body {
        out.push(s);
    }
    Ok(())
}
