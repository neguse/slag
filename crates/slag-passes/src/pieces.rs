//! Values that exist once for each vertex or primitive.
//!
//! A geometry or hull shader receives arrays of vertices, and a geometry or mesh shader gives vertices one by one.
//! Few targets have these as arrays of the structs of the source. Many have an array for each member, and some have no address at all.
//! So a function of the source is changed before the entry point runs it: each access finds the parts of its vertex.

use crate::calls;
use crate::entry::{Arg, At, Inner, Leaf, Part, Payload, Pile, Piles, Slot, Tree, convert};
use crate::facts::{Facts, Tables, split};
use crate::payload::send;
use slag_base::{Diag, Diags, List, Loc, Map, Names, Set, Span};
use slag_ir::*;

/// Puts functions into the entry points of these stages when only an entry point can do their work:
/// those that receive a place for vertices, those that end an amplification shader, and those that call one of these.
pub fn inline_users(
    m: &mut Module<Mono>,
    room: &mut Room,
    names: &Names,
    diags: &mut Diags,
) -> Option<()> {
    let is_outlet = |m: &Module<Mono>, ty: TypeId| {
        let ty = match m.types.get(ty) {
            Type::Ptr { to, .. } => to,
            _ => ty,
        };
        let is_outlet = |t| matches!(t, Type::Outlet { .. });
        contains(&m.types, &m.structs, ty, is_outlet)
    };
    let uses = |m: &Module<Mono>, f: &Func<Mono>| {
        let b = &f.body;
        b.params().iter().any(|v| is_outlet(m, b.values[v]))
            || b.order.as_slice().iter().any(|&i| {
                let i = &b.insts[i];
                i.op == Op::DispatchMesh || i.op == Op::MeshCounts
            })
    };
    if !m
        .funcs
        .iter()
        .any(|(_, f)| uses(m, f) || fills_place(&f.body))
    {
        return Some(());
    }
    let order = calls::callees_first(m, names, diags)?;
    let users = calls::reaching(&m.funcs, &order, |f| uses(m, f));
    calls::copy_arguments(m);
    calls::inline(m, &order, room, diags, |_, f| users[f])?;
    check_reads(m, diags)?;
    // Copies of parameters disappear here, so each use names its parameter.
    let entries: Set<FuncId> = m.entries.iter().map(|(_, e)| e.func).collect();
    let (mut t, funcs) = split(m);
    for (f, func) in funcs.iter_mut() {
        let fills = fills_place(&func.body);
        if fills || entries.contains(&f) {
            crate::clean(&mut func.body, &mut t);
        }
        if fills {
            let mut unseen = Unseen {
                t: &mut t,
                inside: Set::new(),
                handed_on: None,
            };
            func.body = Copier::run(&func.body, &mut unseen);
            if let Some(loc) = unseen.handed_on {
                let what = "the address of something in 'OutputVertices' that was never set";
                let help = "write to the parameter of the entry point that has this type";
                diags.push(Diag::unsupported(Span::at(loc, 1), what, help));
                return None;
            }
        }
    }
    Some(())
}

/// Whether a function gives something to a place for vertices.
fn fills_place(b: &Body<Mono>) -> bool {
    let is_giving = |op: Op| {
        matches!(
            op,
            Op::OutletPtr | Op::OutletSet | Op::EmitVertex | Op::EndStrip
        )
    };
    b.order.as_slice().iter().any(|&i| is_giving(b.insts[i].op))
}

/// Leaves out what goes to a place that is no parameter of the entry point, because no other stage ever gets it.
///
/// Such a place is a variable of the source that nothing has set. Targets have no value that could stand for it.
struct Unseen<'a, 'b> {
    t: &'a mut Tables<'b>,
    /// The addresses in it.
    inside: Set<ValueId>,
    /// Something that needs such an address for more than to write there.
    handed_on: Option<Loc>,
}

