//! Writes to a place that only the running shader knows, in HLSL before shader model 6.0.
//!
//! The compiler for these versions keeps variables in registers, and a number can choose between registers only in an array that is a whole variable.
//! It refuses to write to an element of an array in a struct, to a component of a vector or to a row of a matrix when the number is not a constant.
//! So the program writes to all of them: each gets the new value or the one that it already has.
//! An array becomes a variable of its own for this, and goes back into its struct.
//!
//! The compiler does take such writes to buffers and to memory that threads share.
//! They have to stay, because another thread may write to the rest at the same time.
//!
//! When the rounds of the loops around are known, the compiler writes them out by itself, and there the numbers are constants.
//! Nothing changes then, because the copies would make the shader slower.

use crate::facts::{Facts, Shape, Tables, split};
use crate::partial::replaced;
use crate::unroll;
use slag_base::{List, Set, Table};
use slag_ir::*;

/// How many instructions the rounds may take for which the compiler is trusted to write them out.
const ROUNDS: usize = 1 << 11;

/// Replaces these writes in all functions.
pub fn settle(m: &mut Module<Mono>) {
    let (mut t, funcs) = split(m);
    for (_, f) in funcs.iter_mut() {
        let b = &f.body;
        let writes = late_writes(&mut t, b);
        if writes.is_empty() || are_known(&mut t, b, &writes) {
            continue;
        }
        let mut edit = Whole {
            t: &mut t,
            defs: b.definitions(),
            writes,
        };
        f.body = Copier::run(b, &mut edit);
    }
}

/// The instructions that write to such a place, or make a value with another number in such a place.
fn late_writes(t: &mut Tables<'_>, b: &Body<Mono>) -> Set<InstId> {
    let defs = b.definitions();
    let mut found = Set::new();
    for &id in b.order.as_slice() {
        let args = b.args(id);
        let is_late = match b.insts[id].op {
            Op::Store | Op::StoreSwizzle => {
                let (root, steps) = way_to(b, &defs, args[0]);
                is_register(t, b, root) && first_late(t, b, root, &steps).is_some()
            }
            // An array that is a value has a variable of its own in the text.
            Op::WithElem => {
                let ty = type_of(t, b, args[0]);
                is_late(&shape_of(t, ty), Step::Elem(args[1]), false)
            }
            _ => false,
        };
        if is_late {
            found.insert(id);
        }
    }
    found
}

/// Whether the numbers of all these places are constants once the loops around them are written out.
fn are_known(t: &mut Tables<'_>, b: &Body<Mono>, writes: &Set<InstId>) -> bool {
    let mut around: Table<InstId, Option<InstId>> = Table::new();
    around.resize(b.insts.len(), None);
    for &id in b.order.as_slice() {
        for r in b.insts[id].regions.iter() {
            for &inner in b.insts_of(r) {
                around[inner] = Some(id);
            }
        }
    }
    let mut loops = Set::new();
    for &id in writes.iter() {
        let mut at = around[id];
        while let Some(i) = at {
            if b.insts[i].op == Op::Loop && !loops.insert(i) {
                break;
            }
            at = around[i];
        }
    }
    // The source can forbid it.
    let is_kept = |&i: &InstId| b.insts[i].flags & flags::KEEP_LOOP != 0;
    if loops.is_empty() || loops.iter().any(is_kept) {
        return false;
    }
    let new = unroll::written_out(t, b, &loops, ROUNDS);
    new.is_some_and(|new| late_writes(t, &new).is_empty())
}

/// One step from a variable to a part of it.
#[derive(Clone, Copy)]
enum Step {
    Field(u32),
    Elem(Val),
}

/// The variable to which an address belongs, and the steps from there.
fn way_to(b: &Body<Mono>, defs: &Table<ValueId, Option<InstId>>, ptr: Val) -> (Val, List<Step>) {
    let (mut root, mut steps) = (ptr, List::new());
    while let Some(i) = root.as_value().and_then(|v| defs[v]) {
        steps.push(match b.insts[i].op {
            Op::FieldPtr => Step::Field(b.insts[i].data),
            Op::ElemPtr => Step::Elem(b.args(i)[1]),
            _ => break,
        });
        root = b.args(i)[0];
    }
    steps.reverse();
    (root, steps)
}

