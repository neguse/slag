//! Repeats command lines of `slagc` and compares what comes out with what came out on the desktop.
//!
//! A [`Case`] is a command line with everything that it read, and digests of everything that it wrote.
//! `slagc-record` makes one for each call while it does the work of `slagc`, so any script that calls `slagc` can produce cases.
//! A [`Bundle`] holds many of them in one file. It needs no other files, so it runs on a phone and in a browser too.

mod bundle;
mod heap;
mod host;

pub use bundle::{Bundle, Case, Digests, Read};
pub use heap::{largest, start_measuring};

use slag::base::digest::{Digest, digest};
use slag_cli::System;
use std::panic::{AssertUnwindSafe, catch_unwind};

/// Does what a command line asks, and remembers all of it.
pub struct Recorder<S> {
    /// Where files come from and output goes.
    pub system: S,
    pub reads: Vec<(String, Option<Vec<u8>>, String)>,
    out: Vec<u8>,
    error: String,
    files: Vec<(String, Digest)>,
}

impl<S: System> Recorder<S> {
    pub fn new(system: S) -> Self {
        Recorder {
            system,
            reads: Vec::new(),
            out: Vec::new(),
            error: String::new(),
            files: Vec::new(),
        }
    }
    /// Follows a command line and gives what came out.
    pub fn run(&mut self, args: &[String]) -> Digests {
        let exit = slag_cli::run(args, self);
        Digests {
            exit,
            out: digest(&self.out),
            error: digest(self.error.as_bytes()),
            files: std::mem::take(&mut self.files),
        }
    }
    /// What was printed, for a person who looks for a difference.
    pub fn printed(&self) -> (&[u8], &str) {
        (&self.out, &self.error)
    }
}

impl<S: System> System for Recorder<S> {
    fn read(&mut self, path: &str) -> Option<Vec<u8>> {
        let bytes = self.system.read(path);
        let identity = match bytes {
            Some(_) => self.system.identity(path),
            None => String::new(),
        };
        self.reads.push((path.into(), bytes.clone(), identity));
        bytes
    }
    fn identity(&mut self, path: &str) -> String {
        self.system.identity(path)
    }
    fn write(&mut self, path: &str, bytes: &[u8]) -> bool {
        self.files.push((path.into(), digest(bytes)));
        self.system.write(path, bytes)
    }
    fn print(&mut self, bytes: &[u8]) {
        self.out.extend(bytes);
        self.system.print(bytes);
    }
    fn print_error(&mut self, text: &str) {
        self.error.push_str(text);
        self.system.print_error(text);
    }
}

/// The files of a case, and nothing else.
struct Kept<'a> {
    bundle: &'a Bundle,
    case: &'a Case,
    /// A file that this machine asked for, and the desktop did not.
    unexpected: Option<String>,
}

impl System for Kept<'_> {
    fn read(&mut self, path: &str) -> Option<Vec<u8>> {
        let Some(r) = self.case.reads.iter().find(|r| r.path == path) else {
            self.unexpected.get_or_insert(path.into());
            return None;
        };
        Some(self.bundle.contents[r.content?].clone())
    }
    fn identity(&mut self, path: &str) -> String {
        let read = self.case.reads.iter().find(|r| r.path == path);
        read.map_or(String::new(), |r| format!("#{}", r.identity))
    }
    fn write(&mut self, _: &str, _: &[u8]) -> bool {
        true
    }
    fn print(&mut self, _: &[u8]) {}
    fn print_error(&mut self, _: &str) {}
}

impl Bundle {
    /// Runs a case and says what is different from the desktop.
    pub fn differences(&self, index: usize) -> Vec<String> {
        let case = &self.cases[index];
        let mut recorder = Recorder::new(Kept {
            bundle: self,
            case,
            unexpected: None,
        });
        let run = catch_unwind(AssertUnwindSafe(|| recorder.run(&case.args)));
        let Ok(found) = run else {
            return vec!["slag has panicked".into()];
        };
        let mut out = Vec::new();
        if let Some(path) = &recorder.system.unexpected {
            out.push(format!("it asks for '{path}'"));
        }
        let wanted = &case.wanted;
        if found.exit != wanted.exit {
            out.push(format!(
                "the exit code is {} instead of {}",
                found.exit, wanted.exit
            ));
        }
        if found.error != wanted.error {
            out.push("the messages differ".into());
        }
        if found.out != wanted.out {
            out.push("the output differs".into());
        }
        if found.files != wanted.files {
            out.push("the files differ".into());
        }
        out
    }
    /// What a case prints here.
    pub fn show(&self, index: usize) -> (Vec<u8>, String) {
        let case = &self.cases[index];
        let mut recorder = Recorder::new(Kept {
            bundle: self,
            case,
            unexpected: None,
        });
        recorder.run(&case.args);
        let (out, error) = recorder.printed();
        (out.to_vec(), error.to_string())
    }
}
