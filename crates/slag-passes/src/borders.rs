//! What a program in HLSL shows to others: the stages before and after, the shaders that a ray or a node runs, and code that calls exported functions.
//!
//! Both sides have to agree how the numbers of a matrix lie, so the types say it there.
//! DXC follows these words only for a matrix that moves by itself and as a whole.
//! It looks for one number of a matrix behind a parameter where the usual order has it, and it copies an array of matrices into one with the other order as it lies.
//! So what others see has types of its own. Those inside of the program say nothing about the order, and at the border each matrix moves by itself.

use crate::facts::{Facts, Shape, Tables, split};
use crate::repeat::{Repeat, UNROLLED};
use crate::tables::extent;
use crate::{calls, taken};
use slag_base::{Diags, List, Map, Set, Table};
use slag_ir::borders::{handed_on, type_handed_on};
use slag_ir::*;

/// The functions that get the payload of a shader with matrices in it, which have to be put in the place of their calls.
///
/// Such a function can end the shader, so the payload itself has to be right at any time, and not a copy of it.
pub fn receivers(m: &Module<Mono>) -> Set<FuncId> {
    let mut open: List<(FuncId, usize)> = List::new();
    for (_, e) in m.entries.iter() {
        let b = &m.funcs[e.func].body;
        for (k, v) in b.params().iter().enumerate() {
            if matches!(m.types.get(b.values[v]), Type::Ptr { to, .. } if has_matrix(m, to)) {
                open.push((e.func, k));
            }
        }
    }
    let mut seen = Set::new();
    let mut found = Set::new();
    while let Some((f, k)) = open.pop() {
        if !seen.insert((f, k)) {
            continue;
        }
        let b = &m.funcs[f].body;
        let payload = Val::value(b.params().at(k));
        for &id in b.order.as_slice() {
            let i = &b.insts[id];
            for (k, &a) in b.args(id).iter().enumerate() {
                if i.op == Op::Call && a == payload {
                    open.push((FuncId(i.data), k));
                    found.insert(FuncId(i.data));
                }
            }
        }
    }
    found
}

fn has_matrix(m: &Module<Mono>, t: TypeId) -> bool {
    let is_matrix = |t: Type| matches!(t, Type::Matrix { .. });
    contains(&m.types, &m.structs, t, is_matrix)
}

/// Gives what others see its types, and moves the matrices between them and those of the program.
pub fn settle(m: &mut Module<Mono>, room: &mut Room, diags: &mut Diags) -> Option<()> {
    let mut outer = Outer::default();
    guard_exported(m, &mut outer, room, diags)?;

    let (views, structs) = signatures(m, &mut outer);
    let mut types = Map::new();
    let old: List<TypeId> = m.types.iter().map(|(t, _)| t).collect();
    for t in old {
        if is_of_border(m, &structs, t) {
            let new = outer.ty(m, t, true);
            if new != t {
                types.insert(t, new);
            }
        }
    }
    let handed = Handed::find(m, &mut outer);
    let own: List<FuncId> = m.funcs.ids().collect();
    for f in own {
        let func = &m.funcs[f];
        let b = &func.body;
        let ty = |t: TypeId| types.get(&t).copied().unwrap_or(t);
        let view = views.get(&f).cloned().unwrap_or_else(|| View {
            params: b.params().iter().map(|v| ty(b.values[v])).collect(),
            result: ty(func.result),
        });
        let own = b.params().iter().map(|v| b.values[v]);
        let is_changed = own.ne(view.params.iter().copied())
            || (b.values.iter()).any(|(_, t)| types.contains_key(t))
            || (b.order.as_slice().iter()).any(|&i| handed.concerns(m, b, i));
        if is_changed {
            cross(m, f, view, &types, &handed);
        }
    }
    Some(())
}

/// The types that others see, for those that the program uses.
#[derive(Default)]
struct Outer {
    /// By the struct, and whether nothing inside uses it.
    structs: Map<(StructId, bool), StructId>,
}

