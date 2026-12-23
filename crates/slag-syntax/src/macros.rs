//! The macros of a source, for whoever explains it to a person.

use crate::expand::{Macro, MacroId, MacroKind};
use crate::token::Kind;
use slag_base::{Names, Sources, Span, Table, Text};

/// Every macro that a translation unit has defined, in the order of the definitions.
///
/// Those that were taken back with `#undef` are among them, because they were used before.
#[derive(Default)]
pub struct Macros(pub(crate) Table<MacroId, Macro>);

/// One definition.
#[derive(Clone, Copy)]
pub struct Definition<'a> {
    pub name: &'a str,
    /// The name in the source, or nothing for a macro that the host defines.
    pub at: Option<Span>,
    what: &'a Macro,
}

/// The path of the text of a macro that the host defines, which its name follows.
pub(crate) const GIVEN: &str = "-D";

impl core::fmt::Debug for Macros {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "{} macros", self.0.len())
    }
}

impl Macros {
    pub fn iter<'a>(&'a self, sources: &'a Sources) -> impl Iterator<Item = Definition<'a>> {
        self.0.iter().filter_map(|(_, what)| {
            let source = sources.get(sources.find(what.name.start)?);
            let (name, at) = match source.path.strip_prefix(GIVEN) {
                Some(name) => (name, None),
                None => (sources.text(what.name), Some(what.name)),
            };
            Some(Definition { name, at, what })
        })
    }
}

impl Definition<'_> {
    /// The parameters and the text that takes the place of the name, with a space after each token.
    pub fn text(&self, names: &Names) -> Text {
        let mut out = Text::new();
        if let MacroKind::Function(params) = &self.what.kind {
            out.push('(');
            for (i, p) in params.iter().enumerate() {
                out.push_str(if i > 0 { ", " } else { "" });
                out.push_str(if p.variadic { "..." } else { names.get(p.name) });
            }
            out.push(')');
        }
        out.push(' ');
        for t in self.what.body.iter() {
            out.push_str(match t.kind {
                Kind::Ident | Kind::Int | Kind::Float | Kind::Str | Kind::Char => names.get(t.text),
                kind => kind.text(),
            });
            out.push(' ');
        }
        out
    }
}
