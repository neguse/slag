//! Tables of constants, in which the program finds its way by an index.
//!
//! **A variable that never holds anything but one constant is this constant.**
//! Shaders often keep their tables in functions, and every call would fill them anew otherwise, which takes longer the longer the table is.
//!
//! **A table with numbers of less than 32 bits holds no arrays or structs.**
//! Apple's compiler for Metal reads a wrong number from a constant, without a word, when three things come together:
//! an array or struct lies inside of the constant, it holds such numbers, and only the running shader knows an index.
//! It does so with whole rows as well, and with the constants that converters make of SPIR-V, GLSL and WGSL for Apple's devices.
//! It always reads lists of numbers, vectors or matrices rightly.
//! So the numbers of each field get a list of their own here, and the program calculates the place in it.

use crate::facts::{Facts, Shape, Tables, split};
use crate::reduce;
use crate::repeat::{Repeat, UNROLLED};
use crate::statics::global_of;
use crate::values::table;
use slag_base::{Diag, Diags, List, Map, Name, Names, Set, Span, Table, Text, text};
use slag_ir::*;

/// The memory of a thread that an address leads into.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Home {
    /// A variable of the function.
    Local(ValueId),
    Static(GlobalId),
}

/// Finds the variables that the addresses of a function lead into, and calls `changed` wherever one may get another value.
///
/// It gets the value that is stored there if this is all that the variable holds afterwards.
fn homes(
    t: &Tables,
    b: &Body<Mono>,
    mut changed: impl FnMut(Home, Option<Val>),
) -> Table<ValueId, Option<Home>> {
    let mut homes = Table::new();
    homes.resize(b.values.len(), None);
    for id in b.walk() {
        let i = &b.insts[id];
        if i.op == Op::Var {
            homes[i.results.at(0)] = Some(Home::Local(i.results.at(0)));
        }
        let args = b.args(id);
        for (n, &a) in args.iter().enumerate() {
            let home = match a.as_value() {
                Some(v) => homes[v],
                None => global_of(t, a).map(Home::Static),
            };
            let Some(home) = home else {
                continue;
            };
            let is_whole = a.as_value().is_none_or(|v| home == Home::Local(v));
            match (i.op, n) {
                (Op::FieldPtr | Op::ElemPtr, 0) => homes[i.results.at(0)] = Some(home),
                // To show a variable does not change it.
                (Op::Load, 0) | (Op::Tell, 1) => {}
                (Op::Store, 0) if is_whole => changed(home, Some(args[1])),
                _ => changed(home, None),
            }
        }
    }
    homes
}

/// The constant that a value is.
///
/// Passes leave the load of a table where it is, because a constant in its place would be made at each use.
fn constant_of(t: &mut Tables, b: &Body<Mono>, defs: &Definitions, v: Val) -> Option<ConstId> {
    let mut from = v;
    let mut is_read = false;
    // The numbers of the parts, from the innermost one on.
    let mut way = List::new();
    while let Some(v) = from.as_value() {
        let d = defs[v]?;
        let args = b.args(d);
        match b.insts[d].op {
            Op::Load => is_read = true,
            Op::Field | Op::FieldPtr => way.push(b.insts[d].data),
            Op::Elem | Op::ElemPtr => {
                way.push(u32::try_from(Facts::<Mono>::number(t, args[1])?).ok()?);
            }
            _ => return None,
        }
        from = args[0];
    }
    let whole = match is_read {
        true => Facts::<Mono>::stored(t, from)?,
        false => from,
    };
    (way.iter().rev()).try_fold(whole.as_const()?, |k, &n| fold::part(t, k, n))
}