fn type_of(t: &mut Tables<'_>, b: &Body<Mono>, v: Val) -> TypeId {
    match v.as_value() {
        Some(v) => b.values[v],
        None => Facts::<Mono>::const_ty(t, v),
    }
}

fn shape_of(t: &mut Tables<'_>, ty: TypeId) -> Shape<TypeId> {
    Facts::<Mono>::shape(t, ty)
}

/// Whether an address leads to a variable of one thread.
fn is_register(t: &mut Tables<'_>, b: &Body<Mono>, root: Val) -> bool {
    let ty = type_of(t, b, root);
    let is_own = |space| matches!(space, Space::Local | Space::Private);
    matches!(t.types.get(ty), Type::Ptr { space, .. } if is_own(space))
}

/// The first of the steps that the compiler does not take.
fn first_late(t: &mut Tables<'_>, b: &Body<Mono>, root: Val, steps: &[Step]) -> Option<usize> {
    let ptr = type_of(t, b, root);
    let mut ty = Facts::<Mono>::pointee(t, ptr);
    let mut is_field = false;
    for (k, step) in steps.iter().enumerate() {
        let shape = shape_of(t, ty);
        if is_late(&shape, *step, is_field) {
            return Some(k);
        }
        is_field |= matches!(step, Step::Field(_));
        ty = match (shape, *step) {
            (Shape::Struct(fields), Step::Field(f)) => fields[f as usize],
            (
                Shape::Array(of, _) | Shape::Open(of) | Shape::Vector(of, _) | Shape::Matrix(of, _),
                Step::Elem(_),
            ) => of,
            _ => return None,
        };
    }
    None
}

/// Whether the compiler refuses to write to a part of something. `is_field` says that this lies in a struct.
fn is_late(of: &Shape<TypeId>, step: Step, is_field: bool) -> bool {
    let is_array = matches!(of, Shape::Array(..) | Shape::Open(_));
    matches!(step, Step::Elem(at) if !at.is_const()) && (is_field || !is_array)
}

struct Whole<'a, 'b> {
    t: &'a mut Tables<'b>,
    defs: Table<ValueId, Option<InstId>>,
    writes: Set<InstId>,
}