impl Outer {
    /// An array of matrices has a distance between its elements there, as every array that others can see.
    ///
    /// `is_free` tells that the program has another struct inside anyway, as for the inputs and outputs of a stage.
    fn ty(&mut self, m: &mut Module<Mono>, t: TypeId, is_free: bool) -> TypeId {
        match m.types.get(t) {
            Type::Ptr { to, space } if !space.is_device() => {
                let to = self.ty(m, to, is_free && space != Space::Record);
                m.types.ptr(to, space)
            }
            Type::Outlet { of, kind } => {
                let of = self.ty(m, of, is_free);
                m.types.add(Type::Outlet { of, kind })
            }
            Type::Node { of, kind } => {
                let of = self.ty(m, of, false);
                m.types.add(Type::Node { of, kind })
            }
            _ if !has_matrix(m, t) => t,
            Type::Array { elem, len, .. } => {
                let stride = bytes(&m.types, elem);
                let elem = self.ty(m, elem, is_free);
                m.types.add(Type::Array { elem, len, stride })
            }
            Type::Struct(s) => {
                let new = match self.structs.get(&(s, is_free)) {
                    Some(&new) => new,
                    None => {
                        let mut def = m.structs[s].clone();
                        let mut is_same = is_free;
                        for f in &mut def.fields {
                            let new = self.ty(m, f.ty, false);
                            is_same &= new == f.ty;
                            f.ty = new;
                        }
                        let new = if is_same { s } else { m.structs.push(def) };
                        self.structs.insert((s, is_free), new);
                        new
                    }
                };
                m.types.add(Type::Struct(new))
            }
            _ => t,
        }
    }
}

/// Whether the type is an array of matrices that others see. Inside of a program no array has a distance.
fn is_list(types: &Types, t: TypeId) -> bool {
    matches!(types.get(t), Type::Array { stride, .. } if stride != 0 && bytes(types, t) != 0)
}

/// The size of a matrix, or of an array of them, and 0 for everything else.
fn bytes(types: &Types, t: TypeId) -> u32 {
    match types.get(t) {
        Type::Array { elem, len, .. } => len.saturating_mul(bytes(types, elem)),
        Type::Matrix {
            scalar, rows, cols, ..
        } => rows as u32 * cols as u32 * scalar.bits().max(16) / 8,
        _ => 0,
    }
}

/// The types of what a function takes and gives.
#[derive(Clone)]
struct View {
    params: List<TypeId>,
    result: TypeId,
}

/// What others see of the functions of entry points, and the structs that only inputs and outputs of stages have.
fn signatures(m: &mut Module<Mono>, outer: &mut Outer) -> (Map<FuncId, View>, Set<StructId>) {
    let mut views = Map::new();
    let mut structs = Set::new();
    let entries: List<(FuncId, Stage)> = (m.entries.iter())
        .flat_map(|(_, e)| [Some(e.func), e.setup.patch].map(|f| (f, e.stage)))
        .filter_map(|(f, stage)| Some((f?, stage)))
        .collect();
    for (f, stage) in entries {
        let func = &m.funcs[f];
        let b = &func.body;
        let is_payload = |p: &Param| {
            stage.is_of_rays()
                || p.io
                    .is_some_and(|io| io.system == Some(System::MeshPayload))
        };
        let params = b.params().iter().zip(&func.params);
        let own: List<(TypeId, bool)> = params
            .map(|(v, p)| (b.values[v], !is_payload(p)))
            .chain([(func.result, true)])
            .collect();
        let mut new: List<TypeId> = List::new();
        for &(t, is_free) in &own {
            if let (true, Type::Struct(s)) = (is_free, m.types.get(content(m, t))) {
                structs.insert(s);
            }
            new.push(outer.ty(m, t, is_free));
        }
        let result = new.pop().expect("the result comes last");
        views.insert(
            f,
            View {
                params: new,
                result,
            },
        );
    }
    (views, structs)
}

/// What a list of vertices, primitives or inputs is made of.
fn content(m: &Module<Mono>, mut t: TypeId) -> TypeId {
    while let Type::Outlet { of: inner, .. } | Type::Array { elem: inner, .. } = m.types.get(t) {
        t = inner;
    }
    t
}

/// Whether nothing inside of the program has the type.
fn is_of_border(m: &Module<Mono>, structs: &Set<StructId>, mut t: TypeId) -> bool {
    loop {
        match m.types.get(t) {
            Type::Node { .. } => return true,
            Type::Ptr {
                space: Space::Record,
                ..
            } => return true,
            Type::Struct(s) => return structs.contains(&s),
            Type::Ptr { to: inner, .. }
            | Type::Outlet { of: inner, .. }
            | Type::Array { elem: inner, .. } => t = inner,
            _ => return false,
        }
    }
}

/// What instructions hand to other shaders.
#[derive(Default)]
struct Handed {
    /// The types that the other shaders see, for those that the program uses.
    types: Map<TypeId, TypeId>,
    /// The variables that hold nothing but what goes to mesh shaders. They have its type.
    sent: Set<GlobalId>,
    /// The variables that take the place of others there.
    copies: Map<GlobalId, GlobalId>,
}

