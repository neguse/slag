//! Reads and writes JSON, and compares two documents by structure.

use std::fmt;

/// A JSON value. Objects keep their order, because the first difference is easier to find that way.
#[derive(Clone, Debug, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Number(f64),
    Text(String),
    List(Vec<Json>),
    Object(Vec<(String, Json)>),
}

impl Json {
    /// Reads one document.
    ///
    /// An unknown escape in a string stands for itself, because upstream writes the strings of a program without escaping them fully.
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut reader = Reader {
            text: text.as_bytes(),
            at: 0,
        };
        let value = reader.value(0)?;
        reader.skip_space();
        match reader.at == text.len() {
            true => Ok(value),
            false => Err(reader.error("text after the document")),
        }
    }

    pub fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Object(members) => members
                .iter()
                .find(|(name, _)| name == key)
                .map(|(_, value)| value),
            _ => None,
        }
    }

    pub fn text(&self) -> Option<&str> {
        match self {
            Json::Text(text) => Some(text),
            _ => None,
        }
    }

    pub fn number(&self) -> Option<usize> {
        match self {
            Json::Number(number) => Some(*number as usize),
            _ => None,
        }
    }

    /// Returns the elements of a list, or nothing for another value.
    pub fn list(&self) -> &[Json] {
        match self {
            Json::List(items) => items,
            _ => &[],
        }
    }
}

impl fmt::Display for Json {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Json::Null => f.write_str("null"),
            Json::Bool(value) => write!(f, "{value}"),
            Json::Number(value) => write!(f, "{value}"),
            Json::Text(text) => write_text(f, text),
            Json::List(items) => {
                f.write_str("[")?;
                for (index, item) in items.iter().enumerate() {
                    f.write_str(if index == 0 { "" } else { "," })?;
                    write!(f, "{item}")?;
                }
                f.write_str("]")
            }
            Json::Object(members) => {
                f.write_str("{")?;
                for (index, (key, value)) in members.iter().enumerate() {
                    f.write_str(if index == 0 { "" } else { "," })?;
                    write_text(f, key)?;
                    write!(f, ":{value}")?;
                }
                f.write_str("}")
            }
        }
    }
}

fn write_text(f: &mut fmt::Formatter, text: &str) -> fmt::Result {
    f.write_str("\"")?;
    for c in text.chars() {
        match c {
            '"' | '\\' => write!(f, "\\{c}")?,
            '\n' => f.write_str("\\n")?,
            c if c < ' ' => write!(f, "\\u{:04x}", c as u32)?,
            c => write!(f, "{c}")?,
        }
    }
    f.write_str("\"")
}

struct Reader<'a> {
    text: &'a [u8],
    at: usize,
}

/// Deeper documents are refused, so that a broken subject cannot exhaust the stack.
const DEPTH_LIMIT: usize = 200;

impl Reader<'_> {
    fn error(&self, message: &str) -> String {
        let line = self.text[..self.at]
            .iter()
            .filter(|&&byte| byte == b'\n')
            .count()
            + 1;
        format!("line {line}: {message}")
    }

    fn skip_space(&mut self) {
        while self.text.get(self.at).is_some_and(u8::is_ascii_whitespace) {
            self.at += 1;
        }
    }

    fn eat(&mut self, byte: u8) -> bool {
        self.skip_space();
        let found = self.text.get(self.at) == Some(&byte);
        self.at += found as usize;
        found
    }

    fn value(&mut self, depth: usize) -> Result<Json, String> {
        self.skip_space();
        if depth > DEPTH_LIMIT {
            return Err(self.error("the document is nested too deeply"));
        }
        match self.text.get(self.at) {
            Some(b'{') => {
                self.at += 1;
                let mut members = Vec::new();
                if self.eat(b'}') {
                    return Ok(Json::Object(members));
                }
                loop {
                    self.skip_space();
                    let key = self.string()?;
                    if !self.eat(b':') {
                        return Err(self.error("expected `:`"));
                    }
                    members.push((key, self.value(depth + 1)?));
                    if !self.eat(b',') {
                        break;
                    }
                }
                self.close(b'}', Json::Object(members))
            }
            Some(b'[') => {
                self.at += 1;
                let mut items = Vec::new();
                if self.eat(b']') {
                    return Ok(Json::List(items));
                }
                loop {
                    items.push(self.value(depth + 1)?);
                    if !self.eat(b',') {
                        break;
                    }
                }
                self.close(b']', Json::List(items))
            }
            Some(b'"') => self.string().map(Json::Text),
            _ => self.word(),
        }
    }

    fn close(&mut self, end: u8, value: Json) -> Result<Json, String> {
        match self.eat(end) {
            true => Ok(value),
            false => Err(self.error(&format!("expected `,` or `{}`", end as char))),
        }
    }

    fn word(&mut self) -> Result<Json, String> {
        let is_word = |byte: &u8| byte.is_ascii_alphanumeric() || b"+-.".contains(byte);
        let rest = &self.text[self.at..];
        let end = rest
            .iter()
            .position(|byte| !is_word(byte))
            .unwrap_or(rest.len());
        let word = std::str::from_utf8(&rest[..end]).unwrap_or_default();
        let value = match word {
            "null" => Json::Null,
            "true" => Json::Bool(true),
            "false" => Json::Bool(false),
            _ => Json::Number(word.parse().map_err(|_| self.error("expected a value"))?),
        };
        self.at += end;
        Ok(value)
    }

    fn string(&mut self) -> Result<String, String> {
        if self.text.get(self.at) != Some(&b'"') {
            return Err(self.error("expected a string"));
        }
        self.at += 1;
        let mut bytes = Vec::new();
        loop {
            let byte = *self
                .text
                .get(self.at)
                .ok_or_else(|| self.error("the string has no end"))?;
            self.at += 1;
            match byte {
                b'"' => return Ok(String::from_utf8_lossy(&bytes).into_owned()),
                b'\\' => self.escape(&mut bytes)?,
                _ => bytes.push(byte),
            }
        }
    }

    fn escape(&mut self, bytes: &mut Vec<u8>) -> Result<(), String> {
        let byte = *self
            .text
            .get(self.at)
            .ok_or_else(|| self.error("the string has no end"))?;
        self.at += 1;
        match byte {
            b'n' => bytes.push(b'\n'),
            b't' => bytes.push(b'\t'),
            b'r' => bytes.push(b'\r'),
            b'b' => bytes.push(8),
            b'f' => bytes.push(12),
            b'"' | b'\\' | b'/' => bytes.push(byte),
            b'u' => {
                let digits = self.text.get(self.at..self.at + 4);
                let code = digits
                    .and_then(|digits| std::str::from_utf8(digits).ok())
                    .and_then(|digits| u32::from_str_radix(digits, 16).ok())
                    .ok_or_else(|| self.error("a `\\u` escape needs four digits"))?;
                self.at += 4;
                let c = char::from_u32(code).unwrap_or(char::REPLACEMENT_CHARACTER);
                bytes.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes());
            }
            _ => bytes.extend_from_slice(&[b'\\', byte]),
        }
        Ok(())
    }
}

