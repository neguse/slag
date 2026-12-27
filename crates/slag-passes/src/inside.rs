//! Numbers inside of lists and structs that compilers behind slag's output do not keep right.
//!
//! **SPIRV-Cross has no truth values in structs.**
//! It declares small numbers in their place, and hands on what it reads there without turning it back.
//! Metal's compiler then refuses vectors and arrays of them, no matter whether slag or glslang has made the SPIR-V.
//! So these are numbers in there, 1 for `true` and 0 for `false`.
//! A single truth value in a struct without lists stays, because Metal's language turns that one back by itself.
//!
//! **Apple's compiler reads wrong truth values out of lists in lists.**
//! When it knows what is in a variable, it makes a table of it, and small numbers in such tables come from the wrong place (see [`crate::tables`]).
//! So WGSL has numbers in lists too.
//!
//! **Apple's compiler loses vectors of three when a list of them is copied.**
//! Where the list holds constants, a vector that begins with a zero may come out as zeros altogether.
//! Lists of vectors of four are copied rightly, so a fourth number that is always zero stands behind the three.
//! In Metal's language slag writes each copy itself, so that the compiler does not see where it comes from.
//! In the other languages the compilers in between add copies of their own.

use crate::facts::{Facts, Shape, Tables, split};
use crate::lists::passes_on;
use crate::lone::kept;
use crate::values::is_memory;
use slag_base::{List, Map, Set};
use slag_ir::borders::with_parts;
use slag_ir::*;

/// Gives such numbers another form in all functions and variables.
pub fn settle(m: &mut Module<Mono>, platform: &Platform) {
    if !matches!(platform.lang, Lang::Spirv | Lang::Glsl | Lang::Wgsl) {
        return;
    }
    let mut forms = Forms {
        is_khronos: platform.lang.is_khronos(),
        held: held(m),
        kept: kept(m),
        new: Map::new(),
    };
    let old: List<TypeId> = m.types.iter().map(|(id, _)| id).collect();
    for ty in old {
        forms.whole(m, ty);
    }
    let types = forms.new;
    if types.iter().all(|(old, new)| old == new) {
        return;
    }
    // The addresses in the functions tell what the variables hold, so these come first.
    let (mut t, _) = split(m);
    let mut e = Rewrite {
        t: &mut t,
        types: &types,
    };
    let globals = e.t.globals.iter();
    let globals: List<(TypeId, Option<ConstId>)> = globals.map(|(_, g)| (g.ty, g.init)).collect();
    let globals: List<(TypeId, Option<ConstId>)> = (globals.iter())
        .map(|&(ty, init)| {
            let ty = e.ty(ty);
            (ty, init.map(|c| e.constant_as(c, ty)))
        })
        .collect();
    for ((_, g), &(ty, init)) in m.globals.iter_mut().zip(&globals) {
        (g.ty, g.init) = (ty, init);
    }
    let (mut t, funcs) = split(m);
    let mut e = Rewrite {
        t: &mut t,
        types: &types,
    };
    for (_, f) in funcs.iter_mut() {
        f.result = e.ty(f.result);
        f.body = Copier::run(&f.body, &mut e);
    }
}

/// All types with lists that a thread holds in a variable or as a value, and what they are made of.
///
/// Constants in which the program only looks for a part are never copied.
/// Without a list everything becomes single values.
fn held(m: &Module<Mono>) -> Set<TypeId> {
    let is_list = |t: Type| matches!(t, Type::Array { .. } | Type::LateArray { .. });
    let is_variable = |g: &Global| matches!(g.kind, GlobalKind::Static | GlobalKind::Shared);
    let variables = m.globals.iter().filter(|(_, g)| is_variable(g));
    let mut found: List<TypeId> = variables.map(|(_, g)| g.ty).collect();
    let behind = |ty: TypeId| match m.types.get(ty) {
        Type::Ptr { to, .. } => to,
        _ => ty,
    };
    for (_, f) in m.funcs.iter() {
        let b = &f.body;
        for (_, i) in b.insts.iter() {
            let types = i.results.iter().map(|v| b.values[v]);
            match i.op {
                Op::Var => found.extend(types.map(behind)),
                _ => found.extend(types),
            }
        }
        // A compiler in between may give a function the address of a copy.
        for (_, r) in b.regions.iter() {
            found.extend(r.params.iter().map(|v| behind(b.values[v])));
        }
    }
    found.retain(|&ty| contains(&m.types, &m.structs, ty, is_list));
    with_parts(m, found)
}

