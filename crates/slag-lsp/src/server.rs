//! The life of a connection, and which question gets which answer.

use crate::Host;
use crate::answers;
use crate::diagnostics::{self, Diagnostics, Texts};
use crate::document::{Document, path_of};
use crate::files::{Files, Open, folder_of, is_absolute, is_source};
use crate::format::{self, Task};
use crate::json::{Json, object};
use crate::settings::{self, Commit, Settings};
use slag::editor::{Part, Spot, Suggestions, View, file_place};
use slag::{Missing, ModuleRequest, Request, Session};
use std::collections::VecDeque;
use std::panic::{AssertUnwindSafe, catch_unwind};

/// After so many rounds of files, more of them will not end the question either.
const MOST_ROUNDS: usize = 10_000;

// The numbers of errors in the protocol.
const NOT_JSON: i32 = -32700;
const WRONG_ORDER: i32 = -32600;
const UNKNOWN: i32 = -32601;
const BROKEN: i32 = -32603;
const TOO_EARLY: i32 = -32002;
const CANCELLED: i32 = -32800;
/// The question makes sense, and the answer is no.
const REFUSED: i32 = -32803;

/// A failure with its number and the words for the user.
pub(crate) type Failure = (i32, String);
type Answered = Result<Json, Failure>;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Life {
    Waiting,
    Running,
    /// The editor has said that it is about to leave.
    Ending,
    Over(u8),
}

struct Message {
    json: Json,
    is_cancelled: bool,
}

/// A language server for one editor.
pub struct Server {
    queue: VecDeque<Message>,
    out: Vec<String>,
    life: Life,
    pub(crate) session: Session,
    pub(crate) files: Files,
    settings: Settings,
    diagnostics: Diagnostics,
    /// The newest list of names, for the questions about single ones.
    offered: Option<(usize, Suggestions)>,
    /// How many lists there were.
    lists: usize,
    /// How many questions the server has asked.
    asked: usize,
    /// The number of the question for the settings, while it is open.
    settings_question: Option<usize>,
    /// The editor shows declarations inside of others as a tree.
    knows_trees: bool,
    can_watch: bool,
}

impl Default for Server {
    fn default() -> Server {
        Server::new()
    }
}

impl Server {
    pub fn new() -> Server {
        Server {
            queue: VecDeque::new(),
            out: Vec::new(),
            life: Life::Waiting,
            session: Session::new(),
            files: Files::default(),
            settings: Settings::default(),
            diagnostics: Diagnostics::default(),
            offered: None,
            lists: 0,
            asked: 0,
            settings_question: None,
            knows_trees: true,
            can_watch: false,
        }
    }
    /// Takes a message of the editor. It is handled later, so that a question can still be withdrawn.
    pub fn push(&mut self, message: &str) {
        let Some(json) = Json::parse(message) else {
            let answer = failure(&Json::Null, NOT_JSON, "the message is not JSON");
            self.out.push(answer);
            return;
        };
        if json.text_at(&["method"]) == Some("$/cancelRequest") {
            let id = json.at(&["params", "id"]);
            let same = |m: &&mut Message| is_request(&m.json) && m.json.get("id") == id;
            if let Some(m) = self.queue.iter_mut().find(same) {
                m.is_cancelled = true;
            }
            return;
        }
        self.queue.push_back(Message {
            json,
            is_cancelled: false,
        });
    }
    /// Whether a message waits for [`Server::work`].
    pub fn has_work(&self) -> bool {
        !self.queue.is_empty() || !self.out.is_empty()
    }
    /// Whether there is something for [`Server::idle`] to do.
    pub fn is_behind(&self) -> bool {
        self.life == Life::Running && !self.diagnostics.outdated.is_empty()
    }
    /// The code with which the program ends, once the editor has said goodbye.
    pub fn exit(&self) -> Option<u8> {
        match self.life {
            Life::Over(code) => Some(code),
            _ => None,
        }
    }
    /// Handles the oldest message. Gives the messages for the editor.
    pub fn work(&mut self, host: &mut dyn Host) -> Vec<String> {
        if let Some(m) = self.queue.pop_front() {
            self.guard(&m.json, |s| s.handle(&m, host));
        }
        std::mem::take(&mut self.out)
    }
    /// Looks for mistakes in one file, which takes too long to do it after every key. Gives the messages for the editor.
    pub fn idle(&mut self, host: &mut dyn Host) -> Vec<String> {
        if self.is_behind()
            && let Some(path) = self.diagnostics.outdated.first().cloned()
        {
            // Without this a file that ends the compiler would be tried forever.
            self.diagnostics.outdated.remove(&path);
            self.guard(&Json::Null, |s| s.check(&path, host));
        }
        std::mem::take(&mut self.out)
    }
    /// Goes on after a defect of the compiler, because the editor would not start the server again and again.
    fn guard(&mut self, message: &Json, work: impl FnOnce(&mut Server)) {
        if catch_unwind(AssertUnwindSafe(|| work(self))).is_err() {
            self.session = Session::new();
            self.offered = None;
            if is_request(message) {
                let id = message.get("id").unwrap_or(&Json::Null);
                let what = "the server has a defect, and this question found it";
                self.out.push(failure(id, BROKEN, what));
            }
        }
    }