impl Edit<Mono, Mono> for Unseen<'_, '_> {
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
        let i = &c.src.insts[id];
        let args = c.src.args(id);
        let Some(&first) = args.first() else {
            return false;
        };
        let is_inside = |v: &Val| v.as_value().is_some_and(|v| self.inside.contains(&v));
        let is_unseen = match i.op {
            Op::OutletPtr | Op::OutletSet | Op::EmitVertex | Op::EndStrip => {
                Facts::<Mono>::is_undef(self.t, first)
            }
            Op::FieldPtr | Op::ElemPtr | Op::PtrCast | Op::Store | Op::StoreSwizzle => {
                is_inside(&first)
            }
            _ => false,
        };
        if !is_unseen && args.iter().any(is_inside) {
            self.handed_on.get_or_insert(i.loc);
        }
        if let Some(v) = i.results.first().filter(|_| is_unseen) {
            self.inside.insert(v);
            let none = Facts::<Mono>::undef(self.t, c.src.values[v]);
            c.map(v, none);
        }
        is_unseen
    }
}

/// Refuses to read what a mesh shader has given, before anything replaces the reads by the values that were written.
fn check_reads(m: &Module<Mono>, diags: &mut Diags) -> Option<()> {
    let before = diags.errors();
    for (_, f) in m.funcs.iter() {
        let b = &f.body;
        let mut given: Set<ValueId> = Set::new();
        for &i in b.order.as_slice() {
            let inst = &b.insts[i];
            let is_given = |a: &Val| a.as_value().is_some_and(|v| given.contains(&v));
            let args = b.args(i);
            let reads = match inst.op {
                Op::Load | Op::Atomic => args.first().is_some_and(is_given),
                // A function that may change a value gets a copy of it, except for one that only writes.
                Op::Call => args
                    .iter()
                    .zip(&m.funcs[FuncId(inst.data)].params)
                    .any(|(a, p)| p.mode != Mode::Out && is_given(a)),
                _ => false,
            };
            if reads {
                diags.push(
                    Diag::error(
                        54005,
                        Span::at(inst.loc, 1),
                        "the vertices and primitives of a mesh can only be written",
                    )
                    .here("this reads one")
                    .help("keep the value in a variable of its own"),
                );
            }
            if inst.op == Op::OutletPtr || args.first().is_some_and(is_given) {
                for v in inst.results.iter() {
                    if matches!(m.types.get(b.values[v]), Type::Ptr { .. }) {
                        given.insert(v);
                    }
                }
            }
        }
    }
    (diags.errors() == before).then_some(())
}

/// How far an address has gone into a vertex or primitive.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Depth {
    Whole,
    Part,
    /// It leads into something that the target has in one piece, so that only an error can come of it.
    Inside,
    /// It leads to something that has been reported.
    Refused,
}

/// The part of a vertex or primitive that an address of the source leads to.
#[derive(Clone, Copy)]
struct Place<'a> {
    pile: &'a Pile,
    tree: &'a Tree,
    /// The number of its first value among those of the whole.
    first: usize,
    index: Val,
    /// Only this row of a matrix that is passed by columns.
    row: Option<Val>,
    /// The address and the type of an element of an array that is passed as it is.
    element: Option<(Val, TypeId)>,
    depth: Depth,
}

/// An address behind an element of an array whose number is only known when the shader runs, where the target has no such array.
#[derive(Clone)]
struct Chosen<'a> {
    /// The array.
    place: Place<'a>,
    /// The step to the element, and those behind it.
    steps: List<InstId>,
}

/// Whether the target cannot write a part of a value of a vertex.
fn is_in_one_piece(t: &Tables<'_>, lang: Lang, ty: TypeId) -> bool {
    match lang {
        Lang::Metal => true,
        // The language allows it, but the compiler of DirectX crashes.
        Lang::Hlsl => {
            let mut ty = t.types.get(ty);
            while let Type::Array { elem, .. } = ty {
                ty = t.types.get(elem);
            }
            matches!(ty, Type::Matrix { .. })
        }
        _ => false,
    }
}

