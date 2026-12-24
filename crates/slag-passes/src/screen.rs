//! Positions on the screen as a host wants them that was written for Direct3D.
//!
//! In Vulkan `y` points down, and the fragment shader gets `1/w` where Direct3D gives `w`.
//! The entry points have the form of the target when this pass runs, so the positions are globals.

use crate::Wishes;
use crate::facts::{Facts, Tables, split};
use slag_base::{List, Map, Table};
use slag_ir::*;

/// What happens to one component on its way.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Change {
    /// `y` changes its sign, whether it is written or read back.
    Turn,
    /// `w` becomes `1/w` when it is read.
    Invert,
}

impl Change {
    fn component(self) -> u32 {
        match self {
            Change::Turn => 1,
            Change::Invert => 3,
        }
    }
}

/// Where an address leads.
#[derive(Clone, Copy)]
enum Place {
    /// To one position or to several of them.
    Whole,
    /// To a component of one.
    Part(Val),
}

/// Changes the positions that the stages before the fragment shader give, and those that this shader gets.
pub fn change_positions(m: &mut Module<Mono>, platform: &Platform, wishes: &Wishes) {
    if !platform.lang.is_khronos() || !(wishes.turns_y || wishes.inverts_w) {
        return;
    }
    let mut globals: Table<GlobalId, Option<Change>> = Table::new();
    for (_, g) in m.globals.iter() {
        let is_position = g.io.is_some_and(|io| io.system == Some(System::Position));
        // The stages before the fragment shader get one position for each vertex, so theirs are in arrays.
        let is_one = matches!(m.types.get(g.ty), Type::Vector(..));
        globals.push(match g.kind {
            GlobalKind::Output if is_position && wishes.turns_y => Some(Change::Turn),
            GlobalKind::Input if is_position && is_one && wishes.inverts_w => Some(Change::Invert),
            _ => None,
        });
    }
    if globals.iter().all(|(_, c)| c.is_none()) {
        return;
    }
    let (mut t, funcs) = split(m);
    for (_, f) in funcs.iter_mut() {
        let mut p = Positions {
            t: &mut t,
            globals: &globals,
            places: Map::new(),
        };
        f.body = Copier::run(&f.body, &mut p);
    }
}

struct Positions<'a, 'b> {
    t: &'a mut Tables<'b>,
    globals: &'a Table<GlobalId, Option<Change>>,
    /// The addresses in the old body that lead into a position.
    places: Map<ValueId, (Change, Place)>,
}

impl Positions<'_, '_> {
    fn place(&self, address: Val) -> Option<(Change, Place)> {
        if let Some(v) = address.as_value() {
            return self.places.get(&v).copied();
        }
        match self.t.consts.get(address.as_const()?) {
            Const::Global(g) => self.globals[*g].map(|c| (c, Place::Whole)),
            _ => None,
        }
    }
    fn number(&mut self, s: Scalar, bits: u32) -> Val {
        Val::constant(self.t.consts.add(Const::Scalar(s, bits as u64)))
    }
    /// The number on the other side.
    fn changed(&mut self, out: &mut Builder<Mono>, change: Change, v: Val, scalar: TypeId) -> Val {
        match change {
            Change::Turn => out.val(Op::Neg, 0, &[v], scalar),
            Change::Invert => {
                let one = self.number(Scalar::F32, 1.0f32.to_bits());
                out.val(Op::Div, 0, &[one, v], scalar)
            }
        }
    }
    /// The value of a position, or of a component of it, on the other side.
    fn value(
        &mut self,
        out: &mut Builder<Mono>,
        (change, place): (Change, Place),
        v: Val,
        ty: TypeId,
    ) -> Val {
        let scalar = self.t.types.scalar(Scalar::F32);
        let uint = self.t.types.scalar(Scalar::U32);
        let bool = self.t.types.scalar(Scalar::Bool);
        let k = self.number(Scalar::U32, change.component());
        match (place, self.t.types.get(ty)) {
            (Place::Whole, Type::Vector(..)) => {
                let old = out.val(Op::Elem, 0, &[v, k], scalar);
                let new = self.changed(out, change, old, scalar);
                out.val(Op::WithElem, 0, &[v, k, new], ty)
            }
            // Several positions, as the control points that a hull shader hands on.
            (Place::Whole, Type::Array { elem, len, .. }) => {
                let mut all: List<Val> = List::new();
                for i in 0..len {
                    let i = self.number(Scalar::U32, i);
                    let one = out.val(Op::Elem, 0, &[v, i], elem);
                    all.push(self.value(out, (change, place), one, elem));
                }
                out.val(Op::Make, 0, &all, ty)
            }
            (Place::Whole, _) => v,
            (Place::Part(index), _) => {
                let index = out.val(Op::Cast, 0, &[index], uint);
                let is_this = out.val(Op::Eq, 0, &[index, k], bool);
                let new = self.changed(out, change, v, scalar);
                out.val(Op::Select, 0, &[is_this, new, v], ty)
            }
        }
    }
}

impl Edit<Mono, Mono> for Positions<'_, '_> {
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
        if !matches!(i.op, Op::ElemPtr | Op::Load | Op::Store | Op::StoreSwizzle) {
            return false;
        }
        let old = c.src.args(id);
        let Some((change, place)) = self.place(old[0]) else {
            return false;
        };
        match i.op {
            Op::ElemPtr => {
                let part = i.results.at(0);
                let to = match self.t.types.get(c.src.values[part]) {
                    Type::Ptr { to, .. } => self.t.types.get(to),
                    _ => return false,
                };
                let place = match to {
                    Type::Scalar(_) => Place::Part(c.val(old[1], self)),
                    _ => Place::Whole,
                };
                self.places.insert(part, (change, place));
                false
            }
            Op::Load => {
                let result = i.results.at(0);
                let ty = c.src.values[result];
                let at = c.val(old[0], self);
                let v = c.out.val(Op::Load, i.data, &[at], ty);
                let v = self.value(&mut c.out, (change, place), v, ty);
                c.map(result, v);
                true
            }
            Op::StoreSwizzle => {
                let mask = Swizzle(i.data);
                let Some(k) = mask.iter().position(|k| k == change.component()) else {
                    return false;
                };
                let args = c.vals(old, self);
                let scalar = self.t.types.scalar(Scalar::F32);
                let new = match mask.len() {
                    1 => self.changed(&mut c.out, change, args[1], scalar),
                    n => {
                        let ty = self.t.types.add(Type::Vector(Scalar::F32, n as u8));
                        let k = self.number(Scalar::U32, k as u32);
                        let old = c.out.val(Op::Elem, 0, &[args[1], k], scalar);
                        let new = self.changed(&mut c.out, change, old, scalar);
                        c.out.val(Op::WithElem, 0, &[args[1], k, new], ty)
                    }
                };
                c.out.emit(Op::StoreSwizzle, i.data, &[args[0], new], &[]);
                true
            }
            _ => {
                let args = c.vals(old, self);
                let ty = match old[1].as_value() {
                    Some(v) => c.src.values[v],
                    None => Facts::<Mono>::const_ty(self.t, old[1]),
                };
                let v = self.value(&mut c.out, (change, place), args[1], ty);
                c.out.emit(Op::Store, i.data, &[args[0], v], &[]);
                true
            }
        }
    }
}