    // Messages.

    fn handle(&mut self, m: &Message, host: &mut dyn Host) {
        let none = Json::Null;
        let id = m.json.get("id").unwrap_or(&none);
        let params = m.json.get("params").unwrap_or(&none);
        let Some(method) = m.json.text_at(&["method"]) else {
            return self.take_reply(id, m.json.get("result").unwrap_or(&none), host);
        };
        if !is_request(&m.json) {
            return self.notice(method, params, host);
        }
        let answer = match (self.life, method) {
            _ if m.is_cancelled => Err((CANCELLED, "the editor has withdrawn it".to_string())),
            (Life::Waiting, "initialize") => Ok(self.initialize(params)),
            (Life::Waiting, _) => Err((TOO_EARLY, "'initialize' comes first".to_string())),
            (Life::Running, "shutdown") => {
                self.life = Life::Ending;
                Ok(Json::Null)
            }
            (Life::Running, "initialize") => {
                Err((WRONG_ORDER, "the server runs already".to_string()))
            }
            (Life::Running, _) => self.answer(method, params, host),
            _ => Err((WRONG_ORDER, "the server is about to end".to_string())),
        };
        self.out.push(match answer {
            Ok(result) => {
                object! { "jsonrpc": "2.0", "id": id.clone(), "result": result }.to_string()
            }
            Err((code, text)) => failure(id, code, &text),
        });
    }
    fn notice(&mut self, method: &str, params: &Json, host: &mut dyn Host) {
        if method == "exit" {
            self.life = Life::Over((self.life != Life::Ending) as u8);
            return;
        }
        if self.life != Life::Running {
            return;
        }
        let uri = params.text_at(&["textDocument", "uri"]).unwrap_or_default();
        let path = normal(&path_of(uri));
        match method {
            "initialized" => {
                self.register();
                self.ask_for_settings();
            }
            "textDocument/didOpen" => {
                let text = params
                    .text_at(&["textDocument", "text"])
                    .unwrap_or_default();
                let version = params.at(&["textDocument", "version"]).cloned();
                let open = Open {
                    uri: uri.to_string(),
                    document: Document::new(text.to_string()),
                    version: version.unwrap_or(Json::Null),
                    identity: host.identity(&path),
                };
                self.files.open.insert(path.clone(), open);
                self.change_file(&path, host);
            }
            "textDocument/didChange" => {
                let Some(open) = self.files.open.get_mut(&path) else {
                    return;
                };
                let changes = params.get("contentChanges").map_or(&[][..], Json::list);
                for change in changes {
                    open.document.change(change);
                }
                let version = params.at(&["textDocument", "version"]).cloned();
                open.version = version.unwrap_or(Json::Null);
                self.change_file(&path, host);
            }
            "textDocument/didClose" => {
                let texts = Texts::default();
                let all = self.diagnostics.close(&path, &self.files, &texts);
                self.publish(all);
                self.files.open.remove(&path);
                self.change_file(&path, host);
                self.diagnostics.outdated.remove(&path);
            }
            "textDocument/didSave" => {
                // Nobody else says that files have changed.
                if !self.can_watch {
                    self.change_disk();
                    self.all_outdated();
                }
            }
            "workspace/didChangeWatchedFiles" => {
                for change in params.get("changes").map_or(&[][..], Json::list) {
                    let was_there = change.get("type").and_then(Json::number) == Some(2);
                    if let Some(path) = path_in(change) {
                        self.changed(&path, was_there, host);
                    }
                }
            }
            "workspace/didChangeWorkspaceFolders" => {
                let changed = |key| params.at(&["event", key]).map_or(&[][..], Json::list);
                let gone: Vec<String> = changed("removed").iter().filter_map(path_in).collect();
                self.files.roots.retain(|r| !gone.contains(r));
                let new = changed("added").iter().filter_map(path_in);
                self.files.roots.extend(new);
                self.change_disk();
                self.all_outdated();
            }
            "workspace/didChangeConfiguration" => {
                match params.get("settings").filter(|s| !s.is_null()) {
                    Some(new) => {
                        let old = self.settings.clone();
                        for (name, value) in settings::written(new) {
                            self.set(name, value);
                        }
                        self.apply(&old);
                    }
                    None => self.ask_for_settings(),
                }
            }
            _ => {}
        }
    }
    fn take_reply(&mut self, id: &Json, result: &Json, _host: &mut dyn Host) {
        if id.number().is_some() && id.number() == self.settings_question {
            self.settings_question = None;
            let old = self.settings.clone();
            for (name, value) in settings::NAMES.iter().zip(result.list()) {
                self.set(name, value);
            }
            self.apply(&old);
        }
    }
    fn send(&mut self, method: &str, params: Json) {
        let message = object! { "jsonrpc": "2.0", "method": method, "params": params };
        self.out.push(message.to_string());
    }
    fn ask_editor(&mut self, method: &str, params: Json) -> usize {
        self.asked += 1;
        let message = object! {
            "jsonrpc": "2.0",
            "id": self.asked,
            "method": method,
            "params": params,
        };
        self.out.push(message.to_string());
        self.asked
    }
    fn publish(&mut self, all: Vec<Json>) {
        for params in all {
            self.send("textDocument/publishDiagnostics", params);
        }
    }

