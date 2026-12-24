//! Loads only the parts of a value that somebody looks at.
//!
//! A method takes its struct by value, so a call loads all of it, with every array in it.
//! Where memory keeps the arrays in another form than values have, that is a loop over all elements for each call.
//! [`readers`] finds the functions that look at parts of such a parameter, and the caller puts them in the place of their calls.
//! [`narrow`] then loads the parts alone.

use crate::facts::{Facts, Tables, has_resource, split};
use slag_base::{List, Map, Set, Table};
use slag_ir::*;

/// How many numbers a parameter has to have before its function is copied for them.
const LARGE: u64 = 16;
/// The instructions of a function that is copied for more than one call. The loop over an array that a copy saves is about as long.
const MOST: usize = 32;

fn holds_array(types: &Types, structs: &Structs, t: TypeId) -> bool {
    contains(types, structs, t, |t| matches!(t, Type::Array { .. }))
}

/// The numbers in a value of each type. Types contain only those that were added before them, or a round more is needed.
fn sizes(types: &Types, structs: &Structs) -> Table<TypeId, u64> {
    let mut all: Table<TypeId, u64> = Table::new();
    all.resize(types.len(), 1);
    loop {
        let mut changed = false;
        for (id, t) in types.iter() {
            let n = match t {
                Type::Vector(_, n) => n as u64,
                Type::Matrix { rows, cols, .. } => rows as u64 * cols as u64,
                Type::Array { elem, len, .. } => all[elem].saturating_mul(len as u64),
                Type::Struct(s) => {
                    let fields = structs[s].fields.iter();
                    fields.fold(0, |n: u64, f| n.saturating_add(all[f.ty]))
                }
                _ => continue,
            };
            changed |= all[id] != n;
            all[id] = n;
        }
        if !changed {
            return all;
        }
    }
}

/// The instructions that use each value, once for each operand.
fn users<P: Phase>(b: &Body<P>) -> Table<ValueId, List<InstId>> {
    let mut all: Table<ValueId, List<InstId>> = Table::new();
    all.resize(b.values.len(), List::new());
    for &i in b.order.as_slice() {
        for v in b.args(i).iter().filter_map(|a| a.as_value()) {
            all[v].push(i);
        }
    }
    all
}

/// The functions that have a large parameter with an array and look only at parts of it.
///
/// `order` has callees first, because a method that passes its struct on to such a function is one itself.
pub fn readers<P: Expanded>(m: &Module<P>, order: &[FuncId]) -> Table<FuncId, bool> {
    let mut found: Table<FuncId, bool> = m.funcs.ids().map(|_| false).collect();
    let sizes = sizes(&m.types, &m.structs);
    let is_large = |t: TypeId| {
        sizes[t] >= LARGE
            && holds_array(&m.types, &m.structs, t)
            && !has_resource(&m.types, &m.structs, t)
    };
    let has_large = |f: FuncId| {
        let b = &m.funcs[f].body;
        b.params().iter().any(|p| is_large(b.values[p]))
    };
    if !order.iter().any(|&f| has_large(f)) {
        return found;
    }
    let mut calls: Table<FuncId, u32> = m.funcs.ids().map(|_| 0).collect();
    for &f in order {
        let b = &m.funcs[f].body;
        for i in b.order.as_slice().iter().map(|&i| &b.insts[i]) {
            if i.op.names_function() {
                calls[FuncId(i.data)] += 1;
            }
        }
    }
    for &f in order.iter().filter(|&&f| has_large(f)) {
        let b = &m.funcs[f].body;
        if b.insts.len() > MOST && calls[f] > 1 {
            continue;
        }
        let users = users(b);
        let looks_at_parts = |v: ValueId| {
            users[v].iter().all(|&i| match b.insts[i].op {
                Op::Field | Op::Elem => true,
                Op::Call => found[FuncId(b.insts[i].data)],
                _ => false,
            })
        };
        let mut large = b.params().iter().filter(|&p| is_large(b.values[p]));
        found[f] = large.any(looks_at_parts);
    }
    found
}

/// Replaces loads whose value is only taken apart by loads of the parts. Tells whether there were any.
pub fn narrow_all(m: &mut Module<Mono>, order: &[FuncId]) -> bool {
    let (mut t, funcs) = split(m);
    let sizes = sizes(t.types, t.structs);
    let mut any = false;
    for &f in order {
        any |= narrow(&mut funcs[f].body, &mut t, &sizes);
    }
    any
}