impl Handed {
    fn find(m: &mut Module<Mono>, outer: &mut Outer) -> Handed {
        let mut out = Handed::default();
        let mut found: List<TypeId> = List::new();
        let mut meshes: List<Val> = List::new();
        for (_, f) in m.funcs.iter() {
            let b = &f.body;
            for &i in b.order.as_slice() {
                let Some((at, _)) = handed_on(&b.insts[i]) else {
                    continue;
                };
                let v = b.args(i)[at];
                found.extend(type_handed_on(m, b, v).filter(|&t| has_matrix(m, t)));
                if b.insts[i].op == Op::DispatchMesh {
                    meshes.push(v);
                }
            }
        }
        for t in found {
            let new = outer.ty(m, t, false);
            out.types.insert(t, new);
        }
        for v in meshes {
            let Some(g) = global_of(&m.consts, v) else {
                continue;
            };
            let Some(&ty) = out.types.get(&m.globals[g].ty) else {
                continue;
            };
            if is_only_sent(m, v) {
                m.globals[g].ty = ty;
                out.sent.insert(g);
            } else if !out.copies.contains_key(&g) {
                let mut copy = m.globals[g].clone();
                (copy.ty, copy.init) = (ty, None);
                let copy = m.globals.push(copy);
                out.copies.insert(g, copy);
            }
        }
        out
    }
    fn is_sent(&self, consts: &Consts, v: Val) -> bool {
        global_of(consts, v).is_some_and(|g| self.sent.contains(&g))
    }
    /// Whether an instruction hands something with matrices to others, or fills a variable for that.
    fn concerns(&self, m: &Module<Mono>, b: &Body<Mono>, id: InstId) -> bool {
        let i = &b.insts[id];
        let args = b.args(id);
        let own = handed_on(i).and_then(|(at, _)| type_handed_on(m, b, args[at]));
        own.is_some_and(|t| self.types.contains_key(&t))
            || i.op == Op::Store && self.is_sent(&m.consts, args[0])
    }
}

fn global_of(consts: &Consts, v: Val) -> Option<GlobalId> {
    match v.as_const().map(|c| consts.get(c)) {
        Some(&Const::Global(g)) => Some(g),
        _ => None,
    }
}

/// Whether the program does nothing with a variable but filling it before it goes to mesh shaders.
fn is_only_sent(m: &Module<Mono>, variable: Val) -> bool {
    m.funcs.iter().all(|(_, f)| {
        let b = &f.body;
        b.order.as_slice().iter().all(|&i| {
            let mut uses = b.args(i).iter().enumerate();
            uses.all(|(at, &a)| match b.insts[i].op {
                Op::Store => a != variable || at == 0,
                Op::DispatchMesh => true,
                _ => a != variable,
            })
        })
    })
}

/// Writes a function anew, with what others see in its types.
fn cross(
    m: &mut Module<Mono>,
    f: FuncId,
    view: View,
    types: &Map<TypeId, TypeId>,
    handed: &Handed,
) {
    let (mut t, funcs) = split(m);
    let src = &funcs[f].body;
    let mut e = Crossing {
        result: view.result,
        types,
        handed,
        seen: Map::new(),
        payloads: Set::new(),
        matrices: Map::new(),
        whole: Set::new(),
        t: &mut t,
    };
    for (old, &new) in src.params().iter().zip(&view.params) {
        // Only what shaders share has other types than its own in one function alone.
        let own = e.ty(src.values[old]);
        if own != new && matches!(e.t.types.get(own), Type::Ptr { .. }) {
            e.payloads.insert(old);
        }
    }
    e.find_whole(src);
    let mut c = Copier::new(src, Builder::new(&view.params));
    c.out.loc = funcs[f].span.start;
    for (k, old) in src.params().iter().enumerate() {
        let new = c.out.param(k);
        e.put(&mut c, old, new);
    }
    c.region_insts(src.root, &mut e);
    let body = c.out.finish();
    (funcs[f].body, funcs[f].result) = (body, view.result);
}

struct Crossing<'a, 'b> {
    t: &'a mut Tables<'b>,
    /// The types that nothing inside of the program has, with those that take their place.
    types: &'a Map<TypeId, TypeId>,
    handed: &'a Handed,
    result: TypeId,
    /// The values and addresses that have another type inside.
    seen: Map<ValueId, Val>,
    /// The addresses in what the shader shares with those before and after it. DXC finds only whole matrices there.
    payloads: Set<ValueId>,
    /// For the addresses of its matrices and of what is in them, the address of the matrix and the indices from there.
    matrices: Map<ValueId, (Val, List<Val>)>,
    /// The values that the program needs in the type that it uses inside.
    whole: Set<ValueId>,
}

