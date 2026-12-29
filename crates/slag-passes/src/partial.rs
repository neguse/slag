//! Writes of only some components of a texel.
//!
//! No target has an instruction for this, so the program reads the texel, replaces the components and writes all of them.
//! What the source does not name has to stay as it is.
//! A texture can have more components than its type in the source, as an image with an alpha that the shader calls `RWTexture2D<float3>`, and these have to stay as well.
//! So the program reads and writes all four. Direct3D gives and takes only those of the type, and DXC copies the first one into the rest.
//!
//! A number that is only known when the shader runs may be that of no component. Then the texel stays as it is, too.
//! Every compiler behind this one would leave open what happens.

use crate::facts::{Facts, Tables, split};
use slag_base::{List, Map, Set, Table};
use slag_ir::*;

/// Lets the stores that the source asked for a part of a texel keep the rest of it.
pub fn settle(m: &mut Module<Mono>, platform: &Platform) {
    // What becomes of the rest depends on the target in whose place the interpreter runs, so it looks after that itself.
    let is_run = platform.lang == Lang::Interp;
    let keeps_all = !is_run && !platform.lang.is_d3d();
    let (mut t, funcs) = split(m);
    for (_, f) in funcs.iter_mut() {
        let b = &f.body;
        let stores: List<InstId> = b
            .order
            .as_slice()
            .iter()
            .copied()
            .filter(|&i| b.insts[i].op == Op::TexStore && b.insts[i].flags & flags::PART != 0)
            .collect();
        if stores.is_empty() {
            continue;
        }
        let mut edit = Partly {
            t: &mut t,
            is_run,
            defs: b.definitions(),
            late: Set::new(),
            reads: Map::new(),
            texels: Map::new(),
        };
        for &i in &stores {
            edit.look_at(b, i, keeps_all);
        }
        f.body = Copier::run(b, &mut edit);
    }
}

struct Partly<'a, 'b> {
    t: &'a mut Tables<'b>,
    is_run: bool,
    defs: Table<ValueId, Option<InstId>>,
    /// The instructions that replace a component whose number is not known yet.
    late: Set<InstId>,
    /// For a store that keeps what the type lacks, the instruction that reads the texel.
    reads: Map<InstId, InstId>,
    /// All components of what those instructions read, once they are written.
    texels: Map<InstId, Option<Val>>,
}

impl Partly<'_, '_> {
    /// The instruction that replaces a part of a vector, if the value comes from one.
    fn step(&self, b: &Body<Mono>, v: Val) -> Option<InstId> {
        let i = self.defs[v.as_value()?]?;
        let is_step = matches!(b.insts[i].op, Op::WithElem | Op::WithSwizzle);
        is_step.then_some(i)
    }
    /// The type of the components of a vector, and their number.
    fn vector(&self, ty: TypeId) -> Option<(Scalar, u32)> {
        match self.t.types.get(ty) {
            Type::Vector(s, n) => Some((s, n as u32)),
            _ => None,
        }
    }
    fn look_at(&mut self, b: &Body<Mono>, store: InstId, keeps_all: bool) {
        let Some((value, place)) = b.args(store).split_last() else {
            return;
        };
        let Some((_, n)) = value.as_value().and_then(|v| self.vector(b.values[v])) else {
            // A number is all of its texel.
            return;
        };
        let mut todo = List::from([*value]);
        while let Some(v) = todo.pop() {
            let Some(i) = self.step(b, v) else {
                continue;
            };
            let args = b.args(i);
            if b.insts[i].op == Op::WithElem && Facts::<Mono>::number(self.t, args[1]).is_none() {
                self.late.insert(i);
            }
            // What replaces a part can itself be a part with one component replaced.
            todo.extend([args[0], args[args.len() - 1]]);
        }
        if !keeps_all || n == 4 {
            return;
        }
        let mut from = *value;
        while let Some(i) = self.step(b, from) {
            from = b.args(i)[0];
        }
        let read = from.as_value().and_then(|v| self.defs[v]);
        if let Some(read) = read.filter(|&i| b.insts[i].op == Op::TexLoad && b.args(i) == place) {
            self.reads.insert(store, read);
            self.texels.insert(read, None);
        }
    }
    /// The vector with one component replaced, if there is one with this number.
    fn replaced(&mut self, out: &mut Builder<Mono>, old: Val, at: Val, new: Val) -> Val {
        let (ty, index) = (self.t.ty_of(out, old), self.t.ty_of(out, at));
        let (Some((_, n)), Some(s)) = (self.vector(ty), self.t.types.get(index).scalar()) else {
            return old;
        };
        let numbers = self.t.types.vector(s, n);
        let each = (0..n).map(|k| self.t.consts.add(Const::Scalar(s, k.into())));
        let each = Const::Composite(numbers, each.collect());
        let each = Val::constant(self.t.consts.add(each));
        let at = out.val(Op::Splat, 0, &[at], numbers);
        let bools = self.t.types.vector(Scalar::Bool, n);
        let is_meant = out.val(Op::Eq, 0, &[at, each], bools);
        let new = out.val(Op::Splat, 0, &[new], ty);
        out.val(Op::Select, 0, &[is_meant, new, old], ty)
    }
}

/// The `data` of a swizzle that takes these components.
fn of(components: core::ops::Range<u32>) -> u32 {
    let all: List<u32> = components.collect();
    Swizzle::new(&all).0
}

impl Edit<Mono, Mono> for Partly<'_, '_> {
    fn ty(&mut self, ty: TypeId) -> TypeId {
        ty
    }
    fn constant(&mut self, c: ConstId) -> Val {
        Val::constant(c)
    }
    fn callee(&mut self, f: FuncId) -> FuncId {
        f
    }
    fn inst(&mut self, c: &mut Copier<'_, Mono, Mono>, id: InstId) -> bool {
        let i = c.src.insts[id];
        match i.op {
            Op::WithElem if self.late.contains(&id) => {
                let args = c.vals(c.src.args(id), self);
                let new = self.replaced(&mut c.out, args[0], args[1], args[2]);
                c.map(i.results.at(0), new);
            }
            Op::TexLoad if self.texels.contains_key(&id) => {
                let args = c.vals(c.src.args(id), self);
                let old = i.results.at(0);
                let ty = c.src.values[old];
                let Some((s, n)) = self.vector(ty) else {
                    return false;
                };
                let four = self.t.types.vector(s, 4);
                let read = c.out.emit(i.op, i.data, &args, &[four]);
                c.out.set_flags(read, i.flags);
                let texel = c.out.result(read, 0);
                self.texels.insert(id, Some(texel));
                let part = c.out.val(Op::Swizzle, of(0..n), &[texel], ty);
                c.map(old, part);
            }
            Op::TexStore if i.flags & flags::PART != 0 => {
                let mut args = c.vals(c.src.args(id), self);
                let new = args[args.len() - 1];
                let ty = self.t.ty_of(&c.out, new);
                let texel = self.reads.get(&id).and_then(|read| self.texels[read]);
                if let (Some(texel), Some((s, n))) = (texel, self.vector(ty)) {
                    let (rest, four) = (self.t.types.vector(s, 4 - n), self.t.types.vector(s, 4));
                    let rest = c.out.val(Op::Swizzle, of(n..4), &[texel], rest);
                    args.pop();
                    args.push(c.out.val(Op::Make, 0, &[new, rest], four));
                }
                let store = c.out.emit(i.op, i.data, &args, &[]);
                let done = if self.is_run { 0 } else { flags::PART };
                c.out.set_flags(store, i.flags & !done);
            }
            _ => return false,
        }
        true
    }
}