/// Makes constants of `static` arrays that nothing changes.
///
/// Other variables keep their names in the output, where somebody may look for them.
pub fn fix_statics(m: &mut Module<Mono>) {
    let mut changed: Set<GlobalId> = Set::new();
    let (t, funcs) = split(m);
    for (_, f) in funcs.iter() {
        homes(&t, &f.body, |home, _| {
            if let Home::Static(g) = home {
                changed.insert(g);
            }
        });
    }
    for (id, g) in m.globals.iter_mut() {
        // What other stages give or take is no variable of the program alone.
        let is_own = g.space == Space::Private && g.io.is_none() && g.exchange.is_none();
        if g.kind == GlobalKind::Static
            && is_own
            && g.init.is_some()
            && !changed.contains(&id)
            && contains(&m.types, &m.structs, g.ty, is_array)
        {
            g.kind = GlobalKind::Const;
        }
    }
}

fn is_array(t: Type) -> bool {
    matches!(t, Type::Array { .. } | Type::LateArray { .. })
}

/// Makes tables of variables that never hold anything but one constant.
///
/// What a program reads before it has stored something is undefined, so the constant is right there too.
pub fn fix_locals(m: &mut Module<Mono>, names: &mut Names) {
    let mut found: List<(FuncId, Fixed)> = List::new();
    let (mut t, funcs) = split(m);
    for (f, func) in funcs.iter() {
        let b = &func.body;
        if !b.insts.as_slice().iter().any(|i| i.op == Op::Var) {
            continue;
        }
        let mut stored: List<(ValueId, Option<Val>)> = List::new();
        let homes = homes(&t, b, |home, x| {
            if let Home::Local(v) = home {
                stored.push((v, x));
            }
        });
        let defs = b.definitions();
        let mut held: Map<ValueId, Option<ConstId>> = Map::new();
        for (v, x) in stored {
            let k = x.and_then(|x| constant_of(&mut t, b, &defs, x));
            let held = held.get_or_insert_with(v, || k);
            *held = held.filter(|old| k == Some(*old));
        }
        let mut fixed = Fixed {
            homes,
            constants: Map::new(),
        };
        for (&v, &k) in held.iter() {
            // Constants with addresses have to be stored in SPIR-V, and there is no better place for that than this variable.
            let is_address = |t: Type| matches!(t, Type::Ptr { .. });
            if let Some(k) = k
                && let Const::Composite(ty, _) | Const::Zero(ty) = *t.consts.get(k)
                && !contains(t.types, t.structs, ty, is_address)
            {
                fixed.constants.insert(v, k);
            }
        }
        if !fixed.constants.is_empty() {
            found.push((f, fixed));
        }
    }
    if found.is_empty() {
        return;
    }
    let mut tables: Map<ConstId, Val> = Map::new();
    let known: List<(ConstId, GlobalId)> = (m.globals.iter())
        .filter(|(_, g)| g.kind == GlobalKind::Const)
        .filter_map(|(id, g)| Some((g.init?, id)))
        .collect();
    for (k, g) in known {
        let at = m.global_addr(g);
        tables.get_or_insert_with(k, || at);
    }
    for (f, fixed) in &found {
        for (&v, &k) in fixed.constants.iter() {
            if tables.contains_key(&k) {
                continue;
            }
            let b = &m.funcs[*f].body;
            let var = (b.insts.iter()).find(|(_, i)| i.op == Op::Var && i.results.at(0) == v);
            let name = match var.map(|(_, i)| Name(i.data)) {
                Some(name) if name != Name::NONE => name,
                _ => names.add("table"),
            };
            let (mut t, _) = split(m);
            let ty = Facts::<Mono>::const_ty(&mut t, Val::constant(k));
            let g = m.globals.push(table(name, ty, k));
            let at = m.global_addr(g);
            tables.insert(k, at);
        }
    }
    let (mut t, funcs) = split(m);
    for (f, fixed) in &found {
        let mut edit = Fixer {
            t: &mut t,
            fixed,
            tables: &tables,
            shown: Map::new(),
        };
        funcs[*f].body = Copier::run(&funcs[*f].body, &mut edit);
    }
}

type Definitions = Table<ValueId, Option<InstId>>;

