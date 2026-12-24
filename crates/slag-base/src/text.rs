use crate::List;
use alloc::string::String;
use core::borrow::Borrow;
use core::fmt;
use core::ops::Deref;

/// A growable string that can report how many bytes it holds.
#[derive(Clone, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Text(String);

impl Text {
    pub const fn new() -> Self {
        Text(String::new())
    }
    /// All parts in one text, with `between` in every gap.
    pub fn joined<T: AsRef<str>>(parts: impl IntoIterator<Item = T>, between: &str) -> Text {
        let mut out = Text::new();
        for (k, part) in parts.into_iter().enumerate() {
            out.push_str(if k > 0 { between } else { "" });
            out.push_str(part.as_ref());
        }
        out
    }
    pub fn push(&mut self, c: char) {
        self.0.push(c);
    }
    pub fn push_str(&mut self, s: &str) {
        self.0.push_str(s);
    }
    pub fn as_str(&self) -> &str {
        &self.0
    }
    pub fn clear(&mut self) {
        self.0.clear();
    }
    pub fn truncate(&mut self, len: usize) {
        self.0.truncate(len);
    }
    pub fn insert_str(&mut self, at: usize, s: &str) {
        self.0.insert_str(at, s);
    }
    pub fn bytes(&self) -> usize {
        self.0.capacity()
    }
    pub fn into_bytes(self) -> List<u8> {
        List::from(self.0.into_bytes())
    }
    pub fn into_string(self) -> String {
        self.0
    }
    /// Reads UTF-8 and replaces what is not valid, because source files come from outside.
    pub fn from_utf8_lossy(bytes: &[u8]) -> Text {
        Text(String::from_utf8_lossy(bytes).into_owned())
    }
}

impl Deref for Text {
    type Target = str;
    fn deref(&self) -> &str {
        &self.0
    }
}

impl AsRef<str> for Text {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl Borrow<str> for Text {
    fn borrow(&self) -> &str {
        &self.0
    }
}

impl From<&str> for Text {
    fn from(s: &str) -> Self {
        Text(String::from(s))
    }
}

impl From<String> for Text {
    fn from(s: String) -> Self {
        Text(s)
    }
}

impl Extend<char> for Text {
    fn extend<I: IntoIterator<Item = char>>(&mut self, chars: I) {
        self.0.extend(chars);
    }
}

impl FromIterator<char> for Text {
    fn from_iter<I: IntoIterator<Item = char>>(chars: I) -> Self {
        Text(chars.into_iter().collect())
    }
}

impl fmt::Write for Text {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        self.0.push_str(s);
        Ok(())
    }
}

impl fmt::Display for Text {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl fmt::Debug for Text {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}
