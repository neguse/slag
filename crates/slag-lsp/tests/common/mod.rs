//! An editor that talks to the server, and a machine that only exists in memory.

#![allow(dead_code, reason = "every test file uses another part")]

use slag_lsp::{Host, Json, Server};
use std::collections::BTreeMap;

/// Marks the cursor in a source.
pub const CURSOR: char = '¦';

#[derive(Default)]
pub struct Machine {
    pub files: BTreeMap<String, String>,
    /// What the only program on the machine answers. Without it there is none.
    pub formatter: Option<fn(&[String], &str) -> String>,
    pub reads: usize,
}

impl Host for Machine {
    fn read(&mut self, path: &str) -> Option<String> {
        self.reads += 1;
        self.files.get(path).cloned()
    }
    fn identity(&mut self, path: &str) -> String {
        let is_there = self.files.contains_key(path);
        if is_there {
            path.to_string()
        } else {
            String::new()
        }
    }
    fn list(&mut self, folder: &str) -> Vec<(String, bool)> {
        let mut out = Vec::new();
        for path in self.files.keys() {
            let Some(rest) = path.strip_prefix(folder).and_then(|p| p.strip_prefix('/')) else {
                continue;
            };
            let entry = match rest.split_once('/') {
                Some((inner, _)) => (inner.to_string(), true),
                None => (rest.to_string(), false),
            };
            if !out.contains(&entry) {
                out.push(entry);
            }
        }
        out
    }
    fn run(&mut self, _: &str, args: &[String], _: &str, text: &str) -> Option<String> {
        self.formatter.map(|f| f(args, text))
    }
}

pub struct Editor {
    /// The file that sources with a cursor become.
    pub main: &'static str,
    pub server: Server,
    pub machine: Machine,
    /// Messages of the server that no question has asked for.
    pub heard: Vec<Json>,
    next: usize,
    version: usize,
}

pub fn json(text: &str) -> Json {
    Json::parse(text).unwrap_or_else(|| panic!("not JSON: {text}"))
}

pub fn uri(path: &str) -> String {
    format!("file://{path}")
}