impl Whole<'_, '_> {
    /// Writes a value, or some components of a vector, to the place behind these steps.
    fn write(&mut self, out: &mut Builder<Mono>, mut place: Val, steps: &[Step], new: New) {
        let mut is_field = false;
        for (k, &step) in steps.iter().enumerate() {
            let ptr = self.t.ty_of(out, place);
            let ty = Facts::<Mono>::pointee(self.t, ptr);
            let shape = shape_of(self.t, ty);
            if let (true, Step::Elem(at)) = (is_late(&shape, step, is_field), step) {
                match shape {
                    Shape::Vector(..) => {
                        let old = out.val(Op::Load, 0, &[place], ty);
                        let all = replaced(self.t, out, old, at, new.value);
                        out.emit(Op::Store, 0, &[place, all], &[]);
                    }
                    Shape::Matrix(row, n) => {
                        for r in 0..n {
                            self.write_row(out, place, (r, row), at, &steps[k + 1..], new);
                        }
                    }
                    _ => {
                        let local = Facts::<Mono>::local(self.t, ty);
                        let own = out.val(Op::Var, 0, &[], local);
                        let all = out.val(Op::Load, 0, &[place], ty);
                        out.emit(Op::Store, 0, &[own, all], &[]);
                        self.write(out, own, &steps[k..], new);
                        let all = out.val(Op::Load, 0, &[own], ty);
                        out.emit(Op::Store, 0, &[place, all], &[]);
                    }
                }
                return;
            }
            is_field |= matches!(step, Step::Field(_));
            place = self.step(out, place, step);
        }
        match new.mask {
            Some(mask) => out.emit(Op::StoreSwizzle, mask, &[place, new.value], &[]),
            None => out.emit(Op::Store, 0, &[place, new.value], &[]),
        };
    }
    /// The address of a part.
    fn step(&mut self, out: &mut Builder<Mono>, place: Val, step: Step) -> Val {
        let ptr = self.t.ty_of(out, place);
        let Type::Ptr { to, space } = self.t.types.get(ptr) else {
            return place;
        };
        let (of, op, data, at) = match (shape_of(self.t, to), step) {
            (Shape::Struct(fields), Step::Field(f)) => (fields[f as usize], Op::FieldPtr, f, None),
            (
                Shape::Array(of, _) | Shape::Open(of) | Shape::Vector(of, _) | Shape::Matrix(of, _),
                Step::Elem(at),
            ) => (of, Op::ElemPtr, 0, Some(at)),
            _ => return place,
        };
        let ptr = self.t.types.ptr(of, space);
        let args: List<Val> = [place].into_iter().chain(at).collect();
        out.val(op, data, &args, ptr)
    }
    /// Writes to one row of a matrix if `at` is its number. `rest` leads to a component if only that is written.
    fn write_row(
        &mut self,
        out: &mut Builder<Mono>,
        matrix: Val,
        (r, row): (u32, TypeId),
        at: Val,
        rest: &[Step],
        new: New,
    ) {
        let r = self.number_like(out, at, r);
        let place = self.step(out, matrix, Step::Elem(r));
        let old = out.val(Op::Load, 0, &[place], row);
        let new = match (rest.first(), new.mask) {
            (Some(&Step::Elem(c)), _) if c.is_const() => {
                out.val(Op::WithElem, 0, &[old, c, new.value], row)
            }
            (Some(&Step::Elem(c)), _) => replaced(self.t, out, old, c, new.value),
            (_, Some(mask)) => out.val(Op::WithSwizzle, mask, &[old, new.value], row),
            (_, None) => new.value,
        };
        let new = self.chosen(out, (at, r), new, old);
        out.emit(Op::Store, 0, &[place, new], &[]);
    }
    /// A constant of the type that an index has.
    fn number_like(&mut self, out: &Builder<Mono>, index: Val, n: u32) -> Val {
        let ty = self.t.ty_of(out, index);
        let s = self.t.types.get(ty).scalar().unwrap_or(Scalar::U32);
        Val::constant(self.t.consts.add(Const::Scalar(s, n.into())))
    }
    /// The new value if two numbers are the same, and otherwise the old one.
    fn chosen(&mut self, out: &mut Builder<Mono>, same: (Val, Val), new: Val, old: Val) -> Val {
        let (ty, bool) = (self.t.ty_of(out, old), Facts::<Mono>::bool_ty(self.t));
        let is_meant = out.val(Op::Eq, 0, &[same.0, same.1], bool);
        out.val(Op::Select, 0, &[is_meant, new, old], ty)
    }
}

/// What is written.
#[derive(Clone, Copy)]
struct New {
    value: Val,
    /// The components of a vector that get it, if these are not all.
    mask: Option<u32>,
}

impl Edit<Mono, Mono> for Whole<'_, '_> {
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
        if !self.writes.contains(&id) {
            return false;
        }
        let i = c.src.insts[id];
        let args = c.vals(c.src.args(id), self);
        if i.op == Op::WithElem {
            let ty = self.t.ty_of(&c.out, args[0]);
            let new = match shape_of(self.t, ty) {
                Shape::Matrix(row, n) => {
                    let rows: List<Val> = (0..n)
                        .map(|r| {
                            let r = self.number_like(&c.out, args[1], r);
                            let old = c.out.val(Op::Elem, 0, &[args[0], r], row);
                            self.chosen(&mut c.out, (args[1], r), args[2], old)
                        })
                        .collect();
                    c.out.val(Op::Make, 0, &rows, ty)
                }
                _ => replaced(self.t, &mut c.out, args[0], args[1], args[2]),
            };
            c.map(i.results.at(0), new);
            return true;
        }
        let (root, steps) = way_to(c.src, &self.defs, c.src.args(id)[0]);
        let root = c.val(root, self);
        let steps: List<Step> = (steps.iter())
            .map(|&step| match step {
                Step::Elem(at) => Step::Elem(c.val(at, self)),
                step => step,
            })
            .collect();
        let new = New {
            value: args[1],
            mask: (i.op == Op::StoreSwizzle).then_some(i.data),
        };
        self.write(&mut c.out, root, &steps, new);
        true
    }
}
