//! Paths as the host writes them, with `/` between their parts.
//!
//! Nothing here asks a file system. Two paths are the same when they are equal after `.` and `..` have been folded.

use slag_base::{List, Text};

pub(crate) fn is_absolute(path: &str) -> bool {
    path.starts_with('/') || path.as_bytes().get(1) == Some(&b':')
}

/// Folds `.`, `..` and empty parts.
pub(crate) fn normal(path: &str) -> Text {
    let mut parts: List<&str> = List::new();
    for p in path.split('/') {
        match p {
            "" | "." => {}
            ".." if parts.last().is_some_and(|&l| l != "..") => _ = parts.pop(),
            p => parts.push(p),
        }
    }
    let mut out = Text::new();
    if path.starts_with('/') {
        out.push_str("/");
    }
    for (i, p) in parts.iter().enumerate() {
        if i > 0 {
            out.push_str("/");
        }
        out.push_str(p);
    }
    out
}

/// The path of `to` as seen from the folder `dir`. An empty folder is the one in which the host works.
pub(crate) fn join(dir: &str, to: &str) -> Text {
    if dir.is_empty() || is_absolute(to) {
        return normal(to);
    }
    let mut out = Text::from(dir);
    out.push_str("/");
    out.push_str(to);
    normal(&out)
}

/// The folder of a file.
pub(crate) fn folder(path: &str) -> &str {
    match path.rfind('/') {
        Some(0) => "/",
        Some(at) => &path[..at],
        None => "",
    }
}

/// Whether the source is written in a Markdown file.
pub(crate) fn is_markdown(path: &str) -> bool {
    path.ends_with(".md")
}

/// The name of a file without its folder and its last extension.
pub(crate) fn stem(path: &str) -> &str {
    let path = path.strip_suffix(".md").unwrap_or(path);
    let name = path.rsplit('/').next().unwrap_or(path);
    match name.rfind('.') {
        Some(at) if at > 0 => &name[..at],
        _ => name,
    }
}

pub(crate) fn extension(path: &str) -> &str {
    let name = path.rsplit('/').next().unwrap_or(path);
    name.rfind('.').map_or("", |at| &name[at + 1..])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_are_folded() {
        assert_eq!(normal("a/./b//../c").as_str(), "a/c");
        assert_eq!(normal("../a/../../b").as_str(), "../../b");
        assert_eq!(normal("/a/../b").as_str(), "/b");
    }

    #[test]
    fn a_file_is_found_from_the_folder_of_another() {
        assert_eq!(
            join(folder("shaders/main.slang"), "../lib/a.slang").as_str(),
            "lib/a.slang"
        );
        assert_eq!(join(folder("main.slang"), "a.slang").as_str(), "a.slang");
        assert_eq!(join("shaders", "/abs/a.slang").as_str(), "/abs/a.slang");
    }

    #[test]
    fn a_name_has_a_stem_and_an_extension() {
        assert_eq!(
            (stem("x/a.b.slang"), extension("x/a.b.slang")),
            ("a.b", "slang")
        );
        assert_eq!((stem("x/a"), extension("x.y/a")), ("a", ""));
    }
}
