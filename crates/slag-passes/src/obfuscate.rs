//! Names that tell nothing about the source.

use slag_base::{Diag, Id, Map, Name, Names, Text, text};
use slag_ir::*;

/// What stands before the number that a hidden name consists of.
const START: &str = "_Sh";

/// What the hidden names are in the source.
pub struct Hidden(Map<Name, Name>);

impl Hidden {
    /// Puts the names of the source back into what a diagnostic says, because a hidden one does not say what to repair.
    ///
    /// A longer name that the code makes out of a hidden one stays, because it is about the code.
    pub fn show(&self, names: &Names, d: &mut Diag) {
        let labels = d.labels.iter_mut().map(|l| &mut l.text);
        let notes = d.notes.iter_mut().map(|n| &mut n.message);
        for text in labels
            .chain(notes)
            .chain(&mut d.help)
            .chain([&mut d.message])
        {
            if text.contains(START) {
                *text = self.shown(names, text);
            }
        }
    }
    fn shown(&self, names: &Names, text: &str) -> Text {
        let mut out = Text::new();
        let mut rest = text;
        while let Some(at) = rest.find(START) {
            let (before, from) = rest.split_at(at);
            let is_part = |c: char| c.is_ascii_alphanumeric() || c == '_';
            let end = from.find(|c| !is_part(c)).unwrap_or(from.len());
            let (word, after) = from.split_at(end);
            let own = names.lookup(word).and_then(|n| self.0.get(&n));
            out.push_str(before);
            out.push_str(own.map_or(word, |&n| names.get(n)));
            rest = after;
        }
        out.push_str(rest);
        out
    }
}

/// Replaces the names of the source. Those by which the host and other stages find something stay: entry points and semantics.
pub fn hide_names(m: &mut Module<Target>, names: &mut Names) -> Hidden {
    let mut known = Hidden(Map::new());
    let mut hidden = |names: &mut Names, name: Name| {
        let new = hidden(names, name);
        known.0.insert(new, name);
        new
    };
    for id in m.structs.ids() {
        let s = &mut m.structs[id];
        s.name = hidden(names, s.name);
        for f in s.fields.iter_mut() {
            f.name = hidden(names, f.name);
        }
    }
    for id in m.globals.ids() {
        let g = &mut m.globals[id];
        g.name = hidden(names, g.name);
        // It has the names of structs in it.
        g.called = None;
    }
    for id in m.funcs.ids() {
        let f = &mut m.funcs[id];
        f.name = hidden(names, f.name);
        for p in f.params.iter_mut() {
            p.name = hidden(names, p.name);
        }
        for (_, n) in f.body.names.iter_mut() {
            *n = hidden(names, *n);
        }
        for (_, i) in f.body.insts.iter_mut() {
            if i.op == Op::Var {
                i.data = hidden(names, Name::new(i.data as usize)).index() as u32;
            }
        }
    }
    known
}

/// The same name for the same word, so that a program gives the same output every time.
fn hidden(names: &mut Names, name: Name) -> Name {
    let text = names.get(name);
    if text.is_empty() {
        return name;
    }
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for b in text.bytes() {
        hash = (hash ^ b as u64).wrapping_mul(0x0000_0100_0000_01b3);
    }
    let new: Text = text!("{START}{hash:016X}");
    names.add(&new)
}
