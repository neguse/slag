//! What a program searches with an index that only the running shader knows lies in memory.
//!
//! - A list of constants is a table of the whole program, on every target. Otherwise each use would write the constants again.
//! - SPIR-V and WGSL know such an index only for memory. So everything else that is searched gets a variable of the function there.
//!
//! **Each part of a value has one variable, which is written once.**
//! A program often takes a list out of a struct right where it reads a number from it, in a loop or in several places.
//! If the list were written there, each round would write all of it again.
//! So it is written in front of the first of these places, and outside of all loops that the struct itself does not come from.

use crate::facts::{Facts, Tables, split};
use crate::tables::table;
use slag_base::{List, Map, Names, Range, Set, Table};
use slag_ir::*;

/// Puts what is searched into memory.
///
/// Passes that simplify code may put constants back, so this runs after them.
pub fn index_memory(m: &mut Module<Mono>, platform: &Platform, names: &mut Names) {
    let strict = matches!(platform.lang, Lang::Spirv | Lang::Wgsl);
    let tables = make_tables(m, strict, names);
    let (mut t, funcs) = split(m);
    for (_, f) in funcs.iter_mut() {
        let b = &f.body;
        if !b.insts.iter().any(|(id, _)| is_search(&t, b, id)) {
            continue;
        }
        let searched = match strict {
            true => Searched::find(&t, b),
            false => Searched::default(),
        };
        let mut e = Indexer {
            t: &mut t,
            strict,
            tables: &tables,
            searched,
            vars: List::new(),
        };
        f.body = Copier::run(b, &mut e);
    }
}

/// Whether an instruction reads or replaces an element at a place that only the running shader knows.
fn is_search(t: &Tables, b: &Body<Mono>, id: InstId) -> bool {
    matches!(b.insts[id].op, Op::Elem | Op::WithElem)
        && Facts::<Mono>::number(t, b.args(id)[1]).is_none()
}

/// Declares the constants that any function searches.
/// This comes first, because the functions cannot add variables of the program while they change.
fn make_tables(m: &mut Module<Mono>, strict: bool, names: &mut Names) -> Map<ConstId, GlobalId> {
    let mut found: Set<ConstId> = Set::new();
    let (mut t, funcs) = split(m);
    for (_, f) in funcs.iter() {
        let b = &f.body;
        for (id, i) in b.insts.iter() {
            if i.op == Op::Elem
                && let Some(k) = b.args(id)[0].as_const()
                && is_search(&t, b, id)
            {
                let ty = Facts::<Mono>::const_ty(&mut t, Val::constant(k));
                let wanted = match t.types.get(ty) {
                    Type::Matrix { .. } => strict,
                    ty => is_large(ty),
                };
                if wanted && !Facts::<Mono>::is_undef(&t, Val::constant(k)) {
                    found.insert(k);
                }
            }
        }
    }
    let mut tables: Map<ConstId, GlobalId> = Map::new();
    for (id, g) in m.globals.iter() {
        if let (GlobalKind::Const, Some(k)) = (g.kind, g.init) {
            tables.get_or_insert_with(k, || id);
        }
    }
    for &k in found.iter() {
        if tables.contains_key(&k) {
            continue;
        }
        let (mut t, _) = split(m);
        let ty = Facts::<Mono>::const_ty(&mut t, Val::constant(k));
        let g = m.globals.push(table(names.add("table"), ty, k));
        tables.insert(k, g);
    }
    tables
}

/// Whether SPIR-V and WGSL need memory to find a part of it with such an index. Vectors need none.
fn is_large(ty: Type) -> bool {
    matches!(
        ty,
        Type::Array { .. }
            | Type::LateArray { .. }
            | Type::Matrix { .. }
            | Type::CoopVec { .. }
            | Type::CoopMat { .. }
    )
}

/// What a function searches, apart from constants.
#[derive(Default)]
struct Searched {
    parts: List<Part>,
    /// Which part a value is.
    numbers: Map<ValueId, usize>,
    /// The parts that get into their variables in front of an instruction.
    before: Map<InstId, List<usize>>,
    /// Those that do so as soon as their value is there.
    behind: Map<ValueId, List<usize>>,
}

/// A part of a value that is always in the same place there, or the whole value.
struct Part {
    of: ValueId,
    /// The instructions that take it out, the innermost part last.
    way: List<InstId>,
    ty: TypeId,
}