/// Takes the cursor out of a source, and gives its place as the protocol wants it.
pub fn cursor(source: &str) -> (String, String) {
    let at = source.find(CURSOR).expect("the source has no cursor");
    let line = source[..at].matches('\n').count();
    let start = source[..at].rfind('\n').map_or(0, |n| n + 1);
    let character = source[start..at].encode_utf16().count();
    let place = format!(r#"{{"line":{line},"character":{character}}}"#);
    (source.replacen(CURSOR, "", 1), place)
}

impl Editor {
    /// An editor that shows the folder `/work` with these files.
    pub fn new(files: &[(&str, &str)]) -> Editor {
        let mut editor = Editor::unstarted(files);
        editor.ask(
            "initialize",
            r#"{"capabilities":{"workspace":{"didChangeWatchedFiles":{"dynamicRegistration":true}}},"workspaceFolders":[{"uri":"file:///work","name":"work"}]}"#,
        );
        editor.tell("initialized", "{}");
        editor.heard.clear();
        editor
    }
    pub fn unstarted(files: &[(&str, &str)]) -> Editor {
        let files = files.iter().map(|(p, t)| (p.to_string(), t.to_string()));
        Editor {
            main: "/work/main.slang",
            server: Server::new(),
            machine: Machine {
                files: files.collect(),
                ..Machine::default()
            },
            heard: Vec::new(),
            next: 0,
            version: 0,
        }
    }
    /// Lets the server handle everything that waits. Gives the answer to a question if there is one.
    fn work(&mut self, id: usize) -> Option<Json> {
        let mut answer = None;
        while self.server.has_work() {
            for message in self.server.work(&mut self.machine) {
                let message = json(&message);
                let is_answer = message.get("method").is_none();
                match is_answer && message.get("id").and_then(Json::number) == Some(id) {
                    true => answer = Some(message),
                    false => self.heard.push(message),
                }
            }
        }
        answer
    }
    pub fn tell(&mut self, method: &str, params: &str) {
        let message = format!(r#"{{"jsonrpc":"2.0","method":"{method}","params":{params}}}"#);
        self.server.push(&message);
        self.work(usize::MAX);
    }
    /// Asks something, and gives the whole answer.
    pub fn ask_raw(&mut self, method: &str, params: &str) -> Json {
        self.next += 1;
        let id = self.next;
        let message =
            format!(r#"{{"jsonrpc":"2.0","id":{id},"method":"{method}","params":{params}}}"#);
        self.server.push(&message);
        self.work(id).expect("every question gets an answer")
    }
    pub fn ask(&mut self, method: &str, params: &str) -> Json {
        let answer = self.ask_raw(method, params);
        let result = answer.get("result").cloned();
        result.unwrap_or_else(|| panic!("{method}: {answer}"))
    }
    /// Asks and expects a refusal, whose words it gives.
    pub fn refused(&mut self, method: &str, params: &str) -> String {
        let answer = self.ask_raw(method, params);
        let text = answer.text_at(&["error", "message"]);
        text.unwrap_or_else(|| panic!("{answer}")).to_string()
    }
    pub fn open(&mut self, path: &str, text: &str) {
        let text = Json::from(text);
        let uri = uri(path);
        self.tell(
            "textDocument/didOpen",
            &format!(r#"{{"textDocument":{{"uri":"{uri}","languageId":"slang","version":1,"text":{text}}}}}"#),
        );
    }
    /// Replaces the whole text of an open file.
    pub fn write(&mut self, path: &str, text: &str) {
        let text = Json::from(text);
        self.change(path, &format!(r#"{{"text":{text}}}"#));
    }
    pub fn change(&mut self, path: &str, change: &str) {
        self.version += 1;
        let (uri, version) = (uri(path), self.version);
        self.tell(
            "textDocument/didChange",
            &format!(r#"{{"textDocument":{{"uri":"{uri}","version":{version}}},"contentChanges":[{change}]}}"#),
        );
    }
    /// Asks something about a place in a file.
    pub fn at(&mut self, method: &str, path: &str, place: &str) -> Json {
        self.ask(&format!("textDocument/{method}"), &about(path, place, ""))
    }
    /// Opens a source, and asks something about its cursor.
    pub fn at_cursor(&mut self, method: &str, source: &str) -> Json {
        let (text, place) = cursor(source);
        self.open(self.main, &text);
        self.at(method, self.main, &place)
    }
    pub fn hover(&mut self, source: &str) -> String {
        let answer = self.at_cursor("hover", source);
        let text = answer.text_at(&["contents", "value"]);
        text.unwrap_or("nothing").to_string()
    }
    /// The names in the list for the cursor.
    pub fn names(&mut self, source: &str) -> Vec<String> {
        let answer = self.at_cursor("completion", source);
        let labels = answer.list().iter().filter_map(|i| i.text_at(&["label"]));
        labels.map(str::to_string).collect()
    }
    /// Waits until the server has looked for mistakes. Gives those of a file, each as `line:code`.
    pub fn mistakes(&mut self, path: &str) -> Vec<String> {
        self.wait();
        let uri = uri(path);
        let is_about = |m: &&Json| m.text_at(&["params", "uri"]) == Some(&uri);
        let last = self.heard.iter().rev().find(is_about);
        let list = last.and_then(|m| m.at(&["params", "diagnostics"]));
        let one = |d: &Json| {
            let line = d.at(&["range", "start", "line"]).and_then(Json::number);
            let code = d.text_at(&["code"]).unwrap_or_default();
            format!("{}:{code}", line.unwrap_or_default() + 1)
        };
        list.map_or(Vec::new(), |l| l.list().iter().map(one).collect())
    }
    pub fn wait(&mut self) {
        while self.server.is_behind() {
            for message in self.server.idle(&mut self.machine) {
                self.heard.push(json(&message));
            }
        }
    }
    /// The settings of the user, as an object.
    pub fn choose(&mut self, settings: &str) {
        self.tell(
            "workspace/didChangeConfiguration",
            &format!(r#"{{"settings":{settings}}}"#),
        );
    }
    /// How often the server has said something of this kind.
    pub fn times(&self, method: &str) -> usize {
        let said = |m: &&Json| m.text_at(&["method"]) == Some(method);
        self.heard.iter().filter(said).count()
    }
}

/// The parameters of a question about a place, with more members at the end.
pub fn about(path: &str, place: &str, more: &str) -> String {
    let uri = uri(path);
    format!(r#"{{"textDocument":{{"uri":"{uri}"}},"position":{place}{more}}}"#)
}

/// The text after the edits for one file, which are given for the text before.
pub fn apply(text: &str, edits: &Json) -> String {
    let offset = |place: &Json| {
        let number = |key| place.get(key).and_then(Json::number).unwrap_or(0);
        let lines = text.split_inclusive('\n').take(number("line"));
        let start: usize = lines.map(str::len).sum();
        let units = text[start..].char_indices().scan(0, |n, (at, c)| {
            let here = *n;
            *n += c.len_utf16();
            Some((here, at))
        });
        let found = units.take_while(|u| u.0 <= number("character")).last();
        let end = text[start..].encode_utf16().count();
        match number("character") >= end {
            true => text.len(),
            false => start + found.map_or(0, |u| u.1),
        }
    };
    let mut all: Vec<(usize, usize, &str)> = Vec::new();
    for e in edits.list() {
        let end = |key| offset(e.at(&["range", key]).unwrap());
        all.push((end("start"), end("end"), e.text_at(&["newText"]).unwrap()));
    }
    all.sort();
    let mut out = text.to_string();
    for (start, end, new) in all.into_iter().rev() {
        out.replace_range(start..end, new);
    }
    out
}