    // The start.

    fn initialize(&mut self, params: &Json) -> Json {
        self.life = Life::Running;
        let folders = params.get("workspaceFolders").map_or(&[][..], Json::list);
        self.files.roots = folders.iter().filter_map(path_in).collect();
        if self.files.roots.is_empty() {
            let uri = params.text_at(&["rootUri"]).map(path_of);
            let root = uri.or_else(|| params.text_at(&["rootPath"]).map(str::to_string));
            self.files.roots.extend(root.map(|r| normal(&r)));
        }
        let can = |path: &[&str]| params.get("capabilities").and_then(|c| c.at(path));
        let is_on = |path: &[&str]| can(path).and_then(Json::bool).unwrap_or(false);
        // An editor that says nothing about itself gets what most of them know.
        self.knows_trees = can(&["textDocument", "documentSymbol"]).is_none()
            || is_on(&[
                "textDocument",
                "documentSymbol",
                "hierarchicalDocumentSymbolSupport",
            ]);
        self.can_watch = is_on(&["workspace", "didChangeWatchedFiles", "dynamicRegistration"]);
        if let Some(chosen) = params.get("initializationOptions") {
            for (name, value) in settings::written(chosen) {
                self.set(name, value);
            }
        }
        let words = |list: &[&str]| list.iter().map(|&w| w.into()).collect::<Vec<Json>>();
        let legend =
            object! { "tokenTypes": words(&answers::COLORS), "tokenModifiers": words(&[]) };
        let changes = object! { "openClose": true, "change": 2, "save": true };
        let folders = object! { "supported": true, "changeNotifications": true };
        let completion = object! {
            "triggerCharacters": words(&[".", ">", ":", "[", " ", "(", "\"", "/"]),
            "resolveProvider": true,
        };
        let signatures = object! {
            "triggerCharacters": words(&["(", "<", ","]),
            "retriggerCharacters": words(&[","]),
        };
        let typing = object! {
            "firstTriggerCharacter": "}",
            "moreTriggerCharacter": words(&[";", ":", "{"]),
        };
        let capabilities = object! {
            "positionEncoding": "utf-16",
            "textDocumentSync": changes,
            "workspace": object! { "workspaceFolders": folders },
            "hoverProvider": true,
            "definitionProvider": true,
            "referencesProvider": true,
            "documentHighlightProvider": true,
            "renameProvider": object! { "prepareProvider": true },
            "documentSymbolProvider": true,
            "completionProvider": completion,
            "signatureHelpProvider": signatures,
            "semanticTokensProvider": object! { "legend": legend, "full": true, "range": false },
            "inlayHintProvider": object! { "resolveProvider": false },
            "codeActionProvider": object! { "codeActionKinds": words(&["quickfix"]) },
            "documentFormattingProvider": true,
            "documentRangeFormattingProvider": true,
            "documentOnTypeFormattingProvider": typing,
        };
        let server = object! { "name": "slagd", "version": env!("CARGO_PKG_VERSION") };
        object! { "capabilities": capabilities, "serverInfo": server }
    }
    fn register(&mut self) {
        let one = |id: &str, method: &str, options: Json| {
            object! { "id": id, "method": method, "registerOptions": options }
        };
        let mut all = vec![one(
            "settings",
            "workspace/didChangeConfiguration",
            object! { "section": "slang" },
        )];
        if self.can_watch {
            let sources = "**/*.{slang,slangh,hlsl,hlsli,glsl,glsli,h,inc,fxh}";
            let watchers = vec![object! { "globPattern": sources }];
            all.push(one(
                "files",
                "workspace/didChangeWatchedFiles",
                object! { "watchers": watchers },
            ));
        }
        self.ask_editor(
            "client/registerCapability",
            object! { "registrations": all },
        );
    }