impl Searched {
    fn find(t: &Tables, b: &Body<Mono>) -> Searched {
        let mut found = Searched::default();
        let mut known: Map<(ValueId, List<u64>), usize> = Map::new();
        // Where the program first takes each part out.
        let mut homes: List<Option<InstId>> = List::new();
        let defs = b.definitions();
        let places = Places::find(b);
        for &id in &b.walk() {
            if b.insts[id].op != Op::Elem || !is_search(t, b, id) {
                continue;
            }
            let v = match b.args(id)[0].as_value() {
                Some(v) if is_large(t.types.get(b.values[v])) => v,
                _ => continue,
            };
            if found.numbers.contains_key(&v) {
                continue;
            }
            let (part, way) = Part::find(t, b, &defs, v);
            let home = part.way.last().copied();
            let next = found.parts.len();
            let k = *known.get_or_insert_with((part.of, way), || next);
            if k == next {
                found.parts.push(part);
                homes.push(home);
            } else if let (Some(a), Some(b)) = (homes[k], home) {
                homes[k] = Some(places.first(a, b));
            }
            found.numbers.insert(v, k);
        }
        for (k, part) in found.parts.iter().enumerate() {
            let home = homes[k].and_then(|id| places.before_loops(b, id, part.of));
            match home {
                Some(id) => found.before.get_or_insert_with(id, List::new).push(k),
                None => found.behind.get_or_insert_with(part.of, List::new).push(k),
            }
        }
        found
    }
}

impl Part {
    /// Finds out what a value is a part of, with the numbers of the fields and elements that lead to it.
    fn find(
        t: &Tables,
        b: &Body<Mono>,
        defs: &Table<ValueId, Option<InstId>>,
        v: ValueId,
    ) -> (Part, List<u64>) {
        let ty = b.values[v];
        let (mut of, mut way, mut numbers) = (v, List::new(), List::new());
        while let Some(id) = defs[of] {
            let number = match b.insts[id].op {
                Op::Field => Some(b.insts[id].data as u64),
                Op::Elem => Facts::<Mono>::number(t, b.args(id)[1]),
                _ => None,
            };
            let from = b.args(id).first().and_then(|v| v.as_value());
            let (Some(number), Some(from)) = (number, from) else {
                break;
            };
            way.push(id);
            numbers.push(number);
            of = from;
        }
        way.reverse();
        numbers.reverse();
        (Part { of, way, ty }, numbers)
    }
}

/// Where everything in a function stands.
struct Places {
    /// The region of each instruction, and its number in the order of the program.
    insts: Table<InstId, (RegionId, usize)>,
    /// The instruction that each region belongs to, and how many others are around that one.
    regions: Table<RegionId, (Option<InstId>, usize)>,
    /// The region where each value comes from.
    values: Table<ValueId, RegionId>,
}

impl Places {
    fn find(b: &Body<Mono>) -> Places {
        let mut p = Places {
            insts: Table::new(),
            regions: Table::new(),
            values: Table::new(),
        };
        p.insts.resize(b.insts.len(), (b.root, 0));
        p.regions.resize(b.regions.len(), (None, 0));
        p.values.resize(b.values.len(), b.root);
        for (n, &id) in b.walk().iter().enumerate() {
            let i = &b.insts[id];
            p.insts[id].1 = n;
            let around = p.insts[id].0;
            for v in i.results.iter() {
                p.values[v] = around;
            }
            for r in i.regions.iter() {
                p.regions[r] = (Some(id), p.regions[around].1 + 1);
                for v in b.regions[r].params.iter() {
                    p.values[v] = r;
                }
                for &inner in b.insts_of(r) {
                    p.insts[inner].0 = r;
                }
            }
        }
        p
    }
    /// The last place that the program reaches before both instructions.
    fn first(&self, mut a: InstId, mut b: InstId) -> InstId {
        loop {
            let ((r, m), (s, n)) = (self.insts[a], self.insts[b]);
            if r == s {
                return if m < n { a } else { b };
            }
            let ((over_a, depth_a), (over_b, depth_b)) = (self.regions[r], self.regions[s]);
            if depth_a >= depth_b {
                a = over_a.expect("only the function itself is around everything");
            }
            if depth_b >= depth_a {
                b = over_b.expect("only the function itself is around everything");
            }
        }
    }
    /// The outermost loop around an instruction that this value does not come from, or the instruction itself.
    /// Nothing where the value does not exist in front of it: what a loop hands to its rounds is also there between them.
    fn before_loops(&self, b: &Body<Mono>, id: InstId, of: ValueId) -> Option<InstId> {
        let (mut found, mut at) = (id, id);
        while self.insts[at].0 != self.values[of] {
            at = self.regions[self.insts[at].0].0?;
            if b.insts[at].op == Op::Loop {
                found = at;
            }
        }
        Some(found)
    }
}

