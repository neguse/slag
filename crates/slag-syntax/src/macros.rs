//! The macros that a translation unit knows.

use crate::expand::{Macro, MacroId, MacroKind};
use crate::token::Kind;
use crate::{Context, lex};
use slag_base::{Id, List, Map, Name, Names, Shared, Sources, Span, Table, Text, text};

/// The macros that a translation unit starts with: those of the host, and those that every unit has.
///
/// All units of a program share them.
/// A program can have hundreds of files and the host can set hundreds of macros, so reading them for each file would take longer than reading the files.
#[derive(Default)]
pub struct Given {
    all: Table<MacroId, Macro>,
    names: Map<Name, MacroId>,
    /// The texts of those that have the same value everywhere.
    values: Map<Name, Text>,
}

/// The names that a unit has looked up among the macros that it starts with.
///
/// As long as these stand for the same, the unit has the same tokens. Whatever the host does with other names makes no difference.
#[derive(Clone, Default, Debug)]
pub struct Asked(List<u64>);

impl Asked {
    fn add(&mut self, n: Name) {
        let (at, bit) = (n.index() / 64, n.index() % 64);
        if at >= self.0.len() {
            self.0.resize(at + 1, 0);
        }
        self.0[at] |= 1 << bit;
    }
    pub fn contains(&self, n: Name) -> bool {
        let word = self.0.get(n.index() / 64);
        word.is_some_and(|w| w >> (n.index() % 64) & 1 != 0)
    }
    /// The names in the order of their numbers.
    pub fn iter(&self) -> impl Iterator<Item = Name> {
        let bits = |(at, &word): (usize, &u64)| {
            let set = (0..64).filter(move |b| word >> b & 1 != 0);
            set.map(move |b| Name::new(at * 64 + b))
        };
        self.0.iter().enumerate().flat_map(bits)
    }
    pub fn bytes(&self) -> usize {
        self.0.bytes()
    }
}

/// Macros that every translation unit has. The host may set them to something else.
const PREDEFINED: [(&str, &str); 4] = [
    ("__HLSL_VERSION", "2018"),
    ("__SLANG_COMPILER__", "1"),
    ("__SLANG__", "1"),
    ("__HLSL__", "0"),
];

impl Given {
    /// Reads the macros that the host sets. When it sets one twice, the last value counts.
    ///
    /// For HLSL sources they have to contain `__HLSL__` as 1 and `__SLANG__` as 0, and for GLSL sources both as 0.
    pub fn new(defines: &[(&str, &str)], cx: &mut Context) -> Given {
        let mut given = Given::default();
        for (name, kind) in [("__FILE__", MacroKind::File), ("__LINE__", MacroKind::Line)] {
            let m = Macro::new(Span::NONE, kind, List::new(), cx);
            given.define(name, m, cx);
        }
        for (name, value) in defines {
            given.define_text(name, value, cx);
        }
        for (name, value) in PREDEFINED {
            let known = cx.names.lookup(name);
            if known.is_none_or(|n| !given.names.contains_key(&n)) {
                given.define_text(name, value, cx);
            }
        }
        given
    }
    fn define(&mut self, name: &str, m: Macro, cx: &mut Context) {
        let id = self.all.push(m);
        self.names.insert(cx.names.add(name), id);
    }
    /// Defines a macro that is written in no file.
    fn define_text(&mut self, name: &str, value: &str, cx: &mut Context) {
        let path = text!("{GIVEN}{name}");
        let source = cx.sources.add_file(&path, Text::from(value));
        let span = Span::at(cx.sources.start_of(source), value.len());
        let body = lex::lex(source, cx);
        let body = List::from(&body.as_slice()[..body.len() - 1]);
        let m = Macro::new(span, MacroKind::Object, body, cx);
        self.define(name, m, cx);
        self.values.insert(cx.names.add(name), Text::from(value));
    }
    /// The macros with a text, which are all but those that stand for a file and a line.
    pub fn values(&self) -> impl Iterator<Item = (Name, &str)> {
        self.values.iter().map(|(&n, v)| (n, v.as_str()))
    }
    pub fn value(&self, name: Name) -> Option<&str> {
        self.values.get(&name).map(|v| v.as_str())
    }
}

impl Given {
    pub fn bytes(&self) -> usize {
        let Given { all, names, values } = self;
        let texts = values.values().map(Text::bytes).sum::<usize>();
        bytes_of(all) + names.bytes() + values.bytes() + texts
    }
}

fn bytes_of(macros: &Table<MacroId, Macro>) -> usize {
    macros.bytes() + macros.iter().map(|(_, m)| m.bytes()).sum::<usize>()
}

/// Every macro that a translation unit has had, in the order of the definitions.
///
/// Those that were taken back with `#undef` are among them, because they were used before.
#[derive(Default)]
pub struct Macros {
    given: Shared<Given>,
    /// The macros of the unit itself. Their numbers follow those of the given ones.
    own: Table<MacroId, Macro>,
    /// What the unit has said about names. `None` after `#undef`.
    names: Map<Name, Option<MacroId>>,
    pub asked: Asked,
}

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
        write!(f, "{} macros", self.given.all.len() + self.own.len())
    }
}

impl Macros {
    pub(crate) fn after(given: Shared<Given>) -> Macros {
        Macros {
            given,
            ..Macros::default()
        }
    }
    pub fn bytes(&self) -> usize {
        let Macros {
            given,
            own,
            names,
            asked,
        } = self;
        given.bytes(Given::bytes) + bytes_of(own) + names.bytes() + asked.bytes()
    }
    /// What a name stands for at the place that has been reached.
    pub(crate) fn find(&mut self, name: Name) -> Option<MacroId> {
        match self.names.get(&name) {
            Some(own) => *own,
            None => {
                self.asked.add(name);
                self.given.names.get(&name).copied()
            }
        }
    }
    pub(crate) fn get(&self, id: MacroId) -> &Macro {
        match id.index().checked_sub(self.given.all.len()) {
            Some(own) => &self.own[MacroId::new(own)],
            None => &self.given.all[id],
        }
    }
    pub(crate) fn define(&mut self, name: Name, m: Macro) {
        let own = self.own.push(m);
        let id = MacroId::new(self.given.all.len() + own.index());
        self.names.insert(name, Some(id));
    }
    pub(crate) fn undefine(&mut self, name: Name) {
        self.names.insert(name, None);
    }
    pub fn iter<'a>(&'a self, sources: &'a Sources) -> impl Iterator<Item = Definition<'a>> {
        let all = self.given.all.iter().chain(self.own.iter());
        all.filter_map(|(_, what)| {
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
