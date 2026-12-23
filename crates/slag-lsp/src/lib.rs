//! The language server `slagd`, without the process around it.
//!
//! An editor sends messages in JSON, and the server answers with messages. A program gives it a [`Host`] for everything else, so the same server runs in a browser and in tests.

mod answers;
mod diagnostics;
mod document;
mod files;
mod format;
mod json;
mod library;
mod names;
mod server;
mod settings;

pub use json::Json;
pub use server::Server;

/// The machine, as the server sees it.
pub trait Host {
    /// The text of a file, or `None` when there is none.
    fn read(&mut self, path: &str) -> Option<String>;
    /// A name that is the same for all paths that lead to the same file.
    fn identity(&mut self, path: &str) -> String;
    /// The names of what is in a folder, each with whether it is a folder itself.
    fn list(&mut self, folder: &str) -> Vec<(String, bool)>;
    /// What a program answers to a text, or `None` when there is no such program or it fails.
    fn run(&mut self, program: &str, args: &[String], folder: &str, text: &str) -> Option<String>;
}