    // Settings.

    fn ask_for_settings(&mut self) {
        let items = settings::NAMES.iter().map(|&n| object! { "section": n });
        let items: Vec<Json> = items.collect();
        let id = self.ask_editor("workspace/configuration", object! { "items": items });
        self.settings_question = Some(id);
    }
    fn set(&mut self, name: &str, value: &Json) {
        if let Err(text) = self.settings.set(name, value) {
            self.send("window/logMessage", object! { "type": 2, "message": text });
        }
    }
    /// Lets the editor ask again for what looks different with the new settings.
    fn apply(&mut self, old: &Settings) {
        if *old == self.settings {
            return;
        }
        if !old.reads_like(&self.settings) {
            self.all_outdated();
            self.ask_editor("workspace/semanticTokens/refresh", Json::Null);
        }
        self.ask_editor("workspace/inlayHint/refresh", Json::Null);
    }

    // Files.

    /// Takes notice of a file that is not what it was. `was_there` says that it existed before and still does.
    pub fn changed(&mut self, path: &str, was_there: bool, host: &mut dyn Host) {
        self.change_file(path, host);
        // A new file can be what another one was missing.
        if !was_there {
            self.files.refresh();
            self.all_outdated();
        }
    }
    fn change_file(&mut self, path: &str, host: &mut dyn Host) {
        self.files.update(path, &mut self.session, host);
        self.diagnostics
            .change(path, self.files.open.contains_key(path));
    }
    /// All files that are not open can be others than before.
    fn change_disk(&mut self) {
        self.session.forget();
        self.files.refresh();
    }
    fn all_outdated(&mut self) {
        let all = self.files.open.keys().cloned();
        self.diagnostics.outdated.extend(all);
    }
    pub(crate) fn request(&mut self, path: &str, host: &mut dyn Host) -> Request {
        let mut request = Request {
            // Whoever wants to use them says so to the compiler, and not to the editor.
            experimental: true,
            ..Request::default()
        };
        request.modules.push(ModuleRequest {
            files: [path.into()].into_iter().collect(),
            ..ModuleRequest::default()
        });
        for folder in &self.settings.search {
            if is_absolute(folder) {
                request.search.push(folder.as_str().into());
                continue;
            }
            for root in &self.files.roots {
                request
                    .search
                    .push(format!("{root}/{folder}").as_str().into());
            }
        }
        if self.settings.everywhere {
            for folder in self.files.folders(host) {
                request.search.push(folder.as_str().into());
            }
        }
        for (name, text) in self.settings.defines() {
            let pair = (name.as_str().into(), text.as_str().into());
            request.defines.push(pair);
        }
        if let Some(version) = self.settings.version {
            request.version = version;
        }
        request
    }
    /// Asks the compiler, and gives it the files that it wants to see for the answer.
    pub(crate) fn ask<T>(
        &mut self,
        path: &str,
        host: &mut dyn Host,
        mut question: impl FnMut(&mut Session, &Request) -> Result<T, slag::base::List<Missing>>,
    ) -> Option<T> {
        let request = self.request(path, host);
        for _ in 0..MOST_ROUNDS {
            match question(&mut self.session, &request) {
                Ok(found) => return Some(found),
                Err(missing) if missing.is_empty() => return None,
                Err(missing) => self.files.fetch(&mut self.session, &missing, host),
            }
        }
        None
    }
    pub(crate) fn view(&mut self, path: &str, part: Part, host: &mut dyn Host) -> Option<View> {
        self.ask(path, host, |s, r| s.view(r, part))?
    }
    /// Looks for mistakes in a file, and tells the editor.
    fn check(&mut self, path: &str, host: &mut dyn Host) {
        if !self.files.open.contains_key(path) {
            return;
        }
        let reports = self
            .ask(path, host, |s, r| s.reports(r))
            .unwrap_or_default();
        let mut texts = Texts::default();
        for r in reports.list.iter() {
            let more = r.related.iter().map(|x| &x.0);
            let more = more.chain(r.fixes.iter().map(|x| &x.0));
            for s in r.at.iter().chain(more) {
                self.add_text(&mut texts, &s.path, host);
            }
        }
        let all = self.diagnostics.put(path, reports, &self.files, &texts);
        self.publish(all);
    }
    fn add_text(&self, texts: &mut Texts, path: &str, host: &mut dyn Host) {
        if !self.files.open.contains_key(path)
            && !texts.0.contains_key(path)
            && let Some((text, _)) = self.files.read(path, host)
        {
            texts.0.insert(path.to_string(), Document::new(text));
        }
    }