impl<'b> Crossing<'_, 'b> {
    fn find_whole(&mut self, b: &Body<Mono>) {
        let defs = b.definitions();
        for &id in b.order.as_slice() {
            let i = &b.insts[id];
            for (n, a) in b.args(id).iter().enumerate() {
                let takes_both = match i.op {
                    Op::Field | Op::Elem => n == 0,
                    Op::Make | Op::WithField => {
                        (i.results.iter()).any(|r| self.types.contains_key(&b.values[r]))
                    }
                    Op::Store => n == 1 && self.is_at_border(b, &defs, b.args(id)[0]),
                    Op::Return => true,
                    _ => handed_on(i).is_some_and(|(at, _)| n == at),
                };
                if let Some(v) = a.as_value().filter(|_| !takes_both) {
                    self.whole.insert(v);
                }
            }
        }
    }
    /// Whether others see what is at an address.
    fn is_at_border(
        &self,
        b: &Body<Mono>,
        defs: &Table<ValueId, Option<InstId>>,
        mut ptr: Val,
    ) -> bool {
        while let Some(v) = ptr.as_value() {
            match defs[v] {
                Some(i) if matches!(b.insts[i].op, Op::FieldPtr | Op::ElemPtr) => {
                    ptr = b.args(i)[0];
                }
                _ => return self.payloads.contains(&v) || self.types.contains_key(&b.values[v]),
            }
        }
        self.handed.is_sent(self.t.consts, ptr)
    }
    fn mover<'c>(&'c mut self, c: &'c mut Copier<'_, Mono, Mono>) -> Mover<'c, 'b> {
        Mover {
            t: self.t,
            out: &mut c.out,
            is_left: |_| false,
        }
    }
    fn ty_of(&mut self, c: &Copier<'_, Mono, Mono>, v: Val) -> TypeId {
        Facts::<Mono>::ty_of(self.t, &c.out, v)
    }
    fn pointee(&mut self, c: &Copier<'_, Mono, Mono>, ptr: Val) -> TypeId {
        let ptr = self.ty_of(c, ptr);
        Facts::<Mono>::pointee(self.t, ptr)
    }
    /// Says what stands for a value from the border.
    fn put(&mut self, c: &mut Copier<'_, Mono, Mono>, old: ValueId, new: Val) {
        let is = self.ty_of(c, new);
        let own = self.ty(c.src.values[old]);
        let mut inside = new;
        if is != own {
            self.seen.insert(old, new);
            let is_place = matches!(self.t.types.get(is), Type::Ptr { .. });
            if !is_place && self.whole.contains(&old) {
                inside = self.mover(c).take(new, is, own);
            }
        }
        c.map(old, inside);
    }
    /// An operand as others see it, if it comes from there.
    fn source(&mut self, c: &Copier<'_, Mono, Mono>, v: Val) -> Val {
        let seen = v.as_value().and_then(|v| self.seen.get(&v));
        match seen {
            Some(&v) => v,
            None => c.val(v, self),
        }
    }
    /// An operand in a type that others see.
    fn fitting(&mut self, c: &mut Copier<'_, Mono, Mono>, v: Val, ty: TypeId) -> Val {
        let v = self.source(c, v);
        let is = self.ty_of(c, v);
        self.mover(c).take(v, is, ty)
    }
    /// The parts of a struct or an array.
    fn part(&mut self, ty: TypeId, number: u32) -> TypeId {
        match Facts::<Mono>::shape(self.t, ty) {
            Shape::Struct(fields) => fields[number as usize],
            Shape::Array(t, _) | Shape::Open(t) | Shape::Vector(t, _) | Shape::Matrix(t, _) => t,
            s => unreachable!("{s:?} has no parts"),
        }
    }

    /// A field or an element, or its address.
    fn step(&mut self, c: &mut Copier<'_, Mono, Mono>, id: InstId) -> bool {
        let src = c.src;
        let i = src.insts[id];
        let (args, result) = (src.args(id), i.results.at(0));
        let of = args[0].as_value();
        if let Some((matrix, mut way)) = of.and_then(|v| self.matrices.get(&v).cloned()) {
            way.push(c.val(args[1], self));
            self.matrices.insert(result, (matrix, way));
            return true;
        }
        let base = self.source(c, args[0]);
        let is = self.ty_of(c, base);
        let own = match args[0].as_value() {
            Some(v) => src.values[v],
            None => is,
        };
        if is == own {
            return false;
        }
        let mut all = List::from([base]);
        all.extend(args[1..].iter().map(|&a| c.val(a, self)));
        let ty = match self.t.types.get(is) {
            Type::Ptr { to, space } => {
                let part = self.part(to, i.data);
                self.t.types.ptr(part, space)
            }
            _ => self.part(is, i.data),
        };
        let v = c.out.val(i.op, i.data, &all, ty);
        if of.is_some_and(|v| self.payloads.contains(&v)) {
            self.payloads.insert(result);
            if let Type::Ptr { to, .. } = self.t.types.get(ty)
                && matches!(self.t.types.get(to), Type::Matrix { .. })
            {
                self.matrices.insert(result, (v, List::new()));
            }
        }
        self.put(c, result, v);
        true
    }
    /// A variable with a copy of a matrix, and the address of the part of it that is meant.
    fn copy_matrix(
        &mut self,
        c: &mut Copier<'_, Mono, Mono>,
        matrix: Val,
        way: &[Val],
    ) -> (Val, Val) {
        let mut ty = self.pointee(c, matrix);
        let ptr = Facts::<Mono>::local(self.t, ty);
        let var = c.out.val(Op::Var, 0, &[], ptr);
        let all = c.out.val(Op::Load, 0, &[matrix], ty);
        c.out.emit(Op::Store, 0, &[var, all], &[]);
        let mut place = var;
        for &k in way {
            ty = self.part(ty, 0);
            let ptr = Facts::<Mono>::local(self.t, ty);
            place = c.out.val(Op::ElemPtr, 0, &[place, k], ptr);
        }
        (var, place)
    }
    fn matrix_at(&self, ptr: Val) -> Option<(Val, List<Val>)> {
        self.matrices.get(&ptr.as_value()?).cloned()
    }
    fn load(&mut self, c: &mut Copier<'_, Mono, Mono>, id: InstId) -> bool {
        let from = c.src.args(id)[0];
        let result = c.src.insts[id].results.at(0);
        let own = self.ty(c.src.values[result]);
        if let Some((matrix, way)) = self.matrix_at(from) {
            let (_, place) = self.copy_matrix(c, matrix, &way);
            let v = c.out.val(Op::Load, 0, &[place], own);
            c.map(result, v);
            return true;
        }
        let ptr = c.val(from, self);
        let is = self.pointee(c, ptr);
        if is == own {
            return false;
        }
        let v = self.mover(c).take(ptr, is, own);
        c.map(result, v);
        true
    }
    fn store(&mut self, c: &mut Copier<'_, Mono, Mono>, id: InstId) -> bool {
        let i = c.src.insts[id];
        let args = c.src.args(id);
        if let Some((matrix, way)) = self.matrix_at(args[0])
            && !way.is_empty()
        {
            let v = c.val(args[1], self);
            let (var, place) = self.copy_matrix(c, matrix, &way);
            c.out.emit(i.op, i.data, &[place, v], &[]);
            let ty = self.pointee(c, matrix);
            let all = c.out.val(Op::Load, 0, &[var], ty);
            c.out.emit(Op::Store, 0, &[matrix, all], &[]);
            return true;
        }
        if i.op != Op::Store {
            return false;
        }
        let ptr = c.val(args[0], self);
        let wanted = self.pointee(c, ptr);
        let inside = c.val(args[1], self);
        if self.ty_of(c, inside) == wanted && !is_list(self.t.types, wanted) {
            return false;
        }
        let v = self.source(c, args[1]);
        let is = self.ty_of(c, v);
        self.mover(c).give(ptr, v, is, wanted);
        true
    }
    /// A struct of the border made of values from inside.
    fn make(&mut self, c: &mut Copier<'_, Mono, Mono>, id: InstId) -> bool {
        let src = c.src;
        let i = src.insts[id];
        let result = i.results.at(0);
        let ty = self.ty(src.values[result]);
        if ty == src.values[result] {
            return false;
        }
        let mut args = List::new();
        for (n, &a) in (0..).zip(src.args(id)) {
            args.push(match i.op {
                Op::WithField if n == 0 => c.val(a, self),
                Op::WithField => {
                    let part = self.part(ty, i.data);
                    self.fitting(c, a, part)
                }
                _ => {
                    let part = self.part(ty, n);
                    self.fitting(c, a, part)
                }
            });
        }
        let v = c.out.val(i.op, i.data, &args, ty);
        c.map(result, v);
        true
    }
    /// An instruction that hands something to other shaders gets a variable of its own for it.
    fn hand_on(
        &mut self,
        c: &mut Copier<'_, Mono, Mono>,
        id: InstId,
        (at, is_address): (usize, bool),
    ) -> bool {
        let src = c.src;
        let i = src.insts[id];
        let given = src.args(id)[at];
        let from = self.source(c, given);
        let is = match is_address {
            true => self.pointee(c, from),
            false => self.ty_of(c, from),
        };
        // What the shader has got itself goes on as it is.
        let Some(&wanted) = self.handed.types.get(&is) else {
            return false;
        };
        let args = src.args(id).iter().enumerate();
        let mut args: List<Val> = args
            .map(|(n, &a)| if n == at { a } else { c.val(a, self) })
            .collect();
        let global = global_of(self.t.consts, given);
        let place = match global.and_then(|g| self.handed.copies.get(&g)) {
            Some(&copy) => {
                // The other threads of the group may write to it until this instruction, which waits for them.
                let wait = Barrier {
                    sync: true,
                    wave: false,
                    shared: true,
                    buffers: false,
                    images: false,
                    device: false,
                };
                c.out.emit(Op::Barrier, wait.to_bits(), &[], &[]);
                Val::constant(self.t.consts.add(Const::Global(copy)))
            }
            None => {
                let name = c.out.def(from).map(|d| c.out.body().insts[d]);
                let name = name.filter(|d| d.op == Op::Var).map_or(0, |d| d.data);
                let ptr = Facts::<Mono>::local(self.t, wanted);
                c.out.val(Op::Var, name, &[], ptr)
            }
        };
        let only_takes = i.op == Op::HitObject && HitStep::from_bits(i.data) == HitStep::Attributes;
        let is_payload = rays::passed(&i).is_some_and(|(role, ..)| role == rays::Role::Payload);
        if !only_takes {
            let mut m = self.mover(c);
            if is_payload {
                m.is_left = |a| a.write.is_some_and(|w| w & PayloadAccess::CALLER == 0);
            }
            m.give(place, from, is, wanted);
        }
        args[at] = match is_address {
            true => place,
            false => c.out.val(Op::Load, 0, &[place], wanted),
        };
        let tys: List<TypeId> = i.results.iter().map(|r| src.values[r]).collect();
        let new = c.out.emit(i.op, i.data, &args, &tys);
        c.out.set_flags(new, i.flags);
        for (old, new) in i.results.iter().zip(c.out.results(new).iter()) {
            c.map(old, Val::value(new));
        }
        if is_address && i.op != Op::DispatchMesh {
            let mut m = self.mover(c);
            if is_payload {
                m.is_left = |a| a.read.is_some_and(|r| r & PayloadAccess::CALLER == 0);
            }
            m.give(from, place, wanted, is);
        }
        true
    }
    /// A constant of a type that nothing inside has.
    fn convert(&mut self, k: ConstId, ty: TypeId) -> ConstId {
        let new = match self.t.consts.get(k).clone() {
            Const::Undef(_) => Const::Undef(ty),
            Const::Zero(_) => Const::Zero(ty),
            Const::Composite(old, parts) if old != ty => {
                let parts = (0..).zip(&parts).map(|(n, &p)| {
                    let part = self.part(ty, n);
                    self.convert(p, part)
                });
                Const::Composite(ty, parts.collect())
            }
            _ => return k,
        };
        self.t.consts.add(new)
    }
}

