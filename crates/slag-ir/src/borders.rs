//! What a program has in common with others: the stages before and after, the shaders that a ray or a node runs, and code that calls exported functions.

use crate::*;
use slag_base::{List, Set};

/// The operand that the shaders see which an instruction runs or answers: its number, and whether it is an address.
pub fn handed_on(i: &Inst) -> Option<(usize, bool)> {
    match i.op {
        Op::DispatchMesh => Some((3, true)),
        _ => rays::passed(i).map(|(_, at, is_address)| (at, is_address)),
    }
}

/// The type of what goes out with this operand: its own, or that of the memory to which it leads.
pub fn type_handed_on<P: Expanded>(m: &Module<P>, b: &Body<P>, v: Val) -> Option<TypeId> {
    Some(match v.operand::<ConstId>() {
        Operand::Value(v) => match m.types.get(b.values[v]) {
            Type::Ptr { to, .. } => to,
            _ => b.values[v],
        },
        Operand::Const(c) => match *m.consts.get(c) {
            Const::Global(g) => m.globals[g].ty,
            Const::Composite(t, _) | Const::Zero(t) | Const::Undef(t) => t,
            _ => return None,
        },
    })
}

/// The types that others see, with everything in them.
pub fn seen_by_others<P: Expanded>(m: &Module<P>) -> Set<TypeId> {
    let mut found: List<TypeId> = List::new();
    let entries = m.entries.iter();
    let entries = entries.flat_map(|(_, e)| [Some(e.func), e.setup.patch]);
    let exported = m.funcs.iter().filter(|(_, f)| f.inline.is_exported());
    for f in entries.flatten().chain(exported.map(|(f, _)| f)) {
        let f = &m.funcs[f];
        found.push(f.result);
        found.extend(f.body.params().iter().map(|v| f.body.values[v]));
    }
    for (_, t) in m.types.iter() {
        if let Type::Node { of, .. } = t {
            found.push(of);
        }
    }
    for (_, f) in m.funcs.iter() {
        let b = &f.body;
        for &i in b.order.as_slice() {
            let Some((at, _)) = handed_on(&b.insts[i]) else {
                continue;
            };
            found.extend(type_handed_on(m, b, b.args(i)[at]));
        }
    }
    with_parts(m, found)
}

/// These types and all that they are made of.
pub fn with_parts<P: Expanded>(m: &Module<P>, types: List<TypeId>) -> Set<TypeId> {
    let mut open = types;
    let mut found = Set::new();
    while let Some(t) = open.pop() {
        if !found.insert(t) {
            continue;
        }
        match m.types.get(t) {
            Type::Struct(s) => open.extend(m.structs[s].fields.iter().map(|f| f.ty)),
            Type::Array { elem: t, .. }
            | Type::Ptr { to: t, .. }
            | Type::Outlet { of: t, .. }
            | Type::Node { of: t, .. } => open.push(t),
            _ => {}
        }
    }
    found
}
