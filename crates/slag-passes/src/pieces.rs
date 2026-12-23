//! Values that exist once for each vertex or primitive.
//!
//! A geometry or hull shader receives arrays of vertices, and a geometry or mesh shader gives vertices one by one.
//! Few targets have these as arrays of the structs of the source. Many have an array for each member, and some have no address at all.
//! So a function of the source is changed before the entry point runs it: each access finds the parts of its vertex.

use crate::calls;
use crate::entry::{Arg, At, Inner, Part, Payload, Pile, Piles, Slot, Tree};
use crate::facts::{Facts, split};
use slag_base::{Diag, Diags, List, Map, Names, Set, Span};
use slag_ir::*;

/// Puts functions into the entry points of these stages when only an entry point can do their work:
/// those that receive a place for vertices, and those that end an amplification shader.
pub fn inline_users(m: &mut Module<Mono>, names: &Names, diags: &mut Diags) -> Option<()> {
    let is_outlet = |m: &Module<Mono>, ty: TypeId| {
        let ty = match m.types.get(ty) {
            Type::Ptr { to, .. } => to,
            _ => ty,
        };
        matches!(m.types.get(ty), Type::Outlet { .. })
    };
    let uses = |m: &Module<Mono>, f: FuncId| {
        let b = &m.funcs[f].body;
        b.params().iter().any(|v| is_outlet(m, b.values[v]))
            || b.order.as_slice().iter().any(|&i| {
                let i = &b.insts[i];
                i.op == Op::DispatchMesh || i.op == Op::MeshCounts
            })
    };
    if !m.funcs.ids().any(|f| uses(m, f)) {
        return Some(());
    }
    let order = calls::callees_first(m, names, diags)?;
    calls::copy_arguments(m);
    calls::inline(m, &order, diags, uses)?;
    check_reads(m, diags)?;
    // Copies of parameters disappear here, so each use names its parameter.
    let entries: List<FuncId> = m.entries.iter().map(|(_, e)| e.func).collect();
    let (mut t, funcs) = split(m);
    for f in entries {
        crate::clean(&mut funcs[f].body, &mut t);
    }
    Some(())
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
                Op::Load => args.first().is_some_and(is_given),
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

/// The part of a vertex or primitive that an address of the source leads to.
#[derive(Clone, Copy)]
struct Place<'a> {
    pile: &'a Pile,
    tree: &'a Tree,
    /// The first of its slots.
    first: usize,
    index: Val,
    /// Whether the address leads into something that the target has in one piece, so that only an error can come of it.
    inside: bool,
}

/// Changes how a function reads vertices and gives them.
pub struct Pieces<'a, 'b, 'c, 'd> {
    inner: &'a mut Inner<'b, 'c>,
    part: &'a Part,
    piles: &'a mut Piles<'d>,
    /// The arrays of vertices whose elements are read one at a time.
    each: Map<ValueId, usize>,
    places: Map<ValueId, Place<'a>>,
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
            self.piles.diags.push(Diag::unsupported(span, what));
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
    /// The address of one slot of a vertex.
    fn address(&mut self, c: &mut C<'_>, p: Place<'a>, slot: usize) -> Val {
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
    fn is_whole(p: Place<'_>) -> bool {
        !p.inside && core::ptr::eq(p.tree, &p.pile.tree)
    }
    /// Notes where an address leads. The address of something that the target has in one piece exists there too.
    fn lead(&mut self, c: &mut C<'_>, old: ValueId, p: Place<'a>) {
        if let Tree::Leaf(l) = p.tree
            && p.pile.slots.get(p.first).is_some_and(|o| o.ty == l.ty)
            && self.inner.platform.lang != Lang::Metal
        {
            let new = self.address(c, p, p.first);
            c.map(old, new);
            return;
        }
        self.places.insert(old, p);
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
    fn write(&mut self, c: &mut C<'_>, p: Place<'a>, v: Val) {
        let slots = &p.pile.slots[p.first..p.first + p.tree.count()];
        let whole = Self::is_whole(p);
        if self.inner.platform.lang == Lang::Metal && !whole {
            self.only_whole(c.out.loc);
            return;
        }
        let vals = self.made(c, p.tree, slots, v);
        if whole && let Some((ty, handle)) = self.handle(c, p.pile) {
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
        for (k, &v) in vals.iter().enumerate() {
            let to = self.address(c, p, p.first + k);
            c.out.emit(Op::Store, 0, &[to, v], &[]);
        }
    }
    /// Follows an address to a field or an element.
    fn step(&mut self, c: &mut C<'_>, id: InstId, p: Place<'a>) {
        let i = c.src.insts[id];
        let Tree::Parts(_, parts) = p.tree else {
            if self.inner.platform.lang == Lang::Metal {
                // Whoever writes there gets a better answer.
                self.places
                    .insert(i.results.at(0), Place { inside: true, ..p });
                return;
            }
            self.refuse("the address of a part of a value that the target has in another type");
            return;
        };
        let k = match i.op {
            Op::FieldPtr => Some(i.data as usize),
            _ => {
                let k = Facts::<Mono>::number(self.inner.t, c.src.args(id)[1]);
                k.map(|k| k as usize)
            }
        };
        let Some((k, tree)) = k.and_then(|k| parts.get(k).map(|t| (k, t))) else {
            self.refuse("an element of an array in a vertex that is chosen while the shader runs");
            return;
        };
        let first = p.first + parts[..k].iter().map(Tree::count).sum::<usize>();
        self.lead(c, i.results.at(0), Place { tree, first, ..p });
    }
    /// Starts mesh shaders, which ends the program.
    fn dispatch(&mut self, c: &mut C<'_>, args: List<Val>) {
        let mut args = args;
        let from = args[3];
        let to = match self.piles.payload {
            Some(Payload::Global(g)) => Val::constant(self.inner.t.consts.add(Const::Global(g))),
            Some(Payload::Param(k)) => c.out.param(self.inner.first + k),
            Some(Payload::Own) | None => from,
        };
        if to != from {
            let ptr = Facts::<Mono>::ty_of(self.inner.t, &c.out, from);
            let ty = Facts::<Mono>::pointee(self.inner.t, ptr);
            let v = c.out.val(Op::Load, 0, &[from], ty);
            c.out.emit(Op::Store, 0, &[to, v], &[]);
            args[3] = to;
        }
        c.out.emit(Op::DispatchMesh, 0, &args, &[]);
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
                    return true;
                };
                let place = Place {
                    pile,
                    tree: &pile.tree,
                    first: 0,
                    index: c.val(args[1], self),
                    inside: false,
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
            _ => {
                let Some(&place) = first.and_then(|v| self.places.get(&v)) else {
                    let mut all = args.iter().filter_map(|a| a.as_value());
                    if all.any(|v| self.places.contains_key(&v)) {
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
                    Op::StoreSwizzle if self.inner.platform.lang == Lang::Metal => {
                        self.only_whole(c.out.loc);
                    }
                    _ => self.refuse("an address in a vertex that is a value"),
                }
                true
            }
        }
    }
}