impl Edit<Mono, Mono> for Crossing<'_, '_> {
    fn ty(&mut self, ty: TypeId) -> TypeId {
        self.types.get(&ty).copied().unwrap_or(ty)
    }
    fn constant(&mut self, k: ConstId) -> Val {
        let is = Facts::<Mono>::const_ty(self.t, Val::constant(k));
        let ty = self.ty(is);
        Val::constant(if ty == is { k } else { self.convert(k, ty) })
    }
    fn callee(&mut self, f: FuncId) -> FuncId {
        f
    }
    fn inst(&mut self, c: &mut Copier<'_, Mono, Mono>, id: InstId) -> bool {
        let i = c.src.insts[id];
        match i.op {
            Op::Field | Op::Elem | Op::FieldPtr | Op::ElemPtr => self.step(c, id),
            Op::Make | Op::WithField => self.make(c, id),
            Op::Load => self.load(c, id),
            Op::Store | Op::StoreSwizzle => self.store(c, id),
            Op::Return if let &[v] = c.src.args(id) => {
                let v = self.fitting(c, v, self.result);
                c.out.emit(Op::Return, 0, &[v], &[]);
                true
            }
            _ => match handed_on(&i) {
                Some(at) => self.hand_on(c, id, at),
                None => false,
            },
        }
    }
}