type C<'a, 'b> = &'a mut Copier<'b, Mono, Mono>;

struct Indexer<'a, 'b> {
    t: &'a mut Tables<'b>,
    strict: bool,
    tables: &'a Map<ConstId, GlobalId>,
    searched: Searched,
    /// The variable of each part.
    vars: List<Val>,
}

impl Indexer<'_, '_> {
    fn variable(&mut self, c: C, ty: TypeId) -> Val {
        let ptr = Facts::<Mono>::local(self.t, ty);
        c.out.val(Op::Var, 0, &[], ptr)
    }
    fn read(&mut self, c: C, from: Val, index: Val, space: Space, ty: TypeId) -> Val {
        let to = self.t.types.ptr(ty, space);
        let at = c.out.val(Op::ElemPtr, 0, &[from, index], to);
        c.out.val(Op::Load, 0, &[at], ty)
    }
    fn write(&mut self, c: C, parts: Option<&List<usize>>) {
        for &k in parts.into_iter().flatten() {
            let part = &self.searched.parts[k];
            let mut v = c.val(Val::value(part.of), &mut Same);
            for &id in &part.way {
                let (i, mut args) = (&c.src.insts[id], List::from(c.src.args(id)));
                args[0] = v;
                v = c
                    .out
                    .val(i.op, i.data, &args, c.src.values[i.results.at(0)]);
            }
            c.out.emit(Op::Store, 0, &[self.vars[k], v], &[]);
        }
    }
}

impl Edit<Mono, Mono> for Indexer<'_, '_> {
    fn ty(&mut self, ty: TypeId) -> TypeId {
        ty
    }
    fn constant(&mut self, k: ConstId) -> Val {
        Val::constant(k)
    }
    fn callee(&mut self, f: FuncId) -> FuncId {
        f
    }
    fn inst(&mut self, c: &mut Copier<'_, Mono, Mono>, id: InstId) -> bool {
        let parts = self.searched.before.get(&id).cloned();
        self.write(c, parts.as_ref());
        let src = c.src;
        if !is_search(self.t, src, id) {
            return false;
        }
        let (i, args) = (src.insts[id], src.args(id));
        let v = i.results.first().expect("an element is a result");
        let new = c.vals(args, self);
        let x = if i.op == Op::WithElem {
            let ty = src.values[v];
            if !self.strict || self.t.types.get(ty).width().is_some() {
                return false;
            }
            // Each change starts from the old value, so it needs a variable of its own.
            let elem = Facts::<Mono>::ty_of(self.t, &c.out, new[2]);
            let var = self.variable(c, ty);
            c.out.emit(Op::Store, 0, &[var, new[0]], &[]);
            let to = self.t.types.ptr(elem, Space::Local);
            let at = c.out.val(Op::ElemPtr, 0, &[var, new[1]], to);
            c.out.emit(Op::Store, 0, &[at, new[2]], &[]);
            c.out.val(Op::Load, 0, &[var], ty)
        } else if let Some(g) = args[0].as_const().and_then(|k| self.tables.get(&k)) {
            let from = Val::constant(self.t.consts.add(Const::Global(*g)));
            self.read(c, from, new[1], Space::Private, src.values[v])
        } else if let Some(&k) = (args[0].as_value()).and_then(|v| self.searched.numbers.get(&v)) {
            self.read(c, self.vars[k], new[1], Space::Local, src.values[v])
        } else {
            return false;
        };
        c.map(v, x);
        self.made(c, i.results);
        true
    }
    fn made(&mut self, c: &mut Copier<'_, Mono, Mono>, old: Range<ValueId>) {
        // The second region of a loop sees the parameters of the first, but not a variable that is made there.
        // So all variables are made at the start of the function, when this runs for its parameters.
        if self.vars.is_empty() {
            let types: List<TypeId> = self.searched.parts.iter().map(|p| p.ty).collect();
            for &ty in &types {
                let var = self.variable(c, ty);
                self.vars.push(var);
            }
        }
        for v in old.iter() {
            let parts = self.searched.behind.get(&v).cloned();
            self.write(c, parts.as_ref());
        }
    }
}

/// Changes nothing.
struct Same;

impl Edit<Mono, Mono> for Same {
    fn ty(&mut self, ty: TypeId) -> TypeId {
        ty
    }
    fn constant(&mut self, k: ConstId) -> Val {
        Val::constant(k)
    }
    fn callee(&mut self, f: FuncId) -> FuncId {
        f
    }
    fn inst(&mut self, _: &mut Copier<'_, Mono, Mono>, _: InstId) -> bool {
        false
    }
}
