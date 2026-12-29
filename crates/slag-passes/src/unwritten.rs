//! Variables that have no value for every part when something asks for one, in HLSL before shader model 6.0.
//!
//! The compiler for these versions refuses a function that does not write to every part of an `out` parameter on every way.
//! It also refuses a call that gives an `inout` parameter a variable of which a part was never written.
//! The source may do both, and the code for derivatives keeps only what the way that was taken needs.
//! So such a variable begins as zero there, and the compiler takes the zeros away again where a value follows.

use crate::facts::{Facts, Shape, Tables, split};
use slag_base::{List, Range, Set, Table};
use slag_ir::*;

type Modes = Table<FuncId, List<Mode>>;

/// Gives these variables a first value in all functions.
pub fn settle(m: &mut Module<Mono>) {
    let (mut t, funcs) = split(m);
    let modes: Modes = (funcs.iter())
        .map(|(_, f)| f.params.iter().map(|p| p.mode).collect())
        .collect();
    for (id, f) in funcs.iter_mut() {
        let b = &f.body;
        let mut open: Set<ValueId> = Set::new();
        for (p, mode) in b.params().iter().zip(modes[id].iter()) {
            if *mode == Mode::Out && !is_written(&mut t, b, &modes, p, b.insts_of(b.root), ends) {
                open.insert(p);
            }
        }
        let asked = given(b, &modes);
        for r in b.regions.ids() {
            for (at, &i) in b.insts_of(r).iter().enumerate() {
                if b.insts[i].op != Op::Var || !asked.contains(&b.insts[i].results.at(0)) {
                    continue;
                }
                let v = b.insts[i].results.at(0);
                let asks = |b: &Body<Mono>, i| gives(b, &modes, i, v, Mode::InOut);
                if !is_written(&mut t, b, &modes, v, &b.insts_of(r)[at + 1..], asks) {
                    open.insert(v);
                }
            }
        }
        if !open.is_empty() {
            f.body = Copier::run(b, &mut First { t: &mut t, open });
        }
    }
}

/// The variables that some call gives an `inout` parameter.
/// A long function has many others, and none of them needs a closer look.
fn given(b: &Body<Mono>, modes: &Modes) -> Set<ValueId> {
    let mut found = Set::new();
    for &i in b.order.as_slice() {
        if b.insts[i].op != Op::Call {
            continue;
        }
        let modes = modes[FuncId(b.insts[i].data)].iter();
        for (a, mode) in b.args(i).iter().zip(modes) {
            if let (Some(v), Mode::InOut) = (a.as_value(), mode) {
                found.insert(v);
            }
        }
    }
    found
}

/// Whether every part of a variable gets a value before something asks for all of them.
///
/// `insts` follow each other. Only what no condition decides counts, so a zero may come first where none is needed.
fn is_written(
    t: &mut Tables<'_>,
    b: &Body<Mono>,
    modes: &Modes,
    var: ValueId,
    insts: &[InstId],
    asks: impl Fn(&Body<Mono>, InstId) -> bool,
) -> bool {
    let ty = Facts::<Mono>::pointee(t, b.values[var]);
    let fields = match Facts::<Mono>::shape(t, ty) {
        Shape::Struct(fields) => fields.len(),
        _ => 0,
    };
    let mut written: Set<u32> = Set::new();
    // The addresses of the fields.
    let mut places: List<(ValueId, u32)> = List::new();
    for &id in insts {
        let (i, args) = (&b.insts[id], b.args(id));
        match i.op {
            Op::FieldPtr if args[0] == Val::value(var) => places.push((i.results.at(0), i.data)),
            Op::Store if args[0] == Val::value(var) => return true,
            Op::Store => {
                if let Some(place) = places.iter().find(|(p, _)| args[0] == Val::value(*p)) {
                    written.insert(place.1);
                }
            }
            _ if within(b, id, &asks) => return false,
            _ if gives(b, modes, id, var, Mode::Out) => return true,
            _ => {}
        }
        if fields > 0 && written.len() == fields {
            return true;
        }
    }
    false
}

/// Whether an instruction gives a function this variable for a parameter of this kind.
fn gives(b: &Body<Mono>, modes: &Modes, id: InstId, var: ValueId, mode: Mode) -> bool {
    let i = &b.insts[id];
    let mut args = b.args(id).iter();
    i.op == Op::Call && {
        let mut modes = modes[FuncId(i.data)].iter();
        args.any(|a| modes.next() == Some(&mode) && *a == Val::value(var))
    }
}

/// Whether the function ends with an instruction, and the caller sees what its `out` parameters have.
fn ends(b: &Body<Mono>, id: InstId) -> bool {
    b.insts[id].op == Op::Return
}

/// Whether something holds for an instruction or for one inside of it.
fn within(b: &Body<Mono>, id: InstId, holds: &impl Fn(&Body<Mono>, InstId) -> bool) -> bool {
    let mut found = holds(b, id);
    for r in b.insts[id].regions.iter() {
        b.walk_from(r, |i| found |= holds(b, i));
    }
    found
}

struct First<'a, 'b> {
    t: &'a mut Tables<'b>,
    /// The variables that have to begin with a value.
    open: Set<ValueId>,
}

impl First<'_, '_> {
    fn begin(&mut self, c: &mut Copier<'_, Mono, Mono>, var: ValueId) {
        let ty = Facts::<Mono>::pointee(self.t, c.src.values[var]);
        let zero = Val::constant(self.t.consts.add(Const::Zero(ty)));
        let place = c.val(Val::value(var), self);
        c.out.emit(Op::Store, 0, &[place, zero], &[]);
    }
}

impl Edit<Mono, Mono> for First<'_, '_> {
    fn ty(&mut self, ty: TypeId) -> TypeId {
        ty
    }
    fn constant(&mut self, c: ConstId) -> Val {
        Val::constant(c)
    }
    fn callee(&mut self, f: FuncId) -> FuncId {
        f
    }
    fn inst(&mut self, _: &mut Copier<'_, Mono, Mono>, _: InstId) -> bool {
        false
    }
    fn made(&mut self, c: &mut Copier<'_, Mono, Mono>, old: Range<ValueId>) {
        for v in old
            .iter()
            .filter(|v| self.open.contains(v))
            .collect::<List<_>>()
        {
            self.begin(c, v);
        }
    }
}