/// Puts a function in front of each exported one that takes or gives matrices in structs or arrays.
fn guard_exported(
    m: &mut Module<Mono>,
    outer: &mut Outer,
    room: &mut Room,
    diags: &mut Diags,
) -> Option<()> {
    let exported = m.funcs.iter().filter(|(_, f)| f.inline.is_exported());
    let exported: List<FuncId> = exported.map(|(f, _)| f).collect();
    for f in exported {
        let body = &m.funcs[f].body;
        let own: List<TypeId> = body.params().iter().map(|v| body.values[v]).collect();
        let held: List<bool> = (m.funcs[f].params.iter())
            .map(|p| p.holds.is_some())
            .collect();
        let params = own.iter().zip(&held).map(|(&t, &is_held)| match is_held {
            true => t,
            false => outer.ty(m, t, false),
        });
        let params: List<TypeId> = params.collect();
        let own_result = m.funcs[f].result;
        let result = outer.ty(m, own_result, false);
        if (&own, own_result) == (&params, result) {
            continue;
        }
        let new = guard(m, f, &own, &params, result);
        m.funcs[f].inline = Inline::Free;
        let new = m.funcs.push(new);
        if held.contains(&true) {
            // Only the function that takes a resource can name it.
            taken::drop_params(&mut m.funcs[f], |_| true);
            calls::inline(m, &[new], room, diags, |_, g| g == f)?;
        }
    }
    Some(())
}

