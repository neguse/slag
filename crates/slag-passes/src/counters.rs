//! Append and consume buffers for languages that have none.
//!
//! Layout keeps the number behind such a buffer free, and there the host binds a buffer with the counter.
//! This pass declares it, and the buffer itself becomes one that is read and written like others.

use crate::facts::{Facts, Tables, split};
use crate::taken;
use slag_base::{Map, Names, text};
use slag_ir::*;

/// Gives each append or consume buffer a counter that is a buffer of its own.
///
/// Those in an array have no number behind each of them. With one of them everything stays as it is, and the emitter refuses it.
pub fn declare(m: &mut Module<Mono>, platform: &Platform, names: &mut Names) {
    if !matches!(platform.lang, Lang::Metal | Lang::Wgsl) {
        return;
    }
    let is_queue = |t| {
        let Type::StructuredBuffer { access, .. } = m.types.get(t) else {
            return false;
        };
        matches!(access, Access::Append | Access::Consume)
    };
    let is_in_array = |g: &Global| match m.types.get(g.ty) {
        Type::Array { elem, .. }
        | Type::LateArray { elem, .. }
        | Type::RuntimeArray { elem, .. } => is_queue(elem),
        _ => false,
    };
    if m.globals.iter().any(|(_, g)| is_in_array(g)) {
        return;
    }
    let uint = m.types.scalar(Scalar::U32);
    let one = m.types.add(Type::StructuredBuffer {
        elem: uint,
        access: Access::ReadWrite,
        rules: Rules::Scalar,
        single: false,
    });
    let mut counters: Map<GlobalId, GlobalId> = Map::new();
    let mut plain: Map<TypeId, TypeId> = Map::new();
    for id in m.globals.ids() {
        let Type::StructuredBuffer {
            elem,
            access: Access::Append | Access::Consume,
            rules,
            single,
        } = m.types.get(m.globals[id].ty)
        else {
            continue;
        };
        // Neither of the two is all of what the source declares.
        let whole = m.globals[id].name;
        let mut counter = m.globals[id].clone();
        counter.ty = one;
        counter.name = names.add(&text!("{}_counter", names.get(whole)));
        m.globals[id].name = names.add(&text!("{}_elements", names.get(whole)));
        for b in counter.bindings.iter_mut() {
            b.index = b.index.saturating_add(1);
        }
        counters.insert(id, m.globals.push(counter));
        let ty = m.types.add(Type::StructuredBuffer {
            elem,
            access: Access::ReadWrite,
            rules,
            single,
        });
        plain.insert(m.globals[id].ty, ty);
        m.globals[id].ty = ty;
    }
    if counters.is_empty() {
        return;
    }
    let (mut t, funcs) = split(m);
    for (_, f) in funcs.iter_mut() {
        let mut edit = Counting {
            t: &mut t,
            counters: &counters,
            plain: &plain,
            handles: Map::new(),
            one,
        };
        f.body = Copier::run(&f.body, &mut edit);
    }
    // A caller of an exported function passes the counter behind the elements.
    for (_, f) in m.funcs.iter_mut() {
        taken::add_params(f, &counters, &m.globals);
    }
}

struct Counting<'a, 'b> {
    t: &'a mut Tables<'b>,
    counters: &'a Map<GlobalId, GlobalId>,
    /// The types of the buffers without their counters.
    plain: &'a Map<TypeId, TypeId>,
    /// The counters of the buffers that values stand for.
    handles: Map<ValueId, GlobalId>,
    /// The type of a counter.
    one: TypeId,
}

impl Edit<Mono, Mono> for Counting<'_, '_> {
    fn ty(&mut self, ty: TypeId) -> TypeId {
        self.plain.get(&ty).copied().unwrap_or(ty)
    }
    fn constant(&mut self, c: ConstId) -> Val {
        Val::constant(c)
    }
    fn callee(&mut self, f: FuncId) -> FuncId {
        f
    }
    fn inst(&mut self, c: &mut Copier<'_, Mono, Mono>, id: InstId) -> bool {
        let i = c.src.insts[id];
        let from = c.src.args(id).first().copied();
        if i.op == Op::Load
            && let Some(k) = from.and_then(|v| v.as_const())
            && let Const::Global(g) = self.t.consts.get(k)
            && let Some(&counter) = self.counters.get(g)
        {
            self.handles.insert(c.src.insts[id].results.at(0), counter);
        }
        let counter = from.and_then(|v| self.handles.get(&v.as_value()?));
        let (Op::BufCount, Some(&counter)) = (i.op, counter) else {
            return false;
        };
        c.out.loc = i.loc;
        let uint = self.t.types.scalar(Scalar::U32);
        let place = self.t.types.ptr(uint, Space::Storage);
        let counter = Val::constant(self.t.consts.add(Const::Global(counter)));
        let counter = c.out.val(Op::Load, 0, &[counter], self.one);
        let first = Facts::<Mono>::uint(self.t, 0);
        let place = c.out.val(Op::BufPtr, 0, &[counter, first], place);
        let by = i.data as i32;
        let how = if by < 0 { Atomic::Sub } else { Atomic::Add };
        let step = Facts::<Mono>::uint(self.t, by.unsigned_abs());
        let old = c.out.val(Op::Atomic, how as u32, &[place, step], uint);
        // An increment gives the number before it, and a decrement the one after it.
        let new = if by < 0 {
            c.out.val(Op::Sub, 0, &[old, step], uint)
        } else {
            old
        };
        c.map(c.src.insts[id].results.at(0), new);
        true
    }
}