/// The variables of a function that are constants.
struct Fixed {
    homes: Table<ValueId, Option<Home>>,
    constants: Map<ValueId, ConstId>,
}

struct Fixer<'a, 'b> {
    t: &'a mut Tables<'b>,
    fixed: &'a Fixed,
    /// The address of the table for each constant.
    tables: &'a Map<ConstId, Val>,
    /// What stands for the variables that a debugger shows.
    shown: Map<ValueId, Val>,
}

impl Fixer<'_, '_> {
    /// The variable that an address leads into if it is a constant, with its value.
    fn constant_at(&self, at: Val) -> Option<(ValueId, ConstId)> {
        let Some(Home::Local(v)) = self.fixed.homes[at.as_value()?] else {
            return None;
        };
        Some((v, *self.fixed.constants.get(&v)?))
    }
}

impl Edit<Mono, Mono> for Fixer<'_, '_> {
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
        let src = c.src;
        let i = src.insts[id];
        let args = src.args(id);
        let at = match i.op {
            Op::Var => Some(Val::value(i.results.at(0))),
            Op::Tell => args.get(1).copied(),
            _ => args.first().copied(),
        };
        let Some((v, k)) = at.and_then(|at| self.constant_at(at)) else {
            return false;
        };
        match i.op {
            Op::Var => {
                c.map(v, self.tables[&k]);
                if i.flags & flags::SHOWN != 0 {
                    let ty = Facts::<Mono>::const_ty(self.t, Val::constant(k));
                    let shown = c.out.val(Op::Shown, i.data, &[], ty);
                    self.shown.insert(v, shown);
                }
            }
            Op::Store => {
                if let Some(&shown) = self.shown.get(&v) {
                    c.out.emit(Op::Tell, 0, &[shown, Val::constant(k)], &[]);
                }
            }
            // It names a parameter of a function that got the address, and a debugger only follows addresses of variables.
            Op::Tell => {}
            Op::FieldPtr | Op::ElemPtr => {
                let part = i.results.at(0);
                let to = Facts::<Mono>::pointee(self.t, src.values[part]);
                let ty = self.t.types.ptr(to, Space::Private);
                let args = c.vals(args, self);
                let at = c.out.val(i.op, i.data, &args, ty);
                c.map(part, at);
            }
            _ => return false,
        }
        true
    }
}

/// The most numbers, vectors and matrices in all lists of one constant.
///
/// A constant of zeros is short however large its type is, but a list names every element.
const MOST: u64 = 1 << 20;

/// Replaces such a constant wherever the program takes a part of it that only the running shader knows.
/// What uses it as a whole keeps it.
///
/// Passes that simplify code may put constants back, so this runs after them.
pub fn split_tables(
    m: &mut Module<Mono>,
    platform: &Platform,
    names: &mut Names,
    diags: &mut Diags,
) -> Option<()> {
    // DXC makes one list of an array of arrays itself.
    if platform.lang.is_d3d() {
        return Some(());
    }
    let mut found: Map<ConstId, (Name, Span)> = Map::new();
    let mut users: Set<FuncId> = Set::new();
    let (mut t, funcs) = split(m);
    for (f, func) in funcs.iter() {
        let b = &func.body;
        searched(&mut t, b, |t, (k, g), id| {
            users.insert(f);
            let known = found.get_or_insert_with(k, || (Name::NONE, Span::at(b.insts[id].loc, 1)));
            if let Some(g) = g {
                *known = (t.globals[g].name, t.globals[g].span);
            }
        });
    }
    let mut lists: Map<ConstId, List<Leaf>> = Map::new();
    for (&k, &(name, span)) in found.iter() {
        let name = match name {
            Name::NONE => names.add("table"),
            name => name,
        };
        let leaves = lists_of(m, k, (name, span), names, diags)?;
        lists.insert(k, leaves);
    }
    let (mut t, funcs) = split(m);
    for &f in users.iter() {
        let b = &funcs[f].body;
        let mut places = Table::new();
        places.resize(b.values.len(), None);
        let mut edit = Splitter {
            t: &mut t,
            lists: &lists,
            places,
            needed: needed(b),
            extents: Map::new(),
        };
        funcs[f].body = Copier::run(b, &mut edit);
    }
    Some(())
}

