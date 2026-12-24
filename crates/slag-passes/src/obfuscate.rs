//! Names that tell nothing about the source.

use slag_base::{Id, Name, Names, Text, text};
use slag_ir::*;

/// Replaces the names of the source. Those by which the host and other stages find something stay: entry points and semantics.
pub fn hide_names(m: &mut Module<Target>, names: &mut Names) {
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
    let new: Text = text!("_Sh{hash:016X}");
    names.add(&new)
}
