//! Arrays with a single struct, in HLSL.
//!
//! The only element of an array has the address of the array, and DXC takes one for the other: it crashes where a struct with a matrix is copied to or from there.
//! So such an array is the struct itself inside of a program. Only what others see keeps it.

use crate::facts::{Facts, Tables, split};
use slag_base::{List, Map, Set};
use slag_ir::borders::with_parts;
use slag_ir::*;

/// Replaces these arrays in all functions and variables.
pub fn unwrap_arrays(m: &mut Module<Mono>) {
    let kept = kept(m);
    let mut types = Map::new();
    let old: List<TypeId> = m.types.iter().map(|(id, _)| id).collect();
    for t in old {
        convert(m, &kept, &mut types, t);
    }
    if types.iter().all(|(old, new)| old == new) {
        return;
    }
    let (mut t, funcs) = split(m);
    let mut e = Unwrapper {
        t: &mut t,
        types: &types,
        constants: Map::new(),
    };
    for (_, f) in funcs.iter_mut() {
        f.result = e.ty(f.result);
        f.body = Copier::run(&f.body, &mut e);
    }
    let starts: List<Option<ConstId>> = (e.t.globals.iter())
        .map(|(_, g)| g.init)
        .collect::<List<_>>()
        .iter()
        .map(|init| init.map(|c| e.replace(c)))
        .collect();
    for ((_, g), init) in m.globals.iter_mut().zip(&starts) {
        g.ty = types.get(&g.ty).copied().unwrap_or(g.ty);
        g.init = *init;
    }
}

/// The types that others see, and those that code in another language names.
pub(crate) fn kept(m: &Module<Mono>) -> Set<TypeId> {
    let mut types: List<TypeId> = seen_by_others(m).iter().copied().collect();
    // The target has declared these itself. What is in them has its form everywhere, because it goes from one to the other.
    let is_theirs = |s: StructId| {
        let outside = m.structs[s].outside.as_ref();
        outside.is_some_and(|o| o.name.is_some())
    };
    let theirs = m
        .types
        .iter()
        .filter(|(_, t)| matches!(t, Type::Struct(s) if is_theirs(*s)));
    types.extend(theirs.map(|(id, _)| id));
    let is_own = |g: &Global| {
        matches!(g.space, Space::Private | Space::Shared) && g.io.is_none() && g.exchange.is_none()
    };
    types.extend(
        m.globals
            .iter()
            .filter(|(_, g)| !is_own(g))
            .map(|(_, g)| g.ty),
    );
    for (_, f) in m.funcs.iter() {
        let b = &f.body;
        for (id, i) in b.insts.iter().filter(|(_, i)| i.op.is_foreign()) {
            let args = b.args(id).iter().filter_map(|a| a.as_value());
            types.extend(args.chain(i.results.iter()).map(|v| b.values[v]));
        }
    }
    with_parts(m, types)
}

/// Finds out what each type becomes.
fn convert(
    m: &mut Module<Mono>,
    kept: &Set<TypeId>,
    types: &mut Map<TypeId, TypeId>,
    ty: TypeId,
) -> TypeId {
    if let Some(&t) = types.get(&ty) {
        return t;
    }
    let new = match m.types.get(ty) {
        _ if kept.contains(&ty) => ty,
        Type::Array {
            elem,
            len,
            stride: 0,
        } => {
            let elem = convert(m, kept, types, elem);
            let is_matrix = |t: Type| matches!(t, Type::Matrix { .. });
            let is_struct = matches!(m.types.get(elem), Type::Struct(_));
            if len == 1 && is_struct && contains(&m.types, &m.structs, elem, is_matrix) {
                elem
            } else {
                m.types.array(elem, len)
            }
        }
        // A struct can hold a pointer to its own type in device memory. HLSL has no such pointers, which the emitter reports.
        Type::Ptr { to, space } if !space.is_device() => {
            let to = convert(m, kept, types, to);
            m.types.ptr(to, space)
        }
        Type::Struct(s) if m.structs[s].memory.is_none() => {
            let mut def = m.structs[s].clone();
            let mut changed = false;
            for f in &mut def.fields {
                let new = convert(m, kept, types, f.ty);
                changed |= new != f.ty;
                f.ty = new;
            }
            match changed {
                true => {
                    let s = m.structs.push(def);
                    m.types.add(Type::Struct(s))
                }
                false => ty,
            }
        }
        _ => ty,
    };
    types.insert(ty, new);
    new
}

struct Unwrapper<'a, 'b> {
    t: &'a mut Tables<'b>,
    types: &'a Map<TypeId, TypeId>,
    constants: Map<ConstId, ConstId>,
}

impl Unwrapper<'_, '_> {
    /// Whether the array is no array any more.
    fn is_unwrapped(&mut self, ty: TypeId) -> bool {
        let is_array = |s: &Self, t| matches!(s.t.types.get(t), Type::Array { .. });
        let new = self.ty(ty);
        is_array(self, ty) && !is_array(self, new)
    }
    fn replace(&mut self, k: ConstId) -> ConstId {
        if let Some(&c) = self.constants.get(&k) {
            return c;
        }
        let new = match self.t.consts.get(k).clone() {
            Const::Undef(ty) => Const::Undef(self.ty(ty)),
            Const::Zero(ty) => Const::Zero(self.ty(ty)),
            Const::Composite(ty, parts) => {
                let parts: List<ConstId> = parts.iter().map(|&p| self.replace(p)).collect();
                if self.is_unwrapped(ty) {
                    self.constants.insert(k, parts[0]);
                    return parts[0];
                }
                Const::Composite(self.ty(ty), parts)
            }
            c => c,
        };
        let new = self.t.consts.add(new);
        self.constants.insert(k, new);
        new
    }
}

impl Edit<Mono, Mono> for Unwrapper<'_, '_> {
    fn ty(&mut self, ty: TypeId) -> TypeId {
        self.types.get(&ty).copied().unwrap_or(ty)
    }
    fn constant(&mut self, k: ConstId) -> Val {
        Val::constant(self.replace(k))
    }
    fn callee(&mut self, f: FuncId) -> FuncId {
        f
    }
    fn inst(&mut self, c: &mut Copier<'_, Mono, Mono>, id: InstId) -> bool {
        let src = c.src;
        let i = src.insts[id];
        let Some(result) = i.results.first() else {
            return false;
        };
        let args = src.args(id);
        // The array itself, or what its address leads to.
        let array = match (i.op, args) {
            (Op::Make, _) => src.values[result],
            (Op::Elem | Op::WithElem | Op::ElemPtr, [of, ..]) => {
                let of = match of.as_value() {
                    Some(v) => src.values[v],
                    None => Facts::<Mono>::const_ty(self.t, *of),
                };
                match self.t.types.get(of) {
                    Type::Ptr { to, .. } => to,
                    _ => of,
                }
            }
            _ => return false,
        };
        if !self.is_unwrapped(array) {
            return false;
        }
        let part = if i.op == Op::WithElem { 2 } else { 0 };
        let new = c.val(args[part], self);
        c.map(result, new);
        true
    }
}