    // Questions.

    fn answer(&mut self, method: &str, params: &Json, host: &mut dyn Host) -> Answered {
        if method == "completionItem/resolve" {
            return Ok(self.resolve(params));
        }
        let known = [
            "textDocument/hover",
            "textDocument/definition",
            "textDocument/references",
            "textDocument/documentHighlight",
            "textDocument/prepareRename",
            "textDocument/rename",
            "textDocument/documentSymbol",
            "textDocument/completion",
            "textDocument/signatureHelp",
            "textDocument/semanticTokens/full",
            "textDocument/inlayHint",
            "textDocument/codeAction",
            "textDocument/formatting",
            "textDocument/rangeFormatting",
            "textDocument/onTypeFormatting",
        ];
        if !known.contains(&method) {
            return Err((UNKNOWN, format!("'{method}' is not known here")));
        }
        let uri = params.text_at(&["textDocument", "uri"]).unwrap_or_default();
        let path = normal(&path_of(uri));
        let Some(open) = self.files.open.get(&path) else {
            return Ok(Json::Null);
        };
        let none = Json::Null;
        let place = params.get("position").unwrap_or(&none);
        let at = open.document.offset(place) as u32;
        let end = |key| {
            open.document
                .offset(params.at(&["range", key]).unwrap_or(&none)) as u32
        };
        let range = (end("start"), end("end"));
        match method {
            "textDocument/hover" => Ok(self.hover(&path, at, host).unwrap_or(Json::Null)),
            "textDocument/definition" => {
                let found = self.definition(&path, at, host);
                Ok(found.unwrap_or(Json::Null))
            }
            "textDocument/references" => {
                let own = params.at(&["context", "includeDeclaration"]);
                let own = own.and_then(Json::bool).unwrap_or(true);
                Ok(self.references(&path, at, own, host))
            }
            "textDocument/documentHighlight" => {
                Ok(self.highlights(&path, at, host).unwrap_or(Json::Null))
            }
            "textDocument/prepareRename" => {
                let what = self.nameable(&path, at, host);
                what.map(|n| n.0).map_err(|text| (REFUSED, text))
            }
            "textDocument/rename" => {
                let name = params.text_at(&["newName"]).unwrap_or_default();
                let edit = self.rename(&path, at, name, host);
                edit.map_err(|text| (REFUSED, text))
            }
            "textDocument/documentSymbol" => Ok(self.symbols(&path, host).unwrap_or(Json::Null)),
            "textDocument/completion" => {
                let found = self.complete(&path, at, params, host);
                Ok(found.unwrap_or(Json::Null))
            }
            "textDocument/signatureHelp" => {
                Ok(self.signatures(&path, at, host).unwrap_or(Json::Null))
            }
            "textDocument/semanticTokens/full" => {
                Ok(self.colors(&path, host).unwrap_or(Json::Null))
            }
            "textDocument/inlayHint" => Ok(self.hints(&path, range, host)),
            "textDocument/codeAction" => Ok(self.actions(&path, range, host)),
            _ => Ok(self.format(method, &path, at, range, params, host)),
        }
    }
    pub(crate) fn document(&self, path: &str) -> Option<&Document> {
        Some(&self.files.open.get(path)?.document)
    }
    fn hover(&mut self, path: &str, at: u32, host: &mut dyn Host) -> Option<Json> {
        let mut view = self.view(path, Part::Touching(at, at), host)?;
        let (start, end, about) = view.hover(at)?;
        let text = answers::hover(&about, &self.files, |s| line_of(view.text_of(&s.path), s));
        Some(object! {
            "contents": answers::markdown(text),
            "range": self.document(path)?.range(start, end),
        })
    }
    fn definition(&mut self, path: &str, at: u32, host: &mut dyn Host) -> Option<Json> {
        let mut view = self.view(path, Part::Touching(at, at), host)?;
        let spot = view.definition(at)?;
        let text = view.text_of(&spot.path).unwrap_or_default();
        let document = Document::new(text.to_string());
        Some(vec![answers::location(&self.files, &spot, &document)].into())
    }
    fn symbols(&mut self, path: &str, host: &mut dyn Host) -> Option<Json> {
        // Nothing has to be checked for the tree.
        let view = self.view(path, Part::Touching(0, 0), host)?;
        let all = view.outline();
        let open = self.files.open.get(path)?;
        Some(match self.knows_trees {
            true => answers::symbols(&all, &open.document),
            false => answers::flat_symbols(&all, &open.document, &open.uri),
        })
    }
    fn signatures(&mut self, path: &str, at: u32, host: &mut dyn Host) -> Option<Json> {
        let found = self.ask(path, host, |s, r| s.signatures(r, at))??;
        let mut texts = Texts::default();
        for s in found.list.iter().filter_map(|s| s.about.declared.as_ref()) {
            self.add_text(&mut texts, &s.path, host);
        }
        let line = |s: &Spot| {
            let open = self.document(&s.path).or_else(|| texts.0.get(&*s.path));
            open.map_or(0, |d| d.line_of(s.start as usize))
        };
        Some(answers::signatures(&found, &self.files, line))
    }
    fn colors(&mut self, path: &str, host: &mut dyn Host) -> Option<Json> {
        let view = self.view(path, Part::All, host)?;
        Some(answers::colors(&view.colors(), self.document(path)?))
    }
    fn hints(&mut self, path: &str, (start, end): (u32, u32), host: &mut dyn Host) -> Json {
        let (types, parameters) = (self.settings.shows_types, self.settings.shows_parameters);
        let mut out = Vec::new();
        if (types || parameters)
            && let Some(mut view) = self.view(path, Part::Touching(start, end), host)
            && let Some(document) = self.document(path)
        {
            let all = view.hints();
            let wanted = all.iter().filter(|h| {
                let is_on = if h.is_type { types } else { parameters };
                is_on && (start..=end).contains(&h.at)
            });
            out.extend(wanted.map(|h| answers::hint(h, document)));
        }
        out.into()
    }
    fn actions(&mut self, path: &str, range: (u32, u32), host: &mut dyn Host) -> Json {
        if self.diagnostics.outdated.contains(path) {
            self.check(path, host);
        }
        let list = self.diagnostics.of(path);
        let mut texts = Texts::default();
        for (s, _) in list
            .iter()
            .flat_map(|r| r.fixes.iter().chain(r.related.iter()))
        {
            self.add_text(&mut texts, &s.path, host);
        }
        diagnostics::fixes(list, path, range, &self.files, &texts)
    }

