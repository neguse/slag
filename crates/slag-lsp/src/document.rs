//! Texts, and how editors point into them.
//!
//! An editor counts lines from 0 and the units of UTF-16 in a line. The compiler counts bytes.

use crate::json::{Json, object};

/// The text of a file with the places where its lines start.
#[derive(Clone, Debug, Default)]
pub struct Document {
    pub text: String,
    lines: Vec<usize>,
}

impl Document {
    pub fn new(text: String) -> Document {
        let bytes = text.as_bytes();
        let mut lines = vec![0];
        for (i, &b) in bytes.iter().enumerate() {
            if b == b'\n' || b == b'\r' && bytes.get(i + 1) != Some(&b'\n') {
                lines.push(i + 1);
            }
        }
        Document { text, lines }
    }
    /// A line without its end.
    fn line(&self, number: usize) -> &str {
        let start = self.lines[number];
        let end = self.lines.get(number + 1).copied();
        let end = end.unwrap_or(self.text.len());
        self.text[start..end].trim_end_matches(['\n', '\r'])
    }
    /// The byte at a position. A position behind the end of a line or of the text means that end.
    pub fn offset(&self, position: &Json) -> usize {
        let number = |key| position.get(key).and_then(Json::number).unwrap_or(0);
        let (line, character) = (number("line"), number("character"));
        if line >= self.lines.len() {
            return self.text.len();
        }
        let mut units = 0;
        let text = self.line(line);
        let inside = text.char_indices().find(|(_, c)| {
            units += c.len_utf16();
            // A position in the middle of a character means the character.
            units > character
        });
        self.lines[line] + inside.map_or(text.len(), |(at, _)| at)
    }
    /// The number of the line with a byte, counted from 0.
    pub fn line_of(&self, offset: usize) -> usize {
        self.lines.partition_point(|&l| l <= offset).max(1) - 1
    }
    /// The first byte of a line.
    pub fn start_of(&self, line: usize) -> usize {
        self.lines[line]
    }
    pub fn position(&self, offset: usize) -> Json {
        let mut offset = offset.min(self.text.len());
        while !self.text.is_char_boundary(offset) {
            offset -= 1;
        }
        let line = self.line_of(offset);
        let before = &self.text[self.lines[line]..offset];
        object! { "line": line, "character": utf16_len(before) }
    }
    pub fn range(&self, start: u32, end: u32) -> Json {
        let (start, end) = (start as usize, end as usize);
        object! { "start": self.position(start), "end": self.position(end) }
    }
    /// Applies one change of an editor. Without a range the change is the whole text.
    pub fn change(&mut self, change: &Json) {
        let new = change.text_at(&["text"]).unwrap_or_default();
        let Some(range) = change.get("range") else {
            *self = Document::new(new.to_string());
            return;
        };
        let ends = ["start", "end"].map(|key| self.offset(range.get(key).unwrap_or(&Json::Null)));
        let (start, end) = (ends[0].min(ends[1]), ends[0].max(ends[1]));
        let mut text = std::mem::take(&mut self.text);
        text.replace_range(start..end, new);
        *self = Document::new(text);
    }
}

pub fn utf16_len(text: &str) -> usize {
    text.chars().map(char::len_utf16).sum()
}

/// The path of a file as the compiler writes it, with `/` between its parts.
///
/// What is no file on a disk, such as a text that nobody has saved yet, keeps its whole name.
pub fn path_of(uri: &str) -> String {
    let Some(rest) = uri.strip_prefix("file://") else {
        return uri.to_string();
    };
    // This is another name of the own machine, which most leave out.
    let own = rest
        .strip_prefix("localhost")
        .filter(|r| r.starts_with('/'));
    let path = decode(own.unwrap_or(rest));
    match path.strip_prefix('/') {
        // `/c:/folder` is how a URI writes `c:/folder`.
        Some(inner) if has_drive(inner) => inner.to_string(),
        Some(_) => path,
        None if has_drive(&path) => path,
        // Another machine shares the folder, and `//machine/folder` is how a path says so.
        None => format!("//{path}"),
    }
}

fn has_drive(path: &str) -> bool {
    path.as_bytes().get(1) == Some(&b':')
}

fn decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let digits = text.get(i + 1..i + 3).filter(|_| bytes[i] == b'%');
        let byte = digits.and_then(|d| u8::from_str_radix(d, 16).ok());
        out.push(byte.unwrap_or(bytes[i]));
        i += if byte.is_some() { 3 } else { 1 };
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub fn uri_of(path: &str) -> String {
    let mut out = String::from(match path {
        _ if has_drive(path) => "file:///",
        _ if path.starts_with("//") => "file:",
        _ if path.starts_with('/') => "file://",
        _ => return path.to_string(),
    });
    for b in path.bytes() {
        match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'/' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            b => out += &format!("%{b:02X}"),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(line: usize, character: usize) -> Json {
        object! { "line": line, "character": character }
    }

    #[test]
    fn positions_count_units_of_utf_16() {
        let d = Document::new("a\r\nä😀b\n".to_string());
        assert_eq!(d.offset(&at(1, 1)), 5);
        assert_eq!(d.offset(&at(1, 3)), 9);
        assert_eq!(d.offset(&at(1, 2)), 5, "the middle of a character");
        assert_eq!(d.offset(&at(0, 9)), 1, "behind the end of a line");
        assert_eq!(d.offset(&at(7, 0)), d.text.len());
        assert_eq!(d.position(9), at(1, 3));
        assert_eq!(d.position(d.text.len()), at(2, 0));
    }

    #[test]
    fn changes_apply_to_a_part_or_to_everything() {
        let mut d = Document::new("one\ntwo\n".to_string());
        let range = object! { "start": at(0, 2), "end": at(1, 1) };
        d.change(&object! { "range": range, "text": "X" });
        assert_eq!(d.text, "onXwo\n");
        d.change(&object! { "text": "new" });
        assert_eq!((d.text.as_str(), d.position(3)), ("new", at(0, 3)));
        let backwards = object! { "start": at(0, 2), "end": at(0, 1) };
        d.change(&object! { "range": backwards, "text": "" });
        assert_eq!(d.text, "nw");
    }

    #[test]
    fn paths_and_uris_belong_together() {
        assert_eq!(path_of("file:///a%20b/c.slang"), "/a b/c.slang");
        assert_eq!(uri_of("/a b/c.slang"), "file:///a%20b/c.slang");
        assert_eq!(path_of("file:///c%3A/x.slang"), "c:/x.slang");
        assert_eq!(uri_of("c:/x.slang"), "file:///c%3A/x.slang");
        assert_eq!(path_of("file://c:/x.slang"), "c:/x.slang");
        assert_eq!(path_of("file://machine/a/x.slang"), "//machine/a/x.slang");
        assert_eq!(uri_of("//machine/a/x.slang"), "file://machine/a/x.slang");
        assert_eq!(path_of("file://localhost/x.slang"), "/x.slang");
        assert_eq!(path_of("untitled:Untitled-1"), "untitled:Untitled-1");
        assert_eq!(
            uri_of(&path_of("untitled:Untitled-1")),
            "untitled:Untitled-1"
        );
        assert_eq!(path_of("file:///a%zz%"), "/a%zz%");
    }
}