/// Changes how a function reads vertices and gives them.
pub struct Pieces<'a, 'b, 'c, 'd> {
    inner: &'a mut Inner<'b, 'c>,
    part: &'a Part,
    piles: &'a mut Piles<'d>,
    /// The arrays of vertices whose elements are read one at a time.
    each: Map<ValueId, usize>,
    places: Map<ValueId, Place<'a>>,
    /// The addresses behind such an element. While a branch writes to one that it knows, there is nothing to choose.
    chosen: Map<ValueId, Option<Chosen<'a>>>,
    /// The parameter for the place where vertices go, by the values that hold it.
    handles: Map<ValueId, usize>,
    /// Said once for the function.
    refused: bool,
}

type C<'a> = Copier<'a, Mono, Mono>;

impl<'a, 'b, 'c, 'd> Pieces<'a, 'b, 'c, 'd> {
    /// Gives `None` when the function has nothing of the kind.
    ///
    /// The parameters of the entry point follow those that the function had, because the function reads vertices from them.
    pub fn run(
        inner: &'a mut Inner<'b, 'c>,
        f: &Func<Mono>,
        part: &'a Part,
        piles: &'a mut Piles<'d>,
    ) -> Option<Func<Mono>> {
        let special = |a: &Arg| matches!(a, Arg::Each { .. } | Arg::Outlet(_));
        if !part.args.iter().any(special) && piles.payload.is_none() {
            return None;
        }
        let b = &f.body;
        let mut tys: List<TypeId> = b.params().iter().map(|v| b.values[v]).collect();
        let first = tys.len();
        let own = inner.out.body();
        tys.extend(own.params().iter().map(|v| own.values[v]));
        let mut c = Copier::new(b, Builder::new(&tys));
        c.out.loc = f.span.start;
        for (k, v) in b.params().iter().enumerate() {
            let new = c.out.param(k);
            c.map(v, new);
        }
        let mut p = Pieces {
            inner,
            part,
            piles,
            each: Map::new(),
            places: Map::new(),
            chosen: Map::new(),
            handles: Map::new(),
            refused: false,
        };
        let outer = p.inner.first;
        p.inner.first = first;
        for (k, v) in b.params().iter().enumerate() {
            match &part.args[k] {
                Arg::Outlet(_) => _ = p.handles.insert(v, k),
                Arg::Each { tree, len, back } if used_as_whole(b, v) => {
                    let all: List<Val> = (0..*len)
                        .map(|n| {
                            let n = Facts::<Mono>::uint(p.inner.t, n);
                            p.vertex(&mut c, tree, n, *back)
                        })
                        .collect();
                    let whole = c.out.val(Op::Make, 0, &all, b.values[v]);
                    c.map(v, whole);
                }
                Arg::Each { .. } => _ = p.each.insert(v, k),
                _ => {}
            }
        }
        c.region_insts(b.root, &mut p);
        p.inner.first = outer;
        let mut params = f.params.clone();
        params.resize(tys.len(), Param::default());
        Some(Func {
            params,
            body: c.out.finish(),
            ..f.clone()
        })
    }
    /// Lets the builder of entry points work on this function.
    fn with<R>(&mut self, c: &mut C<'_>, f: impl FnOnce(&mut Inner<'b, 'c>) -> R) -> R {
        core::mem::swap(&mut c.out, &mut self.inner.out);
        let r = f(self.inner);
        core::mem::swap(&mut c.out, &mut self.inner.out);
        r
    }
    /// Reads one vertex.
    fn vertex(&mut self, c: &mut C<'_>, tree: &Tree, index: Val, back: bool) -> Val {
        self.with(c, |b| {
            (b.piece, b.back) = (Some(index), back);
            let v = b.join(tree);
            (b.piece, b.back) = (None, false);
            v
        })
    }
    fn refuse(&mut self, what: &str) {
        if !core::mem::replace(&mut self.refused, true) {
            let span = self.inner.s.span;
            self.piles.diags.push(Diag::unsupported(
                span,
                what,
                "copy the whole value to a variable, and use that",
            ));
        }
    }
    /// The place that a value stands for.
    fn pile(&mut self, c: &C<'_>, v: Val) -> Option<&'a Pile> {
        let part = self.part;
        let pile = |k: usize| match &part.args[k] {
            Arg::Outlet(p) => Some(p),
            _ => None,
        };
        let v = v.as_value()?;
        if let Some(&k) = self.handles.get(&v) {
            return pile(k);
        }
        let ty = c.src.values[v];
        let mut same = (0..part.args.len()).filter_map(pile).filter(|p| p.ty == ty);
        match (same.next(), same.next()) {
            (Some(one), None) => Some(one),
            _ => {
                self.refuse("a stream that is chosen while the shader runs");
                None
            }
        }
    }
    /// The parameter of the entry point for a place, where it has one.
    fn handle(&self, c: &C<'_>, pile: &Pile) -> Option<(TypeId, Val)> {
        let (ty, k) = pile.param?;
        Some((ty, c.out.param(self.inner.first + k)))
    }
    /// What passes a value of a vertex.
    fn slot(p: Place<'a>, value: usize) -> Option<&'a Slot> {
        p.pile.slots.get(*p.pile.places.get(value)?)
    }
    /// The address of a value of a vertex. Those that are numbers among others have none.
    fn address(&mut self, c: &mut C<'_>, p: Place<'a>, value: usize) -> Val {
        let slot = p.pile.places[value];
        let o = &p.pile.slots[slot];
        let ty = self.inner.t.types.ptr(o.ty, Space::Output);
        if let At::Global(g) = o.at {
            let all = Val::constant(self.inner.t.consts.add(Const::Global(g)));
            return c.out.val(Op::ElemPtr, 0, &[all, p.index], ty);
        }
        let Some((one, handle)) = self.handle(c, p.pile) else {
            unreachable!("a place that is not a global is a parameter")
        };
        let all = self.inner.t.types.ptr(one, Space::Output);
        let whole = c.out.val(Op::OutletPtr, 0, &[handle, p.index], all);
        if one == o.ty {
            return whole;
        }
        c.out.val(Op::FieldPtr, slot as u32, &[whole], ty)
    }
    /// Notes where an address leads. The address of something that the target has in one piece exists there too.
    fn lead(&mut self, c: &mut C<'_>, old: ValueId, p: Place<'a>) {
        if let Tree::Leaf(l) = p.tree
            && Self::slot(p, p.first).is_some_and(|o| o.ty == l.ty && !matches!(o.at, At::Part(..)))
            && !is_in_one_piece(self.inner.t, self.inner.platform.lang, l.ty)
        {
            let new = self.address(c, p, p.first);
            c.map(old, new);
            return;
        }
        self.places.insert(old, p);
    }
    /// Stores one number of a row, whose numbers are in different columns.
    fn write_in_row(&mut self, c: &mut C<'_>, p: Place<'a>, row: Val, column: usize, v: Val) {
        let to = self.address(c, p, p.first + column);
        let ty = Facts::<Mono>::ty_of(self.inner.t, &c.out, v);
        let ptr = self.inner.t.types.ptr(ty, Space::Output);
        let to = c.out.val(Op::ElemPtr, 0, &[to, row], ptr);
        c.out.emit(Op::Store, 0, &[to, v], &[]);
    }
    /// The vertex for the target, made of one of the source.
    fn made(&mut self, c: &mut C<'_>, tree: &Tree, slots: &[Slot], v: Val) -> List<Val> {
        self.with(c, |b| {
            let mut given = List::new();
            b.take(tree, v, &mut given);
            b.vals(slots, &given)
        })
    }
    fn joined(&mut self, c: &mut C<'_>, ty: TypeId, vals: &[Val]) -> Val {
        match (vals, self.inner.t.types.get(ty)) {
            (_, Type::Struct(_)) => c.out.val(Op::Make, 0, vals, ty),
            (vals, _) => vals[0],
        }
    }
    /// Reports a write to a part of something that Metal takes in one piece.
    fn only_whole(&mut self, at: slag_base::Loc) {
        self.piles.diags.push(
            Diag::error(
                56104,
                Span::at(at, 1),
                "metal takes a vertex or primitive of a mesh only as a whole",
            )
            .here("this writes a part of it")
            .help("collect all members in a variable and assign that"),
        );
    }
    /// Reports a write to something in which the target cannot write.
    fn refuse_inside(&mut self, c: &C<'_>) {
        match self.inner.platform.lang {
            Lang::Metal => self.only_whole(c.out.loc),
            Lang::Hlsl => {
                let what = "a write to a part of a matrix in a vertex of a mesh for HLSL";
                let d = Diag::unsupported(
                    Span::at(c.out.loc, 1),
                    what,
                    "assign the whole matrix, because the compiler of DirectX crashes otherwise",
                );
                self.piles.diags.push(d);
            }
            // Nothing is in one piece there.
            _ => {}
        }
    }
    fn write(&mut self, c: &mut C<'_>, p: Place<'a>, v: Val) {
        let whole = p.depth == Depth::Whole;
        if p.depth == Depth::Refused {
            return;
        }
        if p.depth == Depth::Inside || self.inner.platform.lang == Lang::Metal && !whole {
            self.refuse_inside(c);
            return;
        }
        if let Some((to, _)) = p.element {
            c.out.emit(Op::Store, 0, &[to, v], &[]);
            return;
        }
        if let Some(row) = p.row {
            for k in 0..p.tree.count() {
                let ty = Facts::<Mono>::ty_of(self.inner.t, &c.out, v);
                let Some(scalar) = self.inner.t.types.get(ty).scalar() else {
                    return;
                };
                let scalar = self.inner.t.types.scalar(scalar);
                let x = Swizzle::new(&[k as u32]).0;
                let one = c.out.val(Op::Swizzle, x, &[v], scalar);
                self.write_in_row(c, p, row, k, one);
            }
            return;
        }
        if whole && let Some((ty, handle)) = self.handle(c, p.pile) {
            let vals = self.made(c, p.tree, &p.pile.slots, v);
            let v = self.joined(c, ty, &vals);
            if self.inner.platform.lang == Lang::Metal {
                c.out.emit(Op::OutletSet, 0, &[handle, p.index, v], &[]);
                return;
            }
            let ty = self.inner.t.types.ptr(ty, Space::Output);
            let to = c.out.val(Op::OutletPtr, 0, &[handle, p.index], ty);
            c.out.emit(Op::Store, 0, &[to, v], &[]);
            return;
        }
        let mut given = List::new();
        self.with(c, |b| b.take(p.tree, v, &mut given));
        for (k, &(_, v)) in given.iter().enumerate() {
            let Some(o) = Self::slot(p, p.first + k) else {
                return;
            };
            if matches!(o.at, At::Global(_) | At::Part(..)) {
                self.with(c, |b| {
                    b.piece = Some(p.index);
                    b.put(o, v);
                    b.piece = None;
                });
                continue;
            }
            let v = self.with(c, |b| convert(b.t, &mut b.out, v, o.ty));
            let to = self.address(c, p, p.first + k);
            c.out.emit(Op::Store, 0, &[to, v], &[]);
        }
    }
    /// The type of the elements when a place is an array of matrices. The compiler of DirectX takes them one by one, but no parts of them.
    fn array_of_matrices(&self, p: Place<'a>) -> Option<TypeId> {
        let t = &self.inner.t.types;
        let Tree::Leaf(leaf) = p.tree else {
            return None;
        };
        let slot = Self::slot(p, p.first)?;
        let is_whole = slot.ty == leaf.ty && !matches!(slot.at, At::Part(..));
        let ty = p.element.map_or(leaf.ty, |e| e.1);
        let Type::Array { elem, .. } = t.get(ty) else {
            return None;
        };
        let is_direct3d = self.inner.platform.lang == Lang::Hlsl;
        (is_direct3d && is_whole && is_in_one_piece(self.inner.t, Lang::Hlsl, elem)).then_some(elem)
    }
    /// Follows an address to a field or an element.
    fn step(&mut self, c: &mut C<'_>, id: InstId, p: Place<'a>) {
        let i = c.src.insts[id];
        let old = i.results.at(0);
        let part = Place {
            depth: Depth::Part,
            ..p
        };
        let lang = self.inner.platform.lang;
        if let Some(ty) = self.array_of_matrices(p) {
            let all = match p.element {
                Some((all, _)) => all,
                None => self.address(c, p, p.first),
            };
            let k = c.val(c.src.args(id)[1], self);
            let ptr = self.inner.t.types.ptr(ty, Space::Output);
            let one = c.out.val(Op::ElemPtr, 0, &[all, k], ptr);
            let element = Some((one, ty));
            self.places.insert(old, Place { element, ..part });
            return;
        }
        let is_closed = match p.tree {
            Tree::Leaf(Leaf { ty, .. }) | Tree::Columns(ty, ..) => {
                is_in_one_piece(self.inner.t, lang, *ty)
            }
            Tree::Halves(..) => true,
            Tree::Parts(..) => false,
        };
        if is_closed || matches!(p.depth, Depth::Inside | Depth::Refused) {
            // Whoever writes there gets an answer, unless there has been one.
            let depth = match p.depth {
                Depth::Refused => Depth::Refused,
                _ => Depth::Inside,
            };
            self.places.insert(old, Place { depth, ..p });
            return;
        }
        let parts = match p.tree {
            Tree::Parts(_, parts) => parts,
            Tree::Columns(..) if p.row.is_none() => {
                let row = Some(c.val(c.src.args(id)[1], self));
                self.places.insert(old, Place { row, ..part });
                return;
            }
            Tree::Columns(_, _, parts) | Tree::Halves(_, parts) => parts,
            Tree::Leaf(_) => {
                let Some(At::Part(g, first)) = Self::slot(p, p.first).map(|o| o.at) else {
                    self.refuse(
                        "the address of a part of a value that the target has in another type",
                    );
                    let depth = Depth::Refused;
                    self.places.insert(old, Place { depth, ..p });
                    return;
                };
                let k = c.val(c.src.args(id)[1], self);
                let new = self.with(c, |b| {
                    b.piece = Some(p.index);
                    let k = b.behind(first, k);
                    let to = b.number_at(g, k);
                    b.piece = None;
                    to
                });
                c.map(old, new);
                return;
            }
        };
        let k = match i.op {
            Op::FieldPtr => Some(i.data as usize),
            _ => {
                let k = Facts::<Mono>::number(self.inner.t, c.src.args(id)[1]);
                k.map(|k| k as usize)
            }
        };
        match k.filter(|&k| k < parts.len()) {
            Some(k) => self.enter(c, id, p, parts, k),
            None => {
                let steps = List::from([id]);
                self.chosen.insert(old, Some(Chosen { place: p, steps }));
            }
        }
    }
    /// Follows an address to one of the parts that a place consists of.
    fn enter(&mut self, c: &mut C<'_>, id: InstId, p: Place<'a>, parts: &'a [Tree], k: usize) {
        let old = c.src.insts[id].results.at(0);
        let first = p.first + parts[..k].iter().map(Tree::count).sum::<usize>();
        if let Some(row) = p.row {
            let to = self.address(c, p, first);
            let ty = c.src.values[old];
            let new = c.out.val(Op::ElemPtr, 0, &[to, row], ty);
            c.map(old, new);
            return;
        }
        let place = Place {
            tree: &parts[k],
            first,
            depth: Depth::Part,
            ..p
        };
        self.lead(c, old, place);
    }
    fn chosen(&self, v: Option<ValueId>) -> Option<Chosen<'a>> {
        self.chosen.get(&v?)?.clone()
    }
    /// Writes to an element whose number is only known when the shader runs, in a branch for each that there is.
    ///
    /// A number that no element has writes nothing.
    fn choose(&mut self, c: &mut C<'_>, chosen: &Chosen<'a>, write: InstId) {
        let Some((&step, behind)) = chosen.steps.split_first() else {
            return;
        };
        let (Tree::Parts(_, parts) | Tree::Columns(_, _, parts) | Tree::Halves(_, parts)) =
            chosen.place.tree
        else {
            return;
        };
        let uint = Facts::<Mono>::uint_ty(self.inner.t);
        let k = c.val(c.src.args(step)[1], self);
        let k = convert(self.inner.t, &mut c.out, k, uint);
        let mut arms: List<List<Val>> = (0..parts.len() as u32)
            .map(|n| List::from([Facts::<Mono>::uint(self.inner.t, n)]))
            .collect();
        arms.push(List::new());
        let last = parts.len();
        let arms = arms.iter().enumerate();
        let arms: List<(&[Val], bool)> = arms.map(|(n, v)| (&v[..], n == last)).collect();
        let new = c.out.begin_switch(k, &arms, &[]);
        let addresses = chosen.steps.iter().map(|&i| c.src.insts[i].results.at(0));
        let marks: List<_> = addresses.map(|v| (v, self.chosen(Some(v)))).collect();
        let before = self.piles.diags.errors();
        for n in 0..=last {
            c.out.open(new, n, &[]);
            // What is wrong with one element is wrong with all.
            if n < last && self.piles.diags.errors() == before {
                for &(v, _) in &marks {
                    self.chosen.insert(v, None);
                }
                self.enter(c, step, chosen.place, parts, n);
                for &id in behind.iter().chain([&write]) {
                    if !self.inst(c, id) {
                        c.copy(id, self);
                    }
                }
            }
            c.out.jump(Op::Break, new, &[]);
            c.out.close();
        }
        for (v, mark) in marks {
            self.chosen.insert(v, mark);
        }
    }
    /// Starts mesh shaders, which ends the program.
    fn dispatch(&mut self, c: &mut C<'_>, args: List<Val>) {
        let t = &mut *self.inner.t;
        let to = match self.piles.payload {
            Some(Payload::Global(g)) => Val::constant(t.consts.add(Const::Global(g))),
            Some(Payload::Param(k)) => c.out.param(self.inner.first + k),
            Some(Payload::Own) | None => args[3],
        };
        send(t, &mut c.out, &args, to, self.piles.is_alone);
        let part = self.part;
        let result = self.inner.t.types.add(Type::Void);
        if part.result() == result {
            c.out.emit(Op::Return, 0, &[], &[]);
        }
    }
}

/// Whether a function does something else with an array than reading its elements.
fn used_as_whole(b: &Body<Mono>, v: ValueId) -> bool {
    b.order.as_slice().iter().any(|&i| {
        let mut args = b.args(i).iter().enumerate();
        args.any(|(k, a)| a.as_value() == Some(v) && (k != 0 || b.insts[i].op != Op::Elem))
    })
}

impl Edit<Mono, Mono> for Pieces<'_, '_, '_, '_> {
    fn ty(&mut self, ty: TypeId) -> TypeId {
        ty
    }
    fn constant(&mut self, c: ConstId) -> Val {
        Val::constant(c)
    }
    fn callee(&mut self, f: FuncId) -> FuncId {
        f
    }
    fn inst(&mut self, c: &mut C<'_>, id: InstId) -> bool {
        let i = c.src.insts[id];
        let args = c.src.args(id);
        let first = args.first().and_then(|a| a.as_value());
        match i.op {
            Op::Elem if let Some(&k) = first.and_then(|v| self.each.get(&v)) => {
                let part = self.part;
                let Arg::Each { tree, back, .. } = &part.args[k] else {
                    unreachable!("only arrays of vertices are noted")
                };
                let index = c.val(args[1], self);
                let v = self.vertex(c, tree, index, *back);
                c.map(i.results.at(0), v);
                true
            }
            // The place is known by the parameter, and nothing else is in the variable.
            Op::Load if let Some(&k) = first.and_then(|v| self.handles.get(&v)) => {
                self.handles.insert(i.results.at(0), k);
                false
            }
            Op::EmitVertex => {
                let Some(pile) = self.pile(c, args[0]) else {
                    return true;
                };
                let v = c.val(args[1], self);
                let vals = self.made(c, &pile.tree, &pile.slots, v);
                match self.handle(c, pile) {
                    Some((ty, handle)) => {
                        let v = self.joined(c, ty, &vals);
                        c.out.emit(Op::EmitVertex, 0, &[handle, v], &[]);
                    }
                    None => {
                        self.with(c, |b| b.store(&pile.slots, &vals, None));
                        c.out.emit(Op::EmitVertex, 0, &[], &[]);
                    }
                }
                true
            }
            Op::EndStrip => {
                let Some(pile) = self.pile(c, args[0]) else {
                    return true;
                };
                let handle: List<Val> = self.handle(c, pile).iter().map(|h| h.1).collect();
                c.out.emit(Op::EndStrip, 0, &handle, &[]);
                true
            }
            Op::OutletPtr | Op::OutletSet => {
                let Some(pile) = self.pile(c, args[0]) else {
                    // This has been reported, but what comes after it needs an address.
                    if let Some(v) = i.results.first() {
                        let none = Facts::<Mono>::undef(self.inner.t, c.src.values[v]);
                        c.map(v, none);
                    }
                    return true;
                };
                let place = Place {
                    pile,
                    tree: &pile.tree,
                    first: 0,
                    index: c.val(args[1], self),
                    row: None,
                    element: None,
                    depth: Depth::Whole,
                };
                match i.results.first() {
                    Some(old) => self.lead(c, old, place),
                    None => {
                        let v = c.val(args[2], self);
                        self.write(c, place, v);
                    }
                }
                true
            }
            Op::DispatchMesh => {
                let args = c.vals(args, self);
                self.dispatch(c, args);
                true
            }
            Op::FieldPtr | Op::ElemPtr if let Some(mut chosen) = self.chosen(first) => {
                chosen.steps.push(id);
                self.chosen.insert(i.results.at(0), Some(chosen));
                true
            }
            Op::Store | Op::StoreSwizzle if let Some(chosen) = self.chosen(first) => {
                self.choose(c, &chosen, id);
                true
            }
            _ => {
                let Some(&place) = first.and_then(|v| self.places.get(&v)) else {
                    let mut all = args.iter().filter_map(|a| a.as_value());
                    if all.any(|v| self.places.contains_key(&v) || self.chosen(Some(v)).is_some()) {
                        self.refuse("an address in a vertex that is a value");
                        return true;
                    }
                    return false;
                };
                match i.op {
                    Op::FieldPtr | Op::ElemPtr => self.step(c, id, place),
                    Op::Store => {
                        let v = c.val(args[1], self);
                        self.write(c, place, v);
                    }
                    Op::StoreSwizzle if place.depth == Depth::Refused => {}
                    Op::StoreSwizzle
                        if place.depth == Depth::Inside
                            || self.inner.platform.lang == Lang::Metal =>
                    {
                        self.refuse_inside(c);
                    }
                    Op::StoreSwizzle if let Some(row) = place.row => {
                        let v = c.val(args[1], self);
                        let mask = Swizzle(i.data);
                        let ty = Facts::<Mono>::ty_of(self.inner.t, &c.out, v);
                        let scalar = self.inner.t.types.get(ty).scalar();
                        let Some(scalar) = scalar.filter(|_| mask.len() > 1) else {
                            let column = mask.iter().next().unwrap_or(0);
                            self.write_in_row(c, place, row, column as usize, v);
                            return true;
                        };
                        let scalar = self.inner.t.types.scalar(scalar);
                        for (k, column) in mask.iter().enumerate() {
                            let x = Swizzle::new(&[k as u32]).0;
                            let one = c.out.val(Op::Swizzle, x, &[v], scalar);
                            self.write_in_row(c, place, row, column as usize, one);
                        }
                    }
                    _ => self.refuse("an address in a vertex that is a value"),
                }
                true
            }
        }
    }
}