/// Finds out what each type becomes.
struct Forms {
    is_khronos: bool,
    held: Set<TypeId>,
    kept: Set<TypeId>,
    new: Map<TypeId, TypeId>,
}

impl Forms {
    /// What a type becomes that stands alone.
    fn whole(&mut self, m: &mut Module<Mono>, ty: TypeId) -> TypeId {
        if let Some(&new) = self.new.get(&ty) {
            return new;
        }
        let new = match m.types.get(ty) {
            _ if self.kept.contains(&ty) => ty,
            Type::Array {
                elem,
                len,
                stride: 0,
            } => {
                let elem = self.part(m, ty, elem);
                m.types.array(elem, len)
            }
            Type::LateArray {
                elem,
                len,
                stride: 0,
            } => {
                let elem = self.part(m, ty, elem);
                m.types.add(Type::LateArray {
                    elem,
                    len,
                    stride: 0,
                })
            }
            Type::Struct(s) if m.structs[s].memory.is_none() && m.structs[s].outside.is_none() => {
                let mut def = m.structs[s].clone();
                for f in &mut def.fields {
                    f.ty = self.part(m, ty, f.ty);
                }
                let mut fields = def.fields.iter().zip(&m.structs[s].fields);
                match fields.all(|(new, old)| new.ty == old.ty) {
                    true => ty,
                    false => {
                        let s = m.structs.push(def);
                        m.types.add(Type::Struct(s))
                    }
                }
            }
            Type::Ptr { to, space } if !is_memory(space) => {
                let to = self.whole(m, to);
                m.types.ptr(to, space)
            }
            _ => ty,
        };
        self.new.insert(ty, new);
        new
    }
    /// What the type of a part becomes inside of another one.
    fn part(&mut self, m: &mut Module<Mono>, whole: TypeId, ty: TypeId) -> TypeId {
        let is_held = self.held.contains(&whole);
        let is_field = matches!(m.types.get(whole), Type::Struct(_));
        match m.types.get(ty) {
            Type::Scalar(Scalar::Bool) if is_held => m.types.scalar(Scalar::U32),
            Type::Vector(s, n) => {
                let s = match s {
                    Scalar::Bool if is_held || is_field && self.is_khronos => Scalar::U32,
                    s => s,
                };
                let n = if n == 3 && is_held { 4 } else { n };
                m.types.vector(s, n as u32)
            }
            _ => self.whole(m, ty),
        }
    }
}

type C<'a, 'b> = &'a mut Copier<'b, Mono, Mono>;

/// Changes the form of numbers where they go into something, and back where they come out.
///
/// The new type of the whole tells which form a part of it has.
struct Rewrite<'a, 'b> {
    t: &'a mut Tables<'b>,
    types: &'a Map<TypeId, TypeId>,
}

