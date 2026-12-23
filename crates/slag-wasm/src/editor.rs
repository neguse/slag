//! The language server for an editor in a page.
//!
//! The module imports nothing, so the server cannot ask the page for a file in the middle of an answer.
//! It answers with the files that it has, and lists those that it has looked for in vain.

use slag_capi::slag_str;
use slag_lsp::{Host, Json, Server};
use std::collections::{BTreeMap, BTreeSet};

/// The files that the page has provided. `None` stands for a file that does not exist.
#[derive(Default)]
struct Pages {
    files: BTreeMap<String, Option<String>>,
    /// What the server has looked for and the page has not said anything about.
    missing: BTreeSet<String>,
}

impl Host for Pages {
    fn read(&mut self, path: &str) -> Option<String> {
        match self.files.get(path) {
            Some(text) => text.clone(),
            None => {
                self.missing.insert(path.to_string());
                None
            }
        }
    }
    fn identity(&mut self, path: &str) -> String {
        match self.files.get(path) {
            Some(Some(_)) => path.to_string(),
            _ => String::new(),
        }
    }
    fn list(&mut self, folder: &str) -> Vec<(String, bool)> {
        let mut out: BTreeSet<(String, bool)> = BTreeSet::new();
        for (path, text) in &self.files {
            // `/work` is not the start of `/workshop/a.slang`.
            let rest = path.strip_prefix(folder.trim_end_matches('/'));
            let rest = rest.and_then(|p| p.strip_prefix('/'));
            if let (Some(rest), Some(_)) = (rest, text) {
                let (name, is_folder) = match rest.split_once('/') {
                    Some((name, _)) => (name, true),
                    None => (rest, false),
                };
                out.insert((name.to_string(), is_folder));
            }
        }
        out.into_iter().collect()
    }
    fn run(&mut self, _: &str, _: &[String], _: &str, _: &str) -> Option<String> {
        None
    }
}

/// A server with its files, and the text that it has answered last.
#[derive(Default)]
pub struct Editor {
    server: Server,
    pages: Pages,
    said: String,
}

impl Editor {
    fn set(&mut self, path: String, content: Option<String>) {
        let is_there = content.is_some();
        self.pages.missing.remove(&path);
        let old = self.pages.files.insert(path.clone(), content);
        let was_there = is_there && old.is_some_and(|t| t.is_some());
        self.server.changed(&path, was_there, &mut self.pages);
    }
    /// `{"messages": [...], "missing": [...], "isBehind": ...}`, which stays until the next call.
    fn answer(&mut self, messages: Vec<String>) -> slag_str {
        let missing = self.pages.missing.iter();
        let missing = missing.map(|p| Json::from(p.as_str()).to_string());
        let missing: Vec<String> = missing.collect();
        self.said = format!(
            "{{\"messages\":[{}],\"missing\":[{}],\"isBehind\":{}}}",
            messages.join(","),
            missing.join(","),
            self.server.is_behind()
        );
        slag_str {
            data: self.said.as_ptr().cast(),
            size: self.said.len(),
        }
    }
}

/// The functions here, in the form that the interface of the module has for those of `slag.h`.
pub fn functions() -> [String; 5] {
    [
        r#""slag_wasm_editor_create":[[],"*slag_wasm_editor"]"#,
        r#""slag_wasm_editor_provide":[["&slag_wasm_editor","slag_str","slag_str"],"void"]"#,
        r#""slag_wasm_editor_provide_absent":[["&slag_wasm_editor","slag_str"],"void"]"#,
        r#""slag_wasm_editor_send":[["&slag_wasm_editor","slag_str"],"slag_str"]"#,
        r#""slag_wasm_editor_idle":[["&slag_wasm_editor"],"slag_str"]"#,
    ]
    .map(String::from)
}

/// # Safety
/// The text can be read.
unsafe fn text(s: slag_str) -> String {
    if s.data.is_null() {
        return String::new();
    }
    let bytes = unsafe { core::slice::from_raw_parts(s.data.cast(), s.size) };
    String::from_utf8_lossy(bytes).into_owned()
}

/// An editor lives as long as the module, because every one gets a module of its own.
#[unsafe(no_mangle)]
pub extern "C" fn slag_wasm_editor_create() -> *mut Editor {
    Box::into_raw(Box::default())
}

/// Provides a file, or replaces the one with the same path.
///
/// # Safety
/// The editor is one from [`slag_wasm_editor_create`], and the texts can be read.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn slag_wasm_editor_provide(
    editor: *mut Editor,
    path: slag_str,
    content: slag_str,
) {
    unsafe { (*editor).set(text(path), Some(text(content))) }
}

/// Says that there is no file with this path, or not any more.
///
/// # Safety
/// As for [`slag_wasm_editor_provide`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn slag_wasm_editor_provide_absent(editor: *mut Editor, path: slag_str) {
    unsafe { (*editor).set(text(path), None) }
}

/// Handles a message of the protocol.
///
/// # Safety
/// As for [`slag_wasm_editor_provide`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn slag_wasm_editor_send(editor: *mut Editor, message: slag_str) -> slag_str {
    let editor = unsafe { &mut *editor };
    editor.server.push(&unsafe { text(message) });
    let mut messages = Vec::new();
    while editor.server.has_work() {
        messages.extend(editor.server.work(&mut editor.pages));
    }
    editor.answer(messages)
}

/// Looks for mistakes in one open file, which takes longer than an answer.
///
/// # Safety
/// The editor is one from [`slag_wasm_editor_create`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn slag_wasm_editor_idle(editor: *mut Editor) -> slag_str {
    let editor = unsafe { &mut *editor };
    let messages = editor.server.idle(&mut editor.pages);
    editor.answer(messages)
}
