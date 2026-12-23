//! The messages that the editor shows in its files, and the edits that solve them.

use crate::document::Document;
use crate::files::Files;
use crate::json::{Json, object};
use slag::base::Severity;
use slag::editor::{Report, Reports};
use std::collections::{BTreeMap, BTreeSet};

/// Nobody reads more messages than this in one file. A broken file can have one for every line.
const MOST: usize = 1000;

/// What the compiler says about the open files.
#[derive(Default)]
pub struct Diagnostics {
    /// By the path of the open file from which the compiler started.
    found: BTreeMap<String, Reports>,
    /// Open files about which it could say something else by now.
    pub outdated: BTreeSet<String>,
    /// Files in which the editor shows something.
    shown: BTreeSet<String>,
}

impl Diagnostics {
    /// Notes that the text of a file is another one. Only open files are looked at by themselves.
    pub fn change(&mut self, path: &str, is_open: bool) {
        let uses = |r: &Reports| r.files.iter().any(|f| f.as_str() == path);
        let users = self.found.iter().filter(|(_, r)| uses(r));
        self.outdated.extend(users.map(|(p, _)| p.clone()));
        if is_open {
            self.outdated.insert(path.to_string());
        }
    }
    /// Takes over what the compiler says now, and gives the messages for the editor.
    pub fn put(&mut self, path: &str, new: Reports, files: &Files, texts: &Texts) -> Vec<Json> {
        self.outdated.remove(path);
        let old = self.found.insert(path.to_string(), new);
        self.publish(path, old, files, texts)
    }
    /// Forgets a file that the editor has closed.
    pub fn close(&mut self, path: &str, files: &Files, texts: &Texts) -> Vec<Json> {
        self.outdated.remove(path);
        let old = self.found.remove(path);
        self.publish(path, old, files, texts)
    }
    pub fn of(&self, path: &str) -> &[Report] {
        self.found.get(path).map_or(&[], |r| &r.list)
    }
    fn publish(
        &mut self,
        path: &str,
        old: Option<Reports>,
        files: &Files,
        texts: &Texts,
    ) -> Vec<Json> {
        let new = self.found.get(path);
        let all = old.iter().chain(new).flat_map(|r| r.list.iter());
        let mut touched: BTreeSet<&str> = all.map(|r| file_of(r, path)).collect();
        touched.insert(path);
        let mut out = Vec::new();
        for file in touched {
            let mut list: Vec<Json> = Vec::new();
            for (from, reports) in &self.found {
                let here = reports.list.iter().filter(|r| file_of(r, from) == file);
                for r in here {
                    if list.len() == MOST {
                        break;
                    }
                    let one = diagnostic(r, file, files, texts);
                    // Several files can include the one with the mistake.
                    if !list.contains(&one) {
                        list.push(one);
                    }
                }
            }
            let was_shown = self.shown.remove(file);
            if !list.is_empty() {
                self.shown.insert(file.to_string());
            }
            // An open file gets an answer also when there is nothing to say, because somebody may wait for it.
            if was_shown || !list.is_empty() || file == path {
                let open = files.open.get(file);
                let version = open.map_or(Json::Null, |o| o.version.clone());
                let mut params = object! { "uri": files.uri(file), "diagnostics": list };
                if version != Json::Null {
                    params = params.with("version", version);
                }
                out.push(params);
            }
        }
        out
    }
}

/// The file in which a message is shown. One without a place belongs to the file from which the compiler started.
fn file_of<'a>(r: &'a Report, start: &'a str) -> &'a str {
    r.at.as_ref().map_or(start, |s| &s.path)
}

/// The texts of files for which the editor gets places.
#[derive(Default)]
pub struct Texts(pub BTreeMap<String, Document>);

impl Texts {
    pub fn range(&self, files: &Files, path: &str, start: u32, end: u32) -> Json {
        let empty = Document::default();
        let open = files.open.get(path).map(|o| &o.document);
        let document = open.or_else(|| self.0.get(path)).unwrap_or(&empty);
        document.range(start, end)
    }
}

/// A message as an editor shows it.
pub fn diagnostic(r: &Report, file: &str, files: &Files, texts: &Texts) -> Json {
    let range = match &r.at {
        Some(s) => texts.range(files, file, s.start, s.end),
        None => texts.range(files, file, 0, 0),
    };
    let severity = match r.severity {
        Severity::Error => 1,
        Severity::Warning => 2,
        Severity::Note => 3,
    };
    let mut text = r.text.to_string();
    for help in r.help.iter() {
        text += &format!("\nhelp: {help}");
    }
    let related = r.related.iter().map(|(s, text)| {
        let place = object! {
            "uri": files.uri(&s.path),
            "range": texts.range(files, &s.path, s.start, s.end),
        };
        object! { "location": place, "message": text.as_str() }
    });
    let related: Vec<Json> = related.collect();
    let out = object! {
        "range": range,
        "severity": severity,
        "code": r.code.as_str(),
        "source": "slag",
        "message": text,
    };
    match related.is_empty() {
        true => out,
        false => out.with("relatedInformation", related),
    }
}

/// The edits that solve problems in a part of a file, in bytes.
pub fn fixes(
    list: &[Report],
    path: &str,
    (start, end): (u32, u32),
    files: &Files,
    texts: &Texts,
) -> Json {
    let touches = |r: &&Report| {
        let at = r.at.as_ref().filter(|s| s.path.as_str() == path);
        !r.fixes.is_empty() && at.is_some_and(|s| s.start <= end && start <= s.end)
    };
    let one = |r: &Report| {
        let mut changes: Vec<(String, Json)> = Vec::new();
        for (s, text) in r.fixes.iter() {
            let edit = object! {
                "range": texts.range(files, &s.path, s.start, s.end),
                "newText": text.as_str(),
            };
            let uri = files.uri(&s.path);
            match changes.iter_mut().find(|c| c.0 == uri) {
                Some((_, Json::List(edits))) => edits.push(edit),
                _ => changes.push((uri, Json::List(vec![edit]))),
            }
        }
        object! {
            "title": title(r),
            "kind": "quickfix",
            "diagnostics": vec![diagnostic(r, path, files, texts)],
            "isPreferred": true,
            "edit": object! { "changes": Json::Object(changes) },
        }
    };
    Json::List(list.iter().filter(touches).map(one).collect())
}

/// What an edit does, in the words of the message if it has some.
fn title(r: &Report) -> String {
    if let Some(help) = r.help.first() {
        let mut rest = help.chars();
        let first = rest.next().map(|c| c.to_ascii_uppercase());
        return first.into_iter().chain(rest).collect();
    }
    match &r.fixes[..] {
        [(_, text)] if text.trim().is_empty() => "Remove it".into(),
        [(s, text)] if s.start == s.end => format!("Insert '{}'", text.trim()),
        [(_, text)] => format!("Write '{}'", text.trim()),
        _ => "Solve the problem".into(),
    }
}
