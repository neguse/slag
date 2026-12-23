//! Where a name is used, and how it gets another one.

use crate::Host;
use crate::answers;
use crate::document::Document;
use crate::files::is_source;
use crate::json::{Json, object};
use crate::server::Server;
use slag::editor::{Part, Spot};

/// More files than this are not looked at for one name.
const MOST_FILES: usize = 2_000;

impl Server {
    /// The places in all files of the editor that mean the same as the one at the cursor, by file.
    fn uses(&mut self, path: &str, at: u32, host: &mut dyn Host) -> Option<(Spot, Vec<Spot>)> {
        let mut view = self.view(path, Part::All, host)?;
        let (of, is_shared) = view.declaration(at)?;
        let mut out = view.uses(&of).to_vec();
        if !is_shared {
            return Some((of, out));
        }
        let text = view.text_of(&of.path)?;
        let word = text.get(of.start as usize..of.end as usize)?.to_string();
        for file in self.with_word(&word, host) {
            if file != path
                && let Some(mut view) = self.view(&file, Part::All, host)
            {
                out.extend(view.uses(&of).iter().cloned());
            }
        }
        Some((of, out))
    }
    /// The files in the folders of the editor that have a word somewhere.
    fn with_word(&mut self, word: &str, host: &mut dyn Host) -> Vec<String> {
        let mut all: Vec<String> = self.files.open.keys().cloned().collect();
        for folder in self.files.folders(host).to_vec() {
            let mut inside = host.list(&folder);
            inside.sort();
            for (name, is_folder) in inside {
                let path = format!("{folder}/{name}");
                if !is_folder && is_source(&name) && !all.contains(&path) {
                    all.push(path);
                }
            }
            if all.len() > MOST_FILES {
                break;
            }
        }
        all.retain(|p| {
            let text = self.files.read(p, host);
            text.is_some_and(|(text, _)| has_word(&text, word))
        });
        all
    }
    pub(crate) fn references(
        &mut self,
        path: &str,
        at: u32,
        with_declaration: bool,
        host: &mut dyn Host,
    ) -> Json {
        let Some((of, all)) = self.uses(path, at, host) else {
            return Json::Null;
        };
        let wanted = all.iter().filter(|s| with_declaration || **s != of);
        let mut out = Vec::new();
        for s in wanted {
            if let Some(document) = self.text_of(&s.path, host) {
                out.push(answers::location(&self.files, s, &document));
            }
        }
        out.into()
    }
    pub(crate) fn highlights(&mut self, path: &str, at: u32, host: &mut dyn Host) -> Option<Json> {
        let mut view = self.view(path, Part::All, host)?;
        let (of, _) = view.declaration(at)?;
        let document = self.document(path)?;
        let one = |s: &Spot| object! { "range": document.range(s.start, s.end) };
        let all: Vec<Json> = view.uses(&of).iter().map(one).collect();
        Some(all.into())
    }
    fn text_of(&self, path: &str, host: &mut dyn Host) -> Option<Document> {
        if let Some(document) = self.document(path) {
            return Some(document.clone());
        }
        Some(Document::new(self.files.read(path, host)?.0))
    }
    /// The range of the name at the cursor, if it can have another one, and the place where it is declared.
    pub(crate) fn nameable(
        &mut self,
        path: &str,
        at: u32,
        host: &mut dyn Host,
    ) -> Result<(Json, Spot), String> {
        let none = || "nothing that this program declares has its name here".to_string();
        let view = self.view(path, Part::All, host).ok_or_else(none)?;
        let document = self.document(path).ok_or_else(none)?;
        let (start, end) = word_at(&document.text, at as usize).ok_or_else(none)?;
        let word = &document.text[start..end];
        let (of, _) = view.declaration(at).ok_or_else(none)?;
        let text = view.text_of(&of.path).unwrap_or_default();
        if text.get(of.start as usize..of.end as usize) != Some(word) {
            // Such as a constructor, which is called by the name of its type.
            return Err(format!("'{word}' is declared without this name"));
        }
        Ok((document.range(start as u32, end as u32), of))
    }
    /// The edits that give a new name to what stands at the cursor, everywhere.
    ///
    /// They are tried out first. A name that hides another one, or a member that an interface asks for, would break the program.
    pub(crate) fn rename(
        &mut self,
        path: &str,
        at: u32,
        name: &str,
        host: &mut dyn Host,
    ) -> Result<Json, String> {
        if !is_name(name) {
            return Err(format!("'{name}' is not a name"));
        }
        self.nameable(path, at, host)?;
        let Some((of, all)) = self.uses(path, at, host) else {
            return Err("the program does not declare this".into());
        };
        let own = self.text_of(&of.path, host).unwrap_or_default();
        let old = own.text.get(of.start as usize..of.end as usize);
        let old = old.unwrap_or_default().to_string();
        let mut files: Vec<Changed> = Vec::new();
        for s in all {
            let known = files.iter().position(|f| f.path == s.path.as_str());
            let at = match known {
                Some(at) => at,
                None => {
                    let document = self.text_of(&s.path, host);
                    files.push(Changed {
                        path: s.path.to_string(),
                        document: document.ok_or_else(|| format!("'{}' cannot be read", s.path))?,
                        edits: Vec::new(),
                    });
                    files.len() - 1
                }
            };
            let text = &files[at].document.text;
            let written = text.get(s.start as usize..s.end as usize);
            let new = replacement(written.unwrap_or_default(), &old, name)?;
            files[at].edits.push((s, new));
        }
        self.try_out(&files, &of, name, host)?;
        let changes = files.iter().map(|f| {
            let edits = f.edits.iter();
            let edits = edits.map(|(s, new)| answers::text_edit(&f.document, s.start, s.end, new));
            let edits: Vec<Json> = edits.collect();
            (self.files.uri(&f.path), Json::List(edits))
        });
        Ok(object! { "changes": Json::Object(changes.collect()) })
    }
    /// Checks that the program means the same with another name.
    fn try_out(
        &mut self,
        files: &[Changed],
        of: &Spot,
        name: &str,
        host: &mut dyn Host,
    ) -> Result<(), String> {
        let own = files.iter().find(|f| f.path == of.path.as_str());
        let new_of = own.and_then(|f| {
            f.after()
                .into_iter()
                .zip(&f.edits)
                .find(|(_, e)| e.0 == *of)
        });
        let new_of = new_of.map_or_else(|| of.clone(), |(new, _)| new);
        let mut before = Vec::new();
        for f in files {
            before.push(self.errors(&f.path, host).len());
        }
        let texts = files.iter().map(|f| (f.path.clone(), f.text())).collect();
        let mut overlay = Overlay { texts, host };
        // The open texts would win over those of the host.
        let open = std::mem::take(&mut self.files.open);
        self.session.forget();
        let mut problem = None;
        for (f, before) in files.iter().zip(before) {
            let errors = self.errors(&f.path, &mut overlay);
            if errors.len() > before {
                problem = Some(errors.into_iter().next().unwrap_or_default());
                break;
            }
            let view = self.view(&f.path, Part::All, &mut overlay);
            let found = view.map(|mut v| v.uses(&new_of).to_vec());
            if found.is_some_and(|found| found != f.after()) {
                problem = Some(format!("'{name}' means something else there"));
                break;
            }
        }
        self.files.open = open;
        self.session.forget();
        match problem {
            Some(p) => Err(format!("the new name would break '{}': {p}", of.path)),
            None => Ok(()),
        }
    }
    fn errors(&mut self, path: &str, host: &mut dyn Host) -> Vec<String> {
        let reports = self
            .ask(path, host, |s, r| s.reports(r))
            .unwrap_or_default();
        let is_error = |r: &&slag::editor::Report| r.severity == slag::base::Severity::Error;
        let errors = reports.list.iter().filter(is_error);
        errors.map(|r| r.text.to_string()).collect()
    }
}