impl Rewrite<'_, '_> {
    fn constant_as(&mut self, c: ConstId, ty: TypeId) -> ConstId {
        let new = match self.t.consts.get(c).clone() {
            Const::Scalar(_, bits) => match self.t.types.get(ty) {
                Type::Scalar(s) => Const::Scalar(s, bits),
                _ => return c,
            },
            Const::Zero(_) => Const::Zero(ty),
            Const::Undef(_) => Const::Undef(ty),
            Const::Composite(_, parts) => {
                let mut parts: List<ConstId> = (0..)
                    .zip(&parts)
                    .map(|(k, &part)| {
                        let ty = self.part(ty, k);
                        self.constant_as(part, ty)
                    })
                    .collect();
                if let (3, Type::Vector(s, 4)) = (parts.len(), self.t.types.get(ty)) {
                    parts.push(self.t.consts.add(Const::Scalar(s, 0)));
                }
                Const::Composite(ty, parts)
            }
            _ => return c,
        };
        self.t.consts.add(new)
    }
    /// The same value in the type that its place has.
    fn fit(&mut self, c: C, mut v: Val, ty: TypeId) -> Val {
        if self.type_of(c, v) == ty {
            return v;
        }
        if let Some(k) = v.as_const() {
            return Val::constant(self.constant_as(k, ty));
        }
        let new = self.t.types.get(ty);
        let s = new.scalar().expect("only numbers have another form inside");
        let width = |t: Type| t.width().unwrap_or(1);
        let old = self.type_of(c, v);
        if width(self.t.types.get(old)) > width(new) {
            let old = self.t.types.get(old).scalar().expect("a number");
            let part = self.t.types.vector(old, width(new));
            let xyz = Swizzle::new(&[0, 1, 2]).0;
            v = c.out.val(Op::Swizzle, xyz, &[v], part);
        }
        let old = self.type_of(c, v);
        if self.t.types.get(old).scalar() != Some(s) {
            let ty = self.t.types.with_scalar(old, s);
            v = c.out.val(Op::Cast, 0, &[v], ty);
        }
        if self.type_of(c, v) != ty {
            // An undefined number would be as much of a gap as no number.
            let last = Val::constant(self.t.consts.add(Const::Scalar(s, 0)));
            v = c.out.val(Op::Make, 0, &[v, last], ty);
        }
        v
    }
    fn type_of(&mut self, c: C, v: Val) -> TypeId {
        Facts::<Mono>::ty_of(self.t, &c.out, v)
    }
    /// The type of a part. Only those of a struct differ.
    fn part(&mut self, whole: TypeId, k: usize) -> TypeId {
        match Facts::<Mono>::shape(self.t, whole) {
            Shape::Struct(fields) => fields[k],
            Shape::Array(part, _)
            | Shape::Open(part)
            | Shape::Vector(part, _)
            | Shape::Matrix(part, _)
            | Shape::Coop(part, _) => part,
            s @ (Shape::Scalar | Shape::Other) => unreachable!("{s:?} has no parts"),
        }
    }
    /// What an address leads to. The host decides what its own memory looks like, so there it is `None`.
    fn place(&mut self, c: C, at: Val) -> Option<(TypeId, Space)> {
        let at = self.type_of(c, at);
        match self.t.types.get(at) {
            Type::Ptr { to, space } if !is_memory(space) => Some((to, space)),
            _ => None,
        }
    }
    /// The same for something whose parts are not in their places yet.
    fn rebuild(&mut self, c: C, v: Val, ty: TypeId) -> Val {
        let (op, count) = match Facts::<Mono>::shape(self.t, ty) {
            Shape::Struct(fields) => (Op::Field, fields.len()),
            Shape::Array(_, len) => (Op::Elem, len as usize),
            _ => return self.fit(c, v, ty),
        };
        let old = self.type_of(c, v);
        if old == ty {
            return v;
        }
        let mut parts: List<Val> = List::new();
        for k in 0..count {
            let part = self.part(old, k);
            let x = match op {
                Op::Field => c.out.val(op, k as u32, &[v], part),
                _ => {
                    let k = Facts::<Mono>::uint(self.t, k as u32);
                    c.out.val(op, 0, &[v, k], part)
                }
            };
            let part = self.part(ty, k);
            parts.push(self.rebuild(c, x, part));
        }
        c.out.val(Op::Make, 0, &parts, ty)
    }
    /// Writes an instruction that gives something of this type, and turns it into what the program goes on with.
    fn give(&mut self, c: C, i: &Inst, args: &[Val], ty: TypeId) {
        let new = c.out.emit(i.op, i.data, args, &[ty]);
        c.out.set_flags(new, i.flags);
        let v = i.results.first().expect("it gives something");
        let wanted = self.ty(c.src.values[v]);
        let new = c.out.result(new, 0);
        let new = self.fit(c, new, wanted);
        c.map(v, new);
    }
}

