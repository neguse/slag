//! Memory that other threads see while the shader still runs, because its declaration says `globallycoherent`.
//!
//! Most languages say this at the declaration, too. In the memory model of Vulkan each access says it for itself.

use slag_base::{Code, Diag, Diags, List, OncePerPlace, Set, Severity, Span};
use slag_ir::*;

/// A target that has no word for it. The barriers of the shader may then not be enough.
const NOT_COHERENT: Code = Code::own(503);

/// Marks each access to such memory with [`flags::COHERENT`], and warns when the target cannot promise it.
pub fn mark(m: &mut Module<Mono>, platform: &Platform, diags: &mut Diags) {
    let behind_pointers = m.types.iter().filter_map(|(_, t)| match t {
        Type::Ptr {
            to,
            space: Space::Device,
        } if has_coherent_part(m, to) => Some(to),
        _ => None,
    });
    for to in behind_pointers {
        let at = match m.types.get(to) {
            Type::Struct(s) => m.structs[s].span,
            _ => Span::NONE,
        };
        diags.push(Diag::unsupported(
            at,
            "coherent members behind a pointer",
            "use a buffer that is declared as 'globallycoherent'",
        ));
    }
    let all = m.globals.iter().filter(|(_, g)| g.coherent);
    let all: Set<GlobalId> = all.map(|(id, _)| id).collect();
    if all.is_empty() {
        return;
    }
    if !platform.has_coherent_memory() {
        let what = match platform.lang {
            Lang::Metal => {
                "Metal before version 3.2 has no memory that other groups of threads see at once, so 'globallycoherent' has no effect"
            }
            _ => {
                "WGSL has no memory that other groups of threads see at once, so 'globallycoherent' has no effect"
            }
        };
        let mut once = OncePerPlace::new();
        for g in all.iter().map(|&g| &m.globals[g]) {
            // One declaration can have become several globals.
            if once.is_first(g.span, ()) {
                diags.push(
                    Diag::new(Severity::Warning, NOT_COHERENT, g.span, what)
                        .help("use atomic instructions for what other groups have to see"),
                );
            }
        }
        return;
    }
    let of_all = |consts: &Consts, v: Val| match v.as_const().map(|c| consts.get(c)) {
        Some(Const::Global(g)) => all.contains(g),
        _ => false,
    };
    let Module {
        funcs,
        consts,
        types,
        ..
    } = m;
    for (_, f) in funcs.iter_mut() {
        let b = &mut f.body;
        // The values that lead to such memory.
        let mut leads: Set<ValueId> = Set::new();
        for k in 0..b.order.len() {
            let i = b.order.as_slice()[k];
            let Some(&from) = b.args(i).first() else {
                continue;
            };
            let known = from.as_value().is_some_and(|v| leads.contains(&v));
            if !known && !of_all(consts, from) {
                continue;
            }
            let inst = &mut b.insts[i];
            let result = inst.results.first().map(|v| (v, types.get(b.values[v])));
            match (inst.op, result) {
                // The resource itself, which is not in the memory.
                (Op::Load, Some((v, t))) if t.is_resource() => {
                    leads.insert(v);
                }
                (
                    Op::Load
                    | Op::Store
                    | Op::StoreSwizzle
                    | Op::ByteLoad
                    | Op::ByteStore
                    | Op::CoopLoad
                    | Op::CoopStore
                    | Op::CoopMatLoad
                    | Op::CoopMatStore
                    | Op::TensorLoad
                    | Op::TensorDecode
                    | Op::TensorStore
                    | Op::BufLoadStatus
                    | Op::TexLoad
                    | Op::TexStore,
                    _,
                ) => inst.flags |= flags::COHERENT,
                (_, Some((v, Type::Ptr { .. }))) => {
                    leads.insert(v);
                }
                _ => {}
            }
        }
    }
}

/// Whether a type that is stored in memory has a coherent member somewhere.
pub fn has_coherent_part(m: &Module<Mono>, ty: TypeId) -> bool {
    let mut seen = Set::new();
    let mut open = List::from([ty]);
    while let Some(ty) = open.pop() {
        match m.types.get(ty) {
            Type::Array { elem, .. } | Type::LateArray { elem, .. } => open.push(elem),
            Type::Struct(s) if seen.insert(s) => {
                let fields = &m.structs[s].fields;
                if fields.iter().any(|f| f.coherent) {
                    return true;
                }
                open.extend(fields.iter().map(|f| f.ty));
            }
            _ => {}
        }
    }
    false
}