    // Completion.

    fn complete(
        &mut self,
        path: &str,
        at: u32,
        params: &Json,
        host: &mut dyn Host,
    ) -> Option<Json> {
        let text = self.document(path)?.text.clone();
        if let Some(files) = file_place(&text, at) {
            return Some(self.file_names(path, &files, host));
        }
        let typed = params.text_at(&["context", "triggerCharacter"]);
        // These two are only for the names of files.
        if matches!(typed, Some("\"" | "/")) {
            return None;
        }
        let found = self.ask(path, host, |s, r| s.suggest(r, &text, at))??;
        // A character that is part of the next word anyway should not accept a name.
        let commit = match typed {
            Some(" " | "[" | "(") => Commit::Never,
            _ => self.settings.commit,
        };
        self.lists += 1;
        let items = answers::items(&found, self.lists, commit);
        self.offered = Some((self.lists, found));
        Some(items)
    }
    /// Adds what is known about a name of the newest list. The editor can still ask about an older one.
    fn resolve(&mut self, item: &Json) -> Json {
        let (Some((code, more)), Json::Object(members)) = (self.explain(item), item) else {
            return item.clone();
        };
        let kept = members.iter().filter(|m| m.0 != "detail").cloned();
        let out = Json::Object(kept.collect()).with("detail", code);
        out.with("documentation", answers::markdown(more))
    }
    fn explain(&mut self, item: &Json) -> Option<(String, String)> {
        let (serial, index) = item.text_at(&["data"])?.split_once(':')?;
        let (serial, index): (usize, usize) = (serial.parse().ok()?, index.parse().ok()?);
        let (_, found) = self.offered.as_mut().filter(|o| o.0 == serial)?;
        let about = found.explain(index)?;
        let line = |s: &Spot| line_of(found.text_of(&s.path), s);
        let more = answers::details(&about, &self.files, line);
        Some((about.code.to_string(), more))
    }
    fn file_names(&mut self, path: &str, files: &slag::editor::Files, host: &mut dyn Host) -> Json {
        let request = self.request(path, host);
        let own = [folder_of(path)];
        let others = request.search.iter().map(|s| s.as_str());
        let mut out: Vec<Json> = Vec::new();
        let mut seen: Vec<String> = Vec::new();
        let Some(document) = self.document(path) else {
            return out.into();
        };
        let range = document.range(files.start, files.end);
        for folder in own.into_iter().chain(others) {
            let folder = normal(&format!("{folder}/{}", files.folder));
            let folder = folder.trim_end_matches('/');
            let mut inside = host.list(folder);
            inside.sort();
            for (name, is_folder) in inside {
                let place = format!("{folder}/{name}");
                let label = match (is_folder, files.is_include) {
                    (true, _) if !name.starts_with('.') => name.clone(),
                    (false, true) if is_source(&name) => name.clone(),
                    (false, false) => match name.strip_suffix(".slang") {
                        // A dot in the name of a module leads to a folder.
                        Some(stem) if !stem.contains('.') => stem.replace('-', "_"),
                        _ => continue,
                    },
                    _ => continue,
                };
                if place == path || seen.contains(&label) {
                    continue;
                }
                let ending = if is_folder { "" } else { files.closing };
                out.push(answers::file_item(
                    &label,
                    self.files.short(&place),
                    is_folder,
                    range.clone(),
                    format!("{label}{ending}"),
                ));
                seen.push(label);
            }
        }
        out.into()
    }