impl Edit<Mono, Mono> for Rewrite<'_, '_> {
    fn ty(&mut self, ty: TypeId) -> TypeId {
        self.types.get(&ty).copied().unwrap_or(ty)
    }
    fn constant(&mut self, c: ConstId) -> Val {
        let old = Facts::<Mono>::const_ty(self.t, Val::constant(c));
        match self.ty(old) {
            new if new == old => Val::constant(c),
            new => Val::constant(self.constant_as(c, new)),
        }
    }
    fn callee(&mut self, f: FuncId) -> FuncId {
        f
    }
    fn inst(&mut self, c: &mut Copier<'_, Mono, Mono>, id: InstId) -> bool {
        let (b, i, old) = (c.src, c.src.insts[id], c.src.args(id));
        let ty = i.results.first().map(|v| b.values[v]);
        match (i.op, ty) {
            (Op::Field | Op::Elem, _) => {
                let args = c.vals(old, self);
                let whole = self.type_of(c, args[0]);
                let part = self.part(whole, i.data as usize);
                self.give(c, &i, &args, part);
            }
            (Op::FieldPtr | Op::ElemPtr, _) => {
                let args = c.vals(old, self);
                let Some((whole, space)) = self.place(c, args[0]) else {
                    return false;
                };
                let part = self.part(whole, i.data as usize);
                let ty = self.t.types.ptr(part, space);
                let new = c.out.val(i.op, i.data, &args, ty);
                c.map(i.results.at(0), new);
            }
            (Op::Load, _) => {
                let args = c.vals(old, self);
                let Some((whole, _)) = self.place(c, args[0]) else {
                    return false;
                };
                self.give(c, &i, &args, whole);
            }
            (Op::Store | Op::StoreSwizzle, _) => {
                let mut args = c.vals(old, self);
                let Some((mut there, _)) = self.place(c, args[0]) else {
                    return false;
                };
                if i.op == Op::StoreSwizzle {
                    let s = self.t.types.get(there).scalar();
                    let some = self.type_of(c, args[1]);
                    let s = s.expect("only vectors have components");
                    there = self.t.types.with_scalar(some, s);
                }
                args[1] = self.fit(c, args[1], there);
                let new = c.out.emit(i.op, i.data, &args, &[]);
                c.out.set_flags(new, i.flags);
            }
            (Op::WithField | Op::WithElem, Some(ty)) => {
                let mut args = c.vals(old, self);
                let ty = self.ty(ty);
                let part = self.part(ty, i.data as usize);
                let last = args.len() - 1;
                args[last] = self.fit(c, args[last], part);
                self.give(c, &i, &args, ty);
            }
            // The parts of a vector or matrix stand alone.
            (Op::Make | Op::Splat, Some(ty)) if self.t.types.get(ty).scalar().is_none() => {
                let mut args = c.vals(old, self);
                let ty = self.ty(ty);
                for (k, a) in (0..).zip(args.iter_mut()) {
                    let part = self.part(ty, k);
                    *a = self.fit(c, *a, part);
                }
                self.give(c, &i, &args, ty);
            }
            // A debugger shows the types of the source.
            (Op::Shown, Some(ty)) => {
                let new = c.out.val(i.op, i.data, &[], ty);
                c.map(i.results.at(0), new);
            }
            (Op::Var, Some(ty)) if i.flags & flags::SHOWN != 0 && self.ty(ty) != ty => {
                let new = self.ty(ty);
                let new = c.out.val(i.op, i.data, &[], new);
                c.map(i.results.at(0), new);
                let source = Facts::<Mono>::pointee(self.t, ty);
                let shown = c.out.val(Op::Shown, i.data, &[], source);
                c.out.emit(Op::Tell, 0, &[shown, new], &[]);
            }
            (Op::Var | Op::Call, _) => return false,
            // The other instructions say themselves what they give.
            (op, Some(ty)) if self.ty(ty) != ty && !passes_on(op) => {
                let args = c.vals(old, self);
                let types: List<TypeId> = i.results.iter().map(|v| b.values[v]).collect();
                let new = c.out.emit(i.op, i.data, &args, &types);
                c.out.set_flags(new, i.flags);
                for (k, v) in i.results.iter().enumerate() {
                    let (new, ty) = (c.out.result(new, k), self.ty(b.values[v]));
                    let new = self.rebuild(c, new, ty);
                    c.map(v, new);
                }
            }
            _ => return false,
        }
        true
    }
}
