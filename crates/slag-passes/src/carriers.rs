//! Variables for payloads and callable data without content that a SPIR-V block names by their location.
//!
//! Nothing is left of a type without data, but the instruction still wants a variable with this location, and other shaders agree on it.
//! So the block gets a variable of its own with a number that nobody reads.

use crate::asm::Foreign;
use crate::calls::has_data;
use slag_base::{List, Map, Names, Span};
use slag_ir::*;

/// Puts such variables into the blocks that name one without data.
pub fn give_carriers(m: &mut Module<Mono>, names: &mut Names) {
    let is_exchanged = |g: &Global| {
        matches!(
            g.space,
            Space::RayPayload
                | Space::RayPayloadIn
                | Space::CallableData
                | Space::CallableDataIn
                | Space::HitObjectAttribute
        )
    };
    let empty: List<GlobalId> = m
        .globals
        .iter()
        .filter(|(_, g)| is_exchanged(g) && !has_data(m, g.ty))
        .map(|(id, _)| id)
        .collect();
    if empty.is_empty() {
        return;
    }
    let mut carriers: Map<GlobalId, Val> = Map::new();
    let funcs: List<FuncId> = m.funcs.ids().collect();
    for f in funcs {
        let mut found: List<(InstId, usize, GlobalId)> = List::new();
        let b = &m.funcs[f].body;
        for i in b.walk() {
            let Some(Foreign::Block(block)) = Foreign::of(names, &b.insts[i]) else {
                continue;
            };
            for (k, v) in b.args(i).iter().enumerate() {
                if let Some(Const::Global(g)) = v.as_const().map(|c| m.consts.get(c))
                    && empty.contains(g)
                    && block.location(k as u32).is_some()
                {
                    found.push((i, k, *g));
                }
            }
        }
        for (i, k, g) in found {
            let new = match carriers.get(&g) {
                Some(&v) => v,
                None => carrier(m, names, g),
            };
            carriers.insert(g, new);
            let b = &mut m.funcs[f].body;
            b.args.slice_mut(b.insts[i].args)[k] = new;
        }
    }
}

/// The address of a new variable at the location of this one.
fn carrier(m: &mut Module<Mono>, names: &mut Names, g: GlobalId) -> Val {
    let uint = m.types.scalar(Scalar::U32);
    let old = m.globals[g].clone();
    // Each variable has a struct of its own, as the types that stood there were different ones, too.
    let s = m.structs.push(StructDef {
        name: old.name,
        fields: List::from([Field::new(names.add("unused"), uint)]),
        memory: None,
        outside: None,
        keeps: false,
        declared: None,
        span: Span::NONE,
        note: None,
    });
    let ty = m.types.add(Type::Struct(s));
    let new = m.globals.push(Global {
        ty,
        init: None,
        ..old
    });
    Val::constant(m.consts.add(Const::Global(new)))
}