/// Lists the differences, one line each.
///
/// The order of the keys does not count, and `extra` names keys of the top level that `actual` may add.
pub fn differences(expected: &Json, actual: &Json, extra: &[&str]) -> Vec<String> {
    let mut found = Vec::new();
    compare(expected, actual, "$", extra, &mut found);
    found
}

fn compare(expected: &Json, actual: &Json, path: &str, extra: &[&str], found: &mut Vec<String>) {
    match (expected, actual) {
        (Json::Object(wanted), Json::Object(members)) => {
            for (key, value) in wanted {
                match actual.get(key) {
                    Some(other) => compare(value, other, &format!("{path}.{key}"), &[], found),
                    None => found.push(format!("{path}.{key}: missing, expected {}", brief(value))),
                }
            }
            for (key, value) in members {
                if expected.get(key).is_none() && !extra.contains(&key.as_str()) {
                    found.push(format!(
                        "{path}.{key}: not expected, found {}",
                        brief(value)
                    ));
                }
            }
        }
        (Json::List(wanted), Json::List(items)) => {
            for (index, (value, other)) in wanted.iter().zip(items).enumerate() {
                compare(value, other, &format!("{path}[{index}]"), &[], found);
            }
            if wanted.len() != items.len() {
                let (wanted, items) = (wanted.len(), items.len());
                found.push(format!("{path}: expected {wanted} elements, found {items}"));
            }
        }
        _ if expected == actual => {}
        _ => found.push(format!(
            "{path}: expected {}, found {}",
            brief(expected),
            brief(actual)
        )),
    }
}

fn brief(value: &Json) -> String {
    match value {
        Json::Null => "null".into(),
        Json::Bool(value) => value.to_string(),
        Json::Number(value) => value.to_string(),
        Json::Text(text) => format!("{text:?}"),
        Json::List(items) => format!("a list of {}", items.len()),
        Json::Object(members) => {
            let keys: Vec<&str> = members.iter().map(|(key, _)| key.as_str()).collect();
            format!("an object with {}", keys.join(", "))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_every_kind_of_value() {
        let text = r#" {"a": [1, -2.5e1, true, null], "b": "x\n\u0041\q\"", "c": {}} "#;
        let value = Json::parse(text).unwrap();
        assert_eq!(value.get("a").unwrap().list()[1], Json::Number(-25.0));
        assert_eq!(value.get("b").unwrap().text(), Some("x\nA\\q\""));
        for broken in ["", "{", "[1,]", "{\"a\" 1}", "[1] 2", "\"a", "nul"] {
            assert!(Json::parse(broken).is_err(), "{broken}");
        }
        assert!(Json::parse(&"[".repeat(100_000)).is_err());
    }

    #[test]
    fn writes_what_it_reads() {
        let text = r#"{"a":[1,-2.5,true,null],"b":"x\n\"\\\u0001é","c":{}}"#;
        assert_eq!(Json::parse(text).unwrap().to_string(), text);
    }

    #[test]
    fn compares_without_the_order_of_keys() {
        let of = |text: &str| Json::parse(text).unwrap();
        let wanted = of(r#"{"a": 1, "b": [1, {"c": 2}]}"#);
        let same = of(r#"{"b": [1.0, {"c": 2}], "a": 1, "version": 3}"#);
        assert_eq!(
            differences(&wanted, &same, &["version"]),
            Vec::<String>::new()
        );
        assert_eq!(
            differences(&wanted, &same, &[]),
            ["$.version: not expected, found 3"]
        );
        let other = of(r#"{"b": [1, {"c": 3}, 4]}"#);
        assert_eq!(
            differences(&wanted, &other, &[]),
            [
                "$.a: missing, expected 1",
                "$.b[1].c: expected 2, found 3",
                "$.b: expected 2 elements, found 3",
            ]
        );
    }
}
