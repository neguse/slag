//! The files of the editor and those of the machine, as the compiler asks for them.

use crate::Host;
use crate::document::Document;
use crate::json::Json;
use slag::{Missing, Session};
use std::collections::{BTreeMap, VecDeque};

/// More folders than this are not searched, because every import looks into each of them.
const MOST_FOLDERS: usize = 5_000;

/// The endings of files that hold sources.
const ENDINGS: [&str; 9] = [
    "slang", "slangh", "hlsl", "hlsli", "glsl", "glsli", "h", "inc", "fxh",
];

/// A file that is open in the editor.
pub struct Open {
    /// As the editor writes it, which is how it wants to read it.
    pub uri: String,
    pub document: Document,
    /// The number that the editor gives to the text.
    pub version: Json,
    /// The name of the file on the machine, whatever path leads to it.
    pub identity: String,
}

#[derive(Default)]
pub struct Files {
    /// By path. An open file is what the editor has, even when the disk has something else.
    pub open: BTreeMap<String, Open>,
    /// The folders that the editor shows, in its order.
    pub roots: Vec<String>,
    /// The folders with sources in them, once they are known.
    folders: Option<Vec<String>>,
}

impl Files {
    /// The files on the disk can be others than before.
    pub fn refresh(&mut self) {
        self.folders = None;
    }
    /// Gives the first of the files that exists for each name that is missing.
    pub fn fetch(&self, session: &mut Session, missing: &[Missing], host: &mut dyn Host) {
        for m in missing {
            for c in m.candidates.iter() {
                if let Some((text, identity)) = self.read(c, host) {
                    session.provide(c, &identity, &text);
                    break;
                }
                session.provide_absent(c);
            }
        }
    }
    /// The text of a file with the name that all paths to it share.
    pub fn read(&self, path: &str, host: &mut dyn Host) -> Option<(String, String)> {
        if let Some(open) = self.open.get(path) {
            return Some((open.document.text.clone(), open.identity.clone()));
        }
        // Whatever is relative here would depend on where the server was started.
        if !is_absolute(path) {
            return None;
        }
        let text = host.read(path)?;
        let identity = host.identity(path);
        let mut others = self.open.values();
        // The same file can be open under another path.
        match others.find(|o| !identity.is_empty() && o.identity == identity) {
            Some(open) => Some((open.document.text.clone(), identity)),
            None => Some((text, identity)),
        }
    }
    /// All folders of the editor in which a source could be, from the outside in.
    pub fn folders(&mut self, host: &mut dyn Host) -> &[String] {
        self.folders.get_or_insert_with(|| {
            let mut out = Vec::new();
            for root in &self.roots {
                search(root, host, &mut out);
            }
            out
        })
    }
    /// A path as somebody who works in the folder of the editor would say it.
    pub fn short<'a>(&self, path: &'a str) -> &'a str {
        let rest = |root: &String| path.strip_prefix(root.as_str())?.strip_prefix('/');
        self.roots.iter().find_map(rest).unwrap_or(path)
    }
    pub fn uri(&self, path: &str) -> String {
        match self.open.get(path) {
            Some(open) => open.uri.clone(),
            None => crate::document::uri_of(path),
        }
    }
}

pub fn is_absolute(path: &str) -> bool {
    path.starts_with('/') || path.as_bytes().get(1) == Some(&b':')
}

/// The folder of a file, without its last `/`.
pub fn folder_of(path: &str) -> &str {
    path.rfind('/').map_or("", |at| &path[..at])
}

pub fn is_source(name: &str) -> bool {
    let ending = name.rsplit_once('.').map(|n| n.1.to_ascii_lowercase());
    ending.is_some_and(|e| ENDINGS.contains(&e.as_str()))
}

/// Adds the folders in and under one that lead to sources.
fn search(root: &str, host: &mut dyn Host, out: &mut Vec<String>) {
    struct Folder {
        path: String,
        above: usize,
        has_sources: bool,
    }
    let mut all = vec![Folder {
        path: root.to_string(),
        above: 0,
        has_sources: true,
    }];
    let mut open = VecDeque::from([0]);
    while let Some(at) = open.pop_front() {
        let mut inside = host.list(&all[at].path);
        // The machine lists them in any order.
        inside.sort();
        // Programs mark the folders that they fill for themselves.
        if at > 0 && inside.iter().any(|(name, _)| name == "CACHEDIR.TAG") {
            continue;
        }
        if inside
            .iter()
            .any(|(name, is_dir)| !is_dir && is_source(name))
        {
            let mut up = at;
            while !all[up].has_sources {
                all[up].has_sources = true;
                up = all[up].above;
            }
        }
        for (name, is_folder) in inside {
            let is_hidden = name.starts_with('.') || name == "node_modules";
            if is_folder && !is_hidden && all.len() < MOST_FOLDERS {
                open.push_back(all.len());
                all.push(Folder {
                    path: format!("{}/{name}", all[at].path),
                    above: at,
                    has_sources: false,
                });
            }
        }
    }
    let found = all.into_iter().filter(|f| f.has_sources).map(|f| f.path);
    for path in found {
        if !out.contains(&path) {
            out.push(path);
        }
    }
}