/// A function that callers find in the place of this one. It calls it.
fn guard(
    m: &mut Module<Mono>,
    f: FuncId,
    own: &[TypeId],
    params: &[TypeId],
    result: TypeId,
) -> Func<Mono> {
    let (mut t, funcs) = split(m);
    let old = &funcs[f];
    let mut out = Builder::new(params);
    out.loc = old.span.start;
    let mut mover = Mover {
        t: &mut t,
        out: &mut out,
        is_left: |_| false,
    };
    let mut args = List::new();
    let mut back = List::new();
    for (k, (&own, p)) in own.iter().zip(&old.params).enumerate() {
        if p.holds.is_some() {
            continue;
        }
        let v = mover.out.param(k);
        mover.out.name(v, p.name);
        let Type::Ptr { to, .. } = mover.t.types.get(own) else {
            args.push(mover.take(v, params[k], own));
            continue;
        };
        if own == params[k] {
            args.push(v);
            continue;
        }
        let ptr = Facts::<Mono>::local(mover.t, to);
        let var = mover.out.val(Op::Var, p.name.0, &[], ptr);
        let seen = Facts::<Mono>::pointee(mover.t, params[k]);
        if p.mode != Mode::Out {
            let all = mover.take(v, seen, to);
            mover.out.emit(Op::Store, 0, &[var, all], &[]);
        }
        args.push(var);
        back.push((v, var, to, seen));
    }
    let has_result = mover.t.types.get(old.result) != Type::Void;
    let results = [old.result];
    let results = if has_result { &results[..] } else { &[] };
    let call = mover.out.emit(Op::Call, f.0, &args, results);
    for (to, var, own, seen) in back {
        mover.give(to, var, own, seen);
    }
    let mut given = List::new();
    if has_result {
        let mut v = mover.out.result(call, 0);
        if result != old.result {
            let ptr = Facts::<Mono>::local(mover.t, result);
            let var = mover.out.val(Op::Var, 0, &[], ptr);
            mover.give(var, v, old.result, result);
            v = mover.out.val(Op::Load, 0, &[var], result);
        }
        given.push(v);
    }
    out.emit(Op::Return, 0, &given, &[]);
    Func {
        name: old.name,
        params: old.params.clone(),
        result,
        result_io: old.result_io,
        body: out.finish(),
        inline: old.inline,
        library: old.library,
        span: old.span,
    }
}

/// The most parts of an array that are moved one by one. Short arrays inside of each other have more of them.
const PARTS: u64 = 1 << 8;

/// Moves values between two types that differ only in what they say about matrices.
struct Mover<'a, 'b> {
    t: &'a mut Tables<'b>,
    out: &'a mut Builder<Mono>,
    /// Which fields of a payload stay behind, because the shader that hands it on has nothing to do with them.
    is_left: fn(PayloadAccess) -> bool,
}

/// A field or an element, and its type.
#[derive(Clone, Copy)]
struct Step {
    is_field: bool,
    number: u32,
    ty: TypeId,
}

