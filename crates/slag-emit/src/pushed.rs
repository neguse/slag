//! Push constants. An entry point can use one block of them.

use crate::reached;
use slag_base::{Diag, Diags, List, Names, Text, text};
use slag_ir::*;

/// Reports entry points whose code names more than one block.
pub(crate) fn check(
    m: &Module<Target>,
    entries: &[EntryId],
    limit: &str,
    names: &Names,
    diags: &mut Diags,
) {
    for &e in entries {
        let (_, globals) = reached(m, [m.entries[e].func]);
        let used = globals.iter().copied();
        let used = used.filter(|&g| is_block(&m.globals[g])).collect();
        if let Some(d) = too_many(m, e, used, limit, names) {
            diags.push(d);
        }
    }
}

/// What to say about an entry point that uses these blocks, if they are too many.
///
/// `limit` names what allows only one.
pub(crate) fn too_many(
    m: &Module<Target>,
    e: EntryId,
    mut used: List<GlobalId>,
    limit: &str,
    names: &Names,
) -> Option<Diag> {
    if used.len() < 2 {
        return None;
    }
    used.sort_unstable();
    let e = &m.entries[e];
    let (name, span) = (names.get(e.name), m.funcs[e.func].span);
    let count = used.len();
    let what = text!(
        "'{name}' uses {count} blocks of push constants, but {limit} allows one for each entry point"
    );
    let mut d = Diag::error(39033, span, what);
    for g in used {
        let global = &m.globals[g];
        d = match global.entry {
            // The block has no declaration of its own, so the parameters say which one it is.
            Some(_) if global.span.start.is_none() => {
                let of = members(m, names, global.ty);
                let what = text!("the 'uniform' parameters of '{name}' are one block: {of}");
                d.note_code(39033, span, what)
            }
            _ => {
                let block = names.get(global.name);
                d.note_code(39033, global.span, text!("'{block}' is one block"))
            }
        };
    }
    Some(d.help("put all the data into one struct, and pass it as one block"))
}

fn is_block(g: &Global) -> bool {
    let mut bindings = g.bindings.iter();
    bindings.any(|b| b.class == BindClass::PushConstant)
}

fn members(m: &Module<Target>, names: &Names, ty: TypeId) -> Text {
    let mut out = Text::new();
    if let Type::ConstantBuffer { elem, .. } = m.types.get(ty)
        && let Type::Struct(s) = m.types.get(elem)
    {
        for (k, f) in m.structs[s].fields.iter().enumerate() {
            let comma = if k == 0 { "" } else { ", " };
            out.push_str(&text!("{comma}'{}'", names.get(f.name)));
        }
    }
    out
}