fn narrow(body: &mut Body<Mono>, t: &mut Tables, sizes: &Table<TypeId, u64>) -> bool {
    let b = &*body;
    let space_of = |v: Val| match v.operand::<ConstId>() {
        Operand::Value(v) => match t.types.get(b.values[v]) {
            Type::Ptr { space, .. } => Some(space),
            _ => None,
        },
        Operand::Const(c) => match *t.consts.get(c) {
            Const::Global(g) => Some(t.globals[g].space),
            _ => None,
        },
    };
    let is_whole = |i: &InstId| {
        let i = &b.insts[*i];
        i.op == Op::Load && {
            let ty = b.values[i.results.at(0)];
            holds_array(t.types, t.structs, ty) && !has_resource(t.types, t.structs, ty)
        }
    };
    let loads: List<InstId> = b
        .order
        .as_slice()
        .iter()
        .copied()
        .filter(is_whole)
        .collect();
    if loads.is_empty() {
        return false;
    }
    // Between two instructions with the same number, nothing writes to memory and no region starts or ends.
    let mut times: Table<InstId, u32> = Table::new();
    times.resize(b.insts.len(), 0);
    let mut now = 0;
    for i in b.walk() {
        times[i] = now;
        let op = b.insts[i].op;
        if !matches!(op.effect(), Effect::Pure | Effect::Reads) && op != Op::Var {
            now += 1;
        }
    }
    let users = users(b);
    let mut parts: Table<InstId, bool> = Table::new();
    parts.resize(b.insts.len(), false);
    let mut fixed: Map<InstId, List<InstId>> = Map::new();
    for load in loads {
        let space = space_of(b.args(load)[0]);
        let never_changes = matches!(space, Some(Space::Uniform | Space::Push));
        let is_buffer =
            never_changes || space.is_some_and(|s| s.is_device() || s == Space::Storage);
        let mut read = 0;
        // Whether the address of a part is known where the whole value is loaded.
        let mut open = List::from([(b.insts[load].results.at(0), true)]);
        let (mut early, mut late) = (List::new(), List::new());
        let mut is_apart = true;
        while let Some((v, is_known)) = open.pop() {
            for &i in &users[v] {
                let is_known = is_known
                    && match b.insts[i].op {
                        Op::Field => true,
                        Op::Elem => is_inside(t, b.values[v], b.args(i)[1]),
                        _ => false,
                    };
                let takes = matches!(b.insts[i].op, Op::Field | Op::Elem);
                is_apart &= takes && (is_known || never_changes || times[i] == times[load]);
                if !is_apart {
                    break;
                }
                match is_known {
                    true => early.push(i),
                    false => late.push(i),
                }
                let part = b.insts[i].results.at(0);
                if holds_array(t.types, t.structs, b.values[part]) {
                    open.push((part, is_known));
                } else {
                    read += sizes[b.values[part]];
                }
            }
        }
        // Where memory keeps values in their own form, one load of everything is shorter than one for each part.
        let whole = b.values[b.insts[load].results.at(0)];
        let is_better = is_buffer || !late.is_empty() || read < sizes[whole];
        if is_apart && is_better && early.len() + late.len() > 0 {
            for &i in early.iter().chain(&late).chain(&[load]) {
                parts[i] = true;
            }
            fixed.insert(load, early);
        }
    }
    if fixed.is_empty() {
        return false;
    }
    let new = Copier::run(
        b,
        &mut Narrow {
            t,
            parts: &parts,
            fixed: &fixed,
            places: Map::new(),
            early: Set::new(),
            known: Map::new(),
        },
    );
    *body = new;
    true
}

/// Whether the index is a number that the array has.
fn is_inside(t: &Tables, array: TypeId, index: Val) -> bool {
    let len = match t.types.get(array) {
        Type::Array { len, .. } => len as u64,
        _ => 0,
    };
    Facts::<Mono>::number(t, index).is_some_and(|n| n < len)
}

struct Narrow<'a, 'b> {
    t: &'a mut Tables<'b>,
    /// The loads that go away, and what takes their values apart.
    parts: &'a Table<InstId, bool>,
    /// For each load, the parts that are read in its place, each after the one that contains it.
    ///
    /// There the memory still has the right content, and a branch that only computes with the part can become a choice.
    fixed: &'a Map<InstId, List<InstId>>,
    /// The address of each value that is not loaded any more, and how its memory is used.
    places: Map<ValueId, (Val, u32)>,
    /// What has been read in the place of its load.
    early: Set<InstId>,
    /// The parts that have been read in the place of the current load, by the address of the whole and the field or the index.
    known: Map<(Val, u32, Option<Val>), Val>,
}

impl Narrow<'_, '_> {
    fn part(&mut self, c: &mut Copier<'_, Mono, Mono>, id: InstId, is_early: bool) {
        let i = c.src.insts[id];
        let args = c.src.args(id);
        let part = i.results.at(0);
        let ty = c.src.values[part];
        let whole = args[0].as_value().expect("a load has given it");
        let (from, how) = self.places[&whole];
        let ptr = Facts::<Mono>::ty_of(self.t, &c.out, from);
        let Type::Ptr { space, .. } = self.t.types.get(ptr) else {
            unreachable!("a load has an address");
        };
        let ptr = self.t.types.ptr(ty, space);
        let (op, index) = match i.op {
            Op::Field => (Op::FieldPtr, None),
            _ => (Op::ElemPtr, Some(c.val(args[1], self))),
        };
        // Only what stands in the place of the load comes before everything that asks for the same part.
        let key = (from, i.data, index);
        let known = self.known.get(&key).copied().filter(|_| is_early);
        let holds_array = holds_array(self.t.types, self.t.structs, ty);
        let v = known.unwrap_or_else(|| {
            let steps: List<Val> = [from].into_iter().chain(index).collect();
            let at = c.out.val(op, i.data, &steps, ptr);
            match holds_array {
                true => at,
                false => c.out.val(Op::Load, how, &[at], ty),
            }
        });
        if is_early {
            self.known.insert(key, v);
        }
        match holds_array {
            true => _ = self.places.insert(part, (v, how)),
            false => c.map(part, v),
        }
    }
}

impl Edit<Mono, Mono> for Narrow<'_, '_> {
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
        if !self.parts[id] {
            return false;
        }
        let i = c.src.insts[id];
        if i.op == Op::Load {
            let at = c.val(c.src.args(id)[0], self);
            self.places.insert(i.results.at(0), (at, i.data));
            // The memory may have changed since the last load, and that one may be in a branch that did not run.
            self.known.clear();
            let fixed = self.fixed;
            for &part in fixed.get(&id).into_iter().flatten() {
                self.part(c, part, true);
                self.early.insert(part);
            }
        } else if !self.early.contains(&id) {
            self.part(c, id, false);
        }
        true
    }
}