/// A file in which names get another text, each with its place in the old one.
struct Changed {
    path: String,
    document: Document,
    /// In the order of the file.
    edits: Vec<(Spot, String)>,
}

impl Changed {
    fn text(&self) -> String {
        let mut out = self.document.text.clone();
        for (s, new) in self.edits.iter().rev() {
            out.replace_range(s.start as usize..s.end as usize, new);
        }
        out
    }
    /// Where the names stand after the change.
    fn after(&self) -> Vec<Spot> {
        let mut grown = 0;
        let one = |(s, new): &(Spot, String)| {
            let start = (i64::from(s.start) + grown) as u32;
            grown += new.len() as i64 - i64::from(s.end - s.start);
            Spot {
                path: s.path.clone(),
                start,
                end: start + new.len() as u32,
            }
        };
        self.edits.iter().map(one).collect()
    }
}

/// What a place gets when `old` is called `new`. The struct of an attribute has a longer name than the attribute.
fn replacement(written: &str, old: &str, new: &str) -> Result<String, String> {
    const ENDING: &str = "Attribute";
    if written == old {
        return Ok(new.to_string());
    }
    if old.strip_suffix(ENDING) != Some(written) {
        return Err(format!(
            "'{written}' means the same as '{old}' and would stay as it is"
        ));
    }
    match new.strip_suffix(ENDING).filter(|n| !n.is_empty()) {
        Some(short) => Ok(short.to_string()),
        None => Err(format!(
            "the name of an attribute has to end with '{ENDING}'"
        )),
    }
}

/// The machine with other texts in some files.
struct Overlay<'a> {
    texts: Vec<(String, String)>,
    host: &'a mut dyn Host,
}

impl Host for Overlay<'_> {
    fn read(&mut self, path: &str) -> Option<String> {
        let own = self.texts.iter().find(|t| t.0 == path);
        own.map(|t| t.1.clone()).or_else(|| self.host.read(path))
    }
    fn identity(&mut self, path: &str) -> String {
        self.host.identity(path)
    }
    fn list(&mut self, folder: &str) -> Vec<(String, bool)> {
        self.host.list(folder)
    }
    fn run(&mut self, _: &str, _: &[String], _: &str, _: &str) -> Option<String> {
        None
    }
}

fn is_letter(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn is_name(text: &str) -> bool {
    !text.starts_with(|c: char| c.is_ascii_digit())
        && !text.is_empty()
        && text.chars().all(is_letter)
}

fn word_at(text: &str, at: usize) -> Option<(usize, usize)> {
    let start = text.get(..at)?.trim_end_matches(is_letter).len();
    let end = text.len() - text[at..].trim_start_matches(is_letter).len();
    (start < end).then_some((start, end))
}

fn has_word(text: &str, word: &str) -> bool {
    text.match_indices(word).any(|(at, _)| {
        !text[..at].ends_with(is_letter) && !text[at + word.len()..].starts_with(is_letter)
    })
}