impl Mover<'_, '_> {
    /// The length and the types of the elements of two arrays, if there are too many of these for a line of code for each.
    fn long(&mut self, from: TypeId, to: TypeId) -> Option<(u32, [TypeId; 2])> {
        if from == to && !is_list(self.t.types, to) {
            return None;
        }
        match [from, to].map(|t| Facts::<Mono>::shape(self.t, t)) {
            [Shape::Array(a, n), Shape::Array(b, _)]
                if n > UNROLLED || extent(self.t, to, &mut Map::new()).parts > PARTS =>
            {
                Some((n, [a, b]))
            }
            _ => None,
        }
    }
    fn variable(&mut self, ty: TypeId) -> Val {
        let ptr = Facts::<Mono>::local(self.t, ty);
        self.out.val(Op::Var, 0, &[], ptr)
    }
    /// Writes an array, or what is at an address, to a place of the other type, one element in each round of a loop.
    fn give_long(&mut self, place: Val, v: Val, from: TypeId, (n, elems): (u32, [TypeId; 2])) {
        let mut v = v;
        if v.as_value().is_none() && Facts::<Mono>::ty_of(self.t, self.out, v) == from {
            // A loop finds nothing in a list that stands in the code.
            let var = self.variable(from);
            self.out.emit(Op::Store, 0, &[var, v], &[]);
            v = var;
        }
        let n = Facts::<Mono>::uint(self.t, n);
        let l = Repeat::open(self.t, self.out, n);
        let [from, to] = elems;
        let [v, place] = [(v, from), (place, to)].map(|(array, elem)| {
            let is = Facts::<Mono>::ty_of(self.t, self.out, array);
            let (op, ty) = match self.t.types.get(is) {
                Type::Ptr { space, .. } => (Op::ElemPtr, self.t.types.ptr(elem, space)),
                _ => (Op::Elem, elem),
            };
            self.out.val(op, 0, &[array, l.round], ty)
        });
        self.give(place, v, from, to);
        l.close(self.t, self.out);
    }
    /// The parts of both types, and nothing for what moves as a whole. An array of matrices never does.
    fn parts(&mut self, from: TypeId, to: TypeId) -> List<[Step; 2]> {
        let both = |is_field, number, a, b| {
            [a, b].map(|ty| Step {
                is_field,
                number,
                ty,
            })
        };
        if from == to && !is_list(self.t.types, to) {
            return List::new();
        }
        match [from, to].map(|t| Facts::<Mono>::shape(self.t, t)) {
            [Shape::Struct(a), Shape::Struct(b)] => (0..)
                .zip(a.iter().zip(&b))
                .map(|(k, (&a, &b))| both(true, k, a, b))
                .collect(),
            [Shape::Array(a, n), Shape::Array(b, _)] => {
                (0..n).map(|k| both(false, k, a, b)).collect()
            }
            _ => List::new(),
        }
    }
    /// A part of a value, or the address of a part of what an address leads to.
    fn step(&mut self, v: Val, s: Step) -> Val {
        if let Some(part) = Facts::<Mono>::part(self.t, v, s.number) {
            return part;
        }
        if let Some(d) = self.out.def(v)
            && self.out.body().insts[d].op == Op::Make
        {
            return self.out.body().args(d)[s.number as usize];
        }
        let is = Facts::<Mono>::ty_of(self.t, self.out, v);
        let (field, elem, ty) = match self.t.types.get(is) {
            Type::Ptr { space, .. } => (Op::FieldPtr, Op::ElemPtr, self.t.types.ptr(s.ty, space)),
            _ => (Op::Field, Op::Elem, s.ty),
        };
        match s.is_field {
            true => self.out.val(field, s.number, &[v], ty),
            false => {
                let k = Facts::<Mono>::uint(self.t, s.number);
                self.out.val(elem, 0, &[v, k], ty)
            }
        }
    }
    /// The value itself, or what is at an address.
    fn value(&mut self, v: Val, ty: TypeId) -> Val {
        match Facts::<Mono>::ty_of(self.t, self.out, v) == ty {
            true => v,
            false => self.out.val(Op::Load, 0, &[v], ty),
        }
    }
    /// A value, or what is at an address, in the other type.
    fn take(&mut self, v: Val, from: TypeId, to: TypeId) -> Val {
        self.take_part(v, &mut List::new(), from, to)
    }
    /// Each part names the whole way to it, so that nothing between has to be a value of its own.
    fn take_part(&mut self, v: Val, way: &mut List<Step>, from: TypeId, to: TypeId) -> Val {
        if let Some(long) = self.long(from, to) {
            let part = way.iter().fold(v, |v, &s| self.step(v, s));
            let var = self.variable(to);
            self.give_long(var, part, from, long);
            return self.out.val(Op::Load, 0, &[var], to);
        }
        let parts = self.parts(from, to);
        if parts.is_empty() {
            let part = way.iter().fold(v, |v, &s| self.step(v, s));
            return self.value(part, from);
        }
        let mut all = List::new();
        for [a, b] in parts {
            way.push(a);
            all.push(self.take_part(v, way, a.ty, b.ty));
            way.pop();
        }
        self.out.val(Op::Make, 0, &all, to)
    }
    /// Writes a value, or what is at an address, to a place of the other type.
    fn give(&mut self, place: Val, v: Val, from: TypeId, to: TypeId) {
        if let Some(long) = self.long(from, to) {
            return self.give_long(place, v, from, long);
        }
        let parts = self.parts(from, to);
        if parts.is_empty() {
            let v = self.value(v, from);
            self.out.emit(Op::Store, 0, &[place, v], &[]);
        }
        for [a, b] in parts {
            let access = match self.t.types.get(to) {
                Type::Struct(s) => self.t.structs[s].fields[b.number as usize].access,
                _ => None,
            };
            if access.is_some_and(self.is_left) {
                continue;
            }
            let part = self.step(v, a);
            let place = self.step(place, b);
            self.give(place, part, a.ty, b.ty);
        }
    }
}