/// A constant with its variable if it has one.
type Origin = (ConstId, Option<GlobalId>);

/// The constant that an instruction takes a part of or reads.
fn origin(t: &Tables, op: Op, from: Val) -> Option<Origin> {
    let k = from.as_const()?;
    match op {
        Op::Elem | Op::Field => Some((k, None)),
        Op::ElemPtr | Op::FieldPtr | Op::Load => match *t.consts.get(k) {
            Const::Global(g) if t.globals[g].kind == GlobalKind::Const => {
                Some((t.globals[g].init?, Some(g)))
            }
            _ => None,
        },
        _ => None,
    }
}

/// Finds the constants that Apple's compiler could read wrongly and in which a function searches by an index.
fn searched(t: &mut Tables, b: &Body<Mono>, mut found: impl FnMut(&Tables, Origin, InstId)) {
    let mut origins: Table<ValueId, Option<Origin>> = Table::new();
    origins.resize(b.values.len(), None);
    for id in b.walk() {
        let i = &b.insts[id];
        let args = b.args(id);
        let from = match (i.op, args.first()) {
            (Op::ElemPtr | Op::FieldPtr | Op::Load | Op::Elem | Op::Field, Some(from)) => from,
            _ => continue,
        };
        let from = match from.as_value() {
            Some(v) => origins[v],
            None => origin(t, i.op, *from),
        };
        let Some((k, g)) = from else {
            continue;
        };
        origins[i.results.at(0)] = Some((k, g));
        let is_search =
            matches!(i.op, Op::ElemPtr | Op::Elem) && Facts::<Mono>::number(t, args[1]).is_none();
        if is_search
            && let Const::Composite(ty, _) = *t.consts.get(k)
            && is_misread(t, ty)
        {
            found(t, (k, g), id);
        }
    }
}

/// Whether an array or struct inside of this type holds numbers of less than 32 bits.
fn is_misread(t: &Tables, ty: TypeId) -> bool {
    let is_small = |t: Type| t.scalar().is_some_and(|s| s.bits() < 32);
    let is_misread = |part: TypeId| {
        let is_whole = matches!(
            t.types.get(part),
            Type::Array { .. } | Type::LateArray { .. } | Type::Struct(_)
        );
        is_whole && contains(t.types, t.structs, part, is_small)
    };
    match t.types.get(ty) {
        Type::Array { elem, .. } => is_misread(elem),
        Type::Struct(s) => t.structs[s].fields.iter().any(|f| is_misread(f.ty)),
        _ => false,
    }
}

/// Finds the values that are used by something else than an instruction that takes a part of them.
fn needed(b: &Body<Mono>) -> Table<ValueId, bool> {
    let mut needed = Table::new();
    needed.resize(b.values.len(), false);
    for (id, i) in b.insts.iter() {
        let takes_a_part = matches!(
            i.op,
            Op::ElemPtr | Op::FieldPtr | Op::Load | Op::Elem | Op::Field
        );
        for v in b.args(id)[takes_a_part as usize..].iter() {
            if let Some(v) = v.as_value() {
                needed[v] = true;
            }
        }
    }
    needed
}

/// How much is in a value.
#[derive(Clone, Copy)]
struct Extent {
    /// Numbers, vectors and matrices. All of them count as one here, and so do arrays whose length the host sets.
    parts: u64,
    /// The same, but with one element of each array.
    lists: u64,
}