    // Formatting.

    fn format(
        &self,
        method: &str,
        path: &str,
        at: u32,
        range: (u32, u32),
        params: &Json,
        host: &mut dyn Host,
    ) -> Json {
        let Some(document) = self.document(path) else {
            return Json::Null;
        };
        let line = |at: u32| document.line_of(at as usize);
        let whole = Task {
            lines: None,
            end: document.text.len(),
            moves_lines: true,
        };
        let task = match method {
            "textDocument/formatting" => whole,
            _ if !self.settings.formats => return Json::Null,
            "textDocument/rangeFormatting" => Task {
                lines: Some((line(range.0), line(range.1))),
                end: range.1 as usize,
                moves_lines: self.settings.range_moves_lines,
            },
            _ => {
                let start = document.start_of(line(at));
                let before = document.text[start..at as usize].trim_start();
                // The other colons stand in the middle of a line.
                if params.text_at(&["ch"]) == Some(":") && !before.starts_with("case ") {
                    return Json::Null;
                }
                Task {
                    lines: Some((line(at), line(at))),
                    end: at as usize,
                    moves_lines: self.settings.typing_moves_lines,
                }
            }
        };
        let edits = format::edits(path, document, task, &self.settings, host);
        let edits = edits.unwrap_or_default().into_iter();
        let edits = edits
            .map(|(a, b, text)| answers::text_edit(document, a as u32, b as u32, &text))
            .collect::<Vec<_>>();
        edits.into()
    }
}

fn is_request(message: &Json) -> bool {
    message.get("id").is_some() && message.get("method").is_some()
}

fn failure(id: &Json, code: i32, text: &str) -> String {
    let error = object! { "code": Json::Number(code.into()), "message": text };
    object! { "jsonrpc": "2.0", "id": id.clone(), "error": error }.to_string()
}

/// The path that something in a message is about.
fn path_in(json: &Json) -> Option<String> {
    Some(normal(&path_of(json.text_at(&["uri"])?)))
}

/// A path without a step that leads back or nowhere, which is how the compiler writes it.
fn normal(path: &str) -> String {
    let mut out: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "." => {}
            ".." if out.last().is_some_and(|p| !p.is_empty() && *p != "..") => {
                out.pop();
            }
            // Only the first one says that the path starts at the root.
            "" if !out.is_empty() => {}
            _ => out.push(part),
        }
    }
    match out.as_slice() {
        [""] => "/".into(),
        _ => out.join("/"),
    }
}

/// The line of a place in a text, counted from 0.
fn line_of(text: Option<&str>, spot: &Spot) -> usize {
    let before = text.and_then(|t| t.get(..spot.start as usize));
    before.map_or(0, |t| t.matches('\n').count())
}
