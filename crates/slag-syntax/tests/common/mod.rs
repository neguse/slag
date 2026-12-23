//! What the tests of this crate share.
#![allow(dead_code)]

use slag_base::{Diags, Meter, Names, Sources, Text};
use slag_syntax::{Context, Kind, Tokens};

#[derive(Default)]
pub struct Session {
    pub names: Names,
    pub sources: Sources,
    pub diags: Diags,
    pub meter: Meter,
}

impl Session {
    pub fn new() -> Self {
        Session {
            sources: Sources::new(),
            ..Session::default()
        }
    }
    pub fn cx(&mut self) -> Context<'_> {
        Context {
            names: &mut self.names,
            sources: &mut self.sources,
            diags: &mut self.diags,
            meter: &mut self.meter,
        }
    }
    /// The tokens as upstream prints them for `-E`.
    pub fn spell(&self, tokens: &Tokens) -> String {
        let mut out = String::new();
        for t in tokens.as_slice() {
            let s = match t.kind {
                Kind::End => continue,
                _ if t.text.is_none() => t.kind.text(),
                _ => self.names.get(t.text),
            };
            if !out.is_empty() {
                out.push(' ');
            }
            out.push_str(s);
        }
        out
    }
    /// One line for each problem: number, place in the outermost file, the text there, and the edit that repairs it.
    pub fn problems(&self) -> String {
        let mut out = String::new();
        for d in self.diags.iter() {
            let span = self.sources.visible(d.span());
            let place = self.sources.place(span.start);
            let (line, column) = place.map_or((0, 0), |p| (p.line, p.column));
            out += &format!(
                "{} {line}:{column} `{}`",
                d.code,
                self.sources.text(span).replace('\n', "\\n")
            );
            for f in &d.fixes {
                out += &format!(" -> `{}`", f.replacement);
            }
            out.push('\n');
        }
        out
    }
}

pub fn text(s: &str) -> Text {
    Text::from(s)
}
