//! Memory that its declaration calls `writeonly`, although the shader reads it.

use slag_base::{Diag, Diags, Loc, Map, Names, OncePerPlace, Span, text};
use slag_ir::*;

/// Upstream's number for the same mistake in an assignment, where it is an error.
const IS_READ: u32 = 30119;

/// Where the word stands.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Said {
    Global(GlobalId),
    Field(StructId, usize),
}

/// Takes the word away where it is not true, and tells the user.
///
/// Vulkan leaves open what the shader would read from such memory, and GLSL refuses the shader.
/// Upstream keeps the word and does not tell.
pub fn settle(m: &mut Module<Mono>, order: &[FuncId], names: &Names, diags: &mut Diags) {
    let of_global = m.globals.iter().any(|(_, g)| g.memory_words.is_write_only);
    let is_said = |s: &StructDef| s.fields.iter().any(|f| f.memory_words.is_write_only);
    if !of_global && !m.structs.iter().any(|(_, s)| is_said(s)) {
        return;
    }
    let mut found: Map<Said, Loc> = Map::new();
    for &f in order {
        reads(m, &m.funcs[f].body, &mut found);
    }
    // One declaration can have become several globals.
    let mut once = OncePerPlace::new();
    for (&said, &loc) in found.iter() {
        let (name, words, declared) = match said {
            Said::Global(g) => {
                let g = &mut m.globals[g];
                (g.name, &mut g.memory_words, g.span)
            }
            Said::Field(s, k) => {
                let f = &mut m.structs[s].fields[k];
                (f.name, &mut f.memory_words, Span::at(f.loc, 1))
            }
        };
        words.is_write_only = false;
        if once.is_first(declared, name) {
            let name = names.get(name);
            let what =
                text!("'{name}' is 'writeonly', but this reads it, so the word has no effect");
            let d = Diag::warning(IS_READ, Span::at(loc, 1), what);
            diags.push(
                d.note(declared, "it is declared here")
                    .help("remove 'writeonly'"),
            );
        }
    }
}

/// Finds the first place where a function reads memory with the word.
fn reads(m: &Module<Mono>, b: &Body<Mono>, found: &mut Map<Said, Loc>) {
    // The values that lead to such memory.
    let mut leads: Map<ValueId, Said> = Map::new();
    let of_value = |leads: &Map<ValueId, Said>, v: Val| match v.as_const().map(|c| m.consts.get(c))
    {
        Some(&Const::Global(g)) => {
            let words = m.globals[g].memory_words;
            words.is_write_only.then_some(Said::Global(g))
        }
        Some(_) => None,
        None => v.as_value().and_then(|v| leads.get(&v).copied()),
    };
    for &i in b.order.as_slice() {
        let Some(&from) = b.args(i).first() else {
            continue;
        };
        let inst = &b.insts[i];
        let member = || {
            let (Op::FieldPtr, Some(v)) = (inst.op, from.as_value()) else {
                return None;
            };
            let Type::Ptr { to, .. } = m.types.get(b.values[v]) else {
                return None;
            };
            let Type::Struct(s) = m.types.get(to) else {
                return None;
            };
            let k = inst.data as usize;
            let words = m.structs[s].fields[k].memory_words;
            words.is_write_only.then_some(Said::Field(s, k))
        };
        let Some(said) = of_value(&leads, from).or_else(member) else {
            continue;
        };
        let result = inst.results.first().map(|v| (v, m.types.get(b.values[v])));
        match (inst.op, result) {
            // The resource itself, which is not in the memory.
            (Op::Load, Some((v, t))) if t.is_resource() => {
                leads.insert(v, said);
            }
            (_, Some((v, Type::Ptr { .. }))) => {
                leads.insert(v, said);
            }
            (
                Op::Load
                | Op::ByteLoad
                | Op::BufLoadStatus
                | Op::CoopLoad
                | Op::CoopMatLoad
                | Op::TensorLoad
                | Op::Atomic,
                _,
            ) => {
                found.get_or_insert_with(said, || inst.loc);
            }
            _ => {}
        }
    }
}