fn extent(t: &Tables, ty: TypeId, known: &mut Map<TypeId, Extent>) -> Extent {
    if let Some(&e) = known.get(&ty) {
        return e;
    }
    let e = match t.types.get(ty) {
        Type::Array { elem, len, .. } => {
            let e = extent(t, elem, known);
            Extent {
                parts: e.parts.saturating_mul(len as u64),
                ..e
            }
        }
        Type::Struct(s) => {
            let none = Extent { parts: 0, lists: 0 };
            let fields = t.structs[s].fields.iter();
            fields.fold(none, |all, f| {
                let e = extent(t, f.ty, known);
                Extent {
                    parts: all.parts.saturating_add(e.parts),
                    lists: all.lists.saturating_add(e.lists),
                }
            })
        }
        _ => Extent { parts: 1, lists: 1 },
    };
    known.insert(ty, e);
    e
}

/// What all elements of a constant have in one field.
#[derive(Clone, Copy)]
enum Leaf {
    /// The address of a list, and the type of what is in it.
    List(Val, TypeId),
    /// All elements have the same.
    Same(ConstId),
}

/// Makes the lists of a constant, in the order of its fields. Their names begin with that of the constant.
fn lists_of(
    m: &mut Module<Mono>,
    k: ConstId,
    (name, span): (Name, Span),
    names: &mut Names,
    diags: &mut Diags,
) -> Option<List<Leaf>> {
    let (mut t, _) = split(m);
    let ty = Facts::<Mono>::const_ty(&mut t, Val::constant(k));
    let known = &mut Map::new();
    let size = extent(&t, ty, known);
    if size.parts.max(size.lists) > MOST {
        let what = text!("an index into a constant that holds more than {MOST} numbers in arrays");
        let help = "keep the numbers in a buffer, or give each of them 32 bits";
        diags.push(Diag::unsupported(span, what).help(help));
        return None;
    }
    let mut fields = List::new();
    name_leaves(&t, ty, Text::from(names.get(name)), names, &mut fields);
    let mut lists: List<List<ConstId>> = fields.iter().map(|_| List::new()).collect();
    gather(&mut t, k, ty, &mut lists, known);
    let mut leaves = List::new();
    for ((ty, name), list) in fields.iter().zip(lists) {
        let first = list.first().copied();
        leaves.push(match first {
            Some(k) if list.iter().any(|other| *other != k) => {
                let whole = m.types.array(*ty, list.len() as u32);
                let init = m.consts.add(Const::Composite(whole, list));
                let list = m.globals.push(Global {
                    span,
                    ..table(names.add(name), whole, init)
                });
                Leaf::List(m.global_addr(list), *ty)
            }
            Some(k) => Leaf::Same(k),
            None => Leaf::Same(m.consts.add(Const::Undef(*ty))),
        });
    }
    Some(leaves)
}

/// Gives the type and the name of each list. The name is that of the constant with those of the fields that lead there.
fn name_leaves(t: &Tables, ty: TypeId, name: Text, names: &Names, out: &mut List<(TypeId, Text)>) {
    match t.types.get(ty) {
        Type::Array { elem, .. } => name_leaves(t, elem, name, names, out),
        Type::Struct(s) => {
            for f in &t.structs[s].fields {
                let name = text!("{name}_{}", names.get(f.name));
                name_leaves(t, f.ty, name, names, out);
            }
        }
        _ => out.push((ty, name)),
    }
}

/// Appends what a constant holds to its lists.
fn gather(
    t: &mut Tables,
    k: ConstId,
    ty: TypeId,
    lists: &mut [List<ConstId>],
    known: &mut Map<TypeId, Extent>,
) {
    let part =
        |t: &mut Tables, n| fold::part(t, k, n).expect("a constant has a value for each part");
    match Facts::<Mono>::shape(t, ty) {
        Shape::Struct(fields) => {
            let mut first = 0;
            for (n, &ty) in fields.iter().enumerate() {
                let k = part(t, n as u32);
                gather(t, k, ty, &mut lists[first..], known);
                first += extent(t, ty, known).lists as usize;
            }
        }
        Shape::Array(elem, len) => {
            for n in 0..len {
                let k = part(t, n);
                gather(t, k, elem, lists, known);
            }
        }
        _ => lists[0].push(k),
    }
}

