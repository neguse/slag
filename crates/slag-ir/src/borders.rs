//! What a program has in common with others: the stages before and after, the shaders that a ray or a node runs, and code that calls exported functions.

use crate::*;
use slag_base::{List, Set, Span};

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
            // Some languages have a variable for it, which the instruction does not name.
            let at = handed_on(&b.insts[i]).map(|(at, _)| at);
            let v = at.and_then(|at| b.args(i).get(at).copied());
            found.extend(v.and_then(|v| type_handed_on(m, b, v)));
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
            | Type::LateArray { elem: t, .. }
            | Type::RuntimeArray { elem: t, .. }
            | Type::Ptr { to: t, .. }
            | Type::Outlet { of: t, .. }
            | Type::Node { of: t, .. } => open.push(t),
            _ => {}
        }
    }
    found
}

/// Where numbers of the type `half` lie in memory that the program shares with its host.
///
/// HLSL gives them 32 bits there unless its compiler is told to do otherwise, and then everything behind them is elsewhere.
pub fn halves_of_host<P: Expanded>(m: &Module<P>) -> Option<Span> {
    let is_small = |t: Type| t.scalar() == Some(Scalar::F16);
    let has_small = |t: TypeId| contains(&m.types, &m.structs, t, is_small);
    let holds = |ty: Type| match ty {
        Type::StructuredBuffer { elem, .. }
        | Type::ConstantBuffer { elem, .. }
        | Type::ParameterBlock { elem, .. } => has_small(elem),
        _ => false,
    };
    let is_seen = |g: &Global| {
        matches!(g.space, Space::Uniform | Space::Push) && has_small(g.ty)
            || contains(&m.types, &m.structs, g.ty, holds)
    };
    if let Some((_, g)) = m.globals.iter().find(|(_, g)| is_seen(g)) {
        return Some(g.span);
    }
    for (_, f) in m.funcs.iter() {
        let b = &f.body;
        let is_small = |v: Val| match v.operand::<ConstId>() {
            Operand::Value(v) => has_small(b.values[v]),
            Operand::Const(c) => match *m.consts.get(c) {
                Const::Scalar(s, _) => s == Scalar::F16,
                Const::Composite(t, _) | Const::Zero(t) | Const::Undef(t) => has_small(t),
                _ => false,
            },
        };
        for &i in b.order.as_slice() {
            let (inst, args) = (&b.insts[i], b.args(i));
            let moved = match inst.op {
                Op::ByteLoad => inst.results.first().map(Val::value),
                Op::ByteStore => Some(args[2]),
                _ => None,
            };
            if moved.is_some_and(is_small) {
                return Some(Span::at(inst.loc, 1));
            }
        }
    }
    None
}