/// The part of a constant that a value of the source is, or that an address leads to.
#[derive(Clone)]
struct Place<'a> {
    ty: TypeId,
    /// Begins with the lists for what is in this part. It is empty when all of the part is zero.
    lists: &'a [Leaf],
    /// Where the part begins in each of them.
    index: Val,
    /// The rest of the way when it goes on into a vector or matrix, with the type of each part.
    inside: List<(Val, TypeId)>,
    /// Whether the whole way is known, so that every compiler finds the part where it is.
    is_known: bool,
}

struct Splitter<'a, 'b> {
    t: &'a mut Tables<'b>,
    lists: &'a Map<ConstId, List<Leaf>>,
    places: Table<ValueId, Option<Place<'a>>>,
    needed: Table<ValueId, bool>,
    extents: Map<TypeId, Extent>,
}

type C<'a, 'b> = &'a mut Copier<'b, Mono, Mono>;

impl<'a> Splitter<'a, '_> {
    fn emit(&mut self, c: C, op: Op, args: &[Val], ty: TypeId) -> Val {
        reduce::val(self.t, &mut c.out, op, 0, args, ty)
    }
    fn uint(&mut self, n: u32) -> Val {
        Facts::<Mono>::uint(self.t, n)
    }
    /// Where an instruction starts that takes a part.
    fn start(&mut self, op: Op, from: Val) -> Option<Place<'a>> {
        match from.as_value() {
            Some(v) => self.places[v].clone(),
            None => {
                let (k, _) = origin(self.t, op, from)?;
                Some(Place {
                    lists: self.lists.get(&k)?,
                    ty: Facts::<Mono>::const_ty(self.t, Val::constant(k)),
                    index: self.uint(0),
                    inside: List::new(),
                    is_known: true,
                })
            }
        }
    }
    fn field(&mut self, p: &Place<'a>, n: u32) -> Place<'a> {
        let Shape::Struct(fields) = Facts::<Mono>::shape(self.t, p.ty) else {
            unreachable!("only a struct has fields");
        };
        let before = &fields[..n as usize];
        let skipped = before
            .iter()
            .map(|&ty| extent(self.t, ty, &mut self.extents).lists);
        let skipped = skipped.fold(0, u64::saturating_add) as usize;
        Place {
            ty: fields[n as usize],
            lists: p.lists.get(skipped..).unwrap_or_default(),
            ..p.clone()
        }
    }
    /// An element, component or row.
    fn elem(&mut self, c: C, p: &Place<'a>, k: Val) -> Place<'a> {
        let mut p = p.clone();
        p.is_known &= Facts::<Mono>::number(self.t, k).is_some();
        match Facts::<Mono>::shape(self.t, p.ty) {
            Shape::Array(elem, len) => {
                let uint = Facts::<Mono>::uint_ty(self.t);
                let (k, len) = (self.emit(c, Op::Cast, &[k], uint), self.uint(len));
                let first = self.emit(c, Op::Mul, &[p.index, len], uint);
                p.index = self.emit(c, Op::Add, &[first, k], uint);
                p.ty = elem;
            }
            // Nothing but zeros can fill an array whose length the host sets.
            Shape::Open(elem) => {
                p.lists = &[];
                p.ty = elem;
            }
            Shape::Vector(part, _) | Shape::Matrix(part, _) | Shape::Coop(part, _) => {
                p.inside.push((k, part));
                p.ty = part;
            }
            Shape::Scalar | Shape::Struct(_) | Shape::Other => unreachable!("it has no elements"),
        }
        p
    }
    fn read(&mut self, c: C, p: &Place<'a>) -> Val {
        let Some(&leaf) = p.lists.first() else {
            return Val::constant(self.t.consts.add(match self.t.types.get(p.ty) {
                Type::Scalar(s) => Const::Scalar(s, 0),
                _ => Const::Zero(p.ty),
            }));
        };
        let mut parts = List::new();
        match Facts::<Mono>::shape(self.t, p.ty) {
            Shape::Struct(fields) => {
                for n in 0..fields.len() as u32 {
                    let p = self.field(p, n);
                    parts.push(self.read(c, &p));
                }
            }
            Shape::Array(_, len) => {
                if extent(self.t, p.ty, &mut self.extents).parts > UNROLLED as u64 {
                    return self.read_long(c, p, len);
                }
                for n in 0..len {
                    let n = self.uint(n);
                    let p = self.elem(c, p, n);
                    parts.push(self.read(c, &p));
                }
            }
            _ => return self.read_one(c, p, leaf),
        }
        self.emit(c, Op::Make, &parts, p.ty)
    }
    fn read_long(&mut self, c: C, p: &Place<'a>, len: u32) -> Val {
        let var = Facts::<Mono>::local(self.t, p.ty);
        let var = c.out.val(Op::Var, 0, &[], var);
        let len = self.uint(len);
        let l = Repeat::open(self.t, &mut c.out, len);
        let from = self.elem(c, p, l.round);
        let x = self.read(c, &from);
        let to = Facts::<Mono>::local(self.t, from.ty);
        let to = c.out.val(Op::ElemPtr, 0, &[var, l.round], to);
        c.out.emit(Op::Store, 0, &[to, x], &[]);
        l.close(self.t, &mut c.out);
        c.out.val(Op::Load, 0, &[var], p.ty)
    }
    /// A number, vector or matrix, or something in it.
    fn read_one(&mut self, c: C, p: &Place<'a>, leaf: Leaf) -> Val {
        match leaf {
            Leaf::List(list, ty) => {
                let to = self.t.types.ptr(ty, Space::Private);
                let mut at = c.out.val(Op::ElemPtr, 0, &[list, p.index], to);
                for &(k, ty) in &p.inside {
                    let to = self.t.types.ptr(ty, Space::Private);
                    at = c.out.val(Op::ElemPtr, 0, &[at, k], to);
                }
                c.out.val(Op::Load, 0, &[at], p.ty)
            }
            Leaf::Same(k) => {
                let mut v = Val::constant(k);
                for &(k, ty) in &p.inside {
                    v = self.emit(c, Op::Elem, &[v, k], ty);
                }
                v
            }
        }
    }
}

impl Edit<Mono, Mono> for Splitter<'_, '_> {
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
        let src = c.src;
        let i = src.insts[id];
        let args = src.args(id);
        let from = match i.op {
            Op::ElemPtr | Op::FieldPtr | Op::Load | Op::Elem | Op::Field => {
                self.start(i.op, args[0])
            }
            _ => None,
        };
        let Some(from) = from else {
            return false;
        };
        let p = match i.op {
            Op::ElemPtr | Op::Elem => {
                let k = c.val(args[1], self);
                self.elem(c, &from, k)
            }
            Op::FieldPtr | Op::Field => self.field(&from, i.data),
            _ => from,
        };
        let v = i.results.first().expect("a part is a result");
        let ty = src.values[v];
        let shape = Facts::<Mono>::shape(self.t, ty);
        let is_address = matches!(i.op, Op::ElemPtr | Op::FieldPtr);
        let has_parts = matches!(shape, Shape::Struct(_) | Shape::Array(..));
        let new = match self.needed[v] {
            _ if p.is_known => None,
            // Functions get copies, so nothing else takes an address of a constant. If it did, it would find the whole constant there.
            true if is_address => None,
            false if is_address || has_parts => {
                // Whatever takes a part of it goes on from the place.
                Some(Facts::<Mono>::undef(self.t, ty))
            }
            _ => Some(self.read(c, &p)),
        };
        if is_address || has_parts {
            self.places[v] = Some(p);
        }
        if let Some(new) = new {
            c.map(v, new);
        }
        new.is_some()
    }
}
