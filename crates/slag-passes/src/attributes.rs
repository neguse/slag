//! Inputs of a fragment shader that are computed for another place than the pixel.
//!
//! The source names the input by a value, because functions can take it as a parameter.
//! Targets need the input itself, so this pass looks for the input from which the value was read.

use crate::facts::{Facts, Tables, split};
use crate::{calls, clean, shown};
use slag_base::{Diag, Diags, List, Loc, Map, Set, Span, Table, text};
use slag_ir::*;

/// How many values may stand for one that is made of inputs, and through how many steps.
///
/// Each step can use the value before it several times, so the first number alone grows too fast.
const PIECES: usize = 1 << 12;
const STEPS: usize = 32;

/// The functions that compute an input anew, themselves or through what they call. `order` has callees first.
///
/// Only the entry point has the inputs, so these have to be put in the place of their calls.
pub fn users(m: &Module<Mono>, order: &[FuncId]) -> Table<FuncId, bool> {
    calls::reaching_ops(&m.funcs, order, &[Op::Attribute])
}

/// Where the value of an [`Op::Attribute`] comes from.
struct Found {
    /// The input as a whole: a load from a global, or a parameter or its member.
    input: ValueId,
    global: Option<GlobalId>,
    /// The instructions that take a part of the input, or of its address, the first one last.
    parts: List<InstId>,
    io: Io,
    /// The type of the input as a whole.
    ty: TypeId,
}

/// Lets each instruction that computes an input anew name the input.
///
/// Gives `None` when the value is not an input or the target cannot do it, and says where.
pub fn name_inputs(
    m: &mut Module<Mono>,
    order: &[FuncId],
    platform: &Platform,
    diags: &mut Diags,
) -> Option<()> {
    let before = diags.errors();
    let used = |f: &FuncId| {
        let b = &m.funcs[*f].body;
        let mut all = b.order.as_slice().iter();
        all.any(|&i| b.insts[i].op == Op::Attribute)
    };
    let with: List<FuncId> = order.iter().copied().filter(used).collect();
    // The inputs that have a value for each vertex instead of one.
    let mut vertices: Set<GlobalId> = Set::new();
    for &f in &with {
        let params = m.funcs[f].params.clone();
        let (mut t, funcs) = split(m);
        let mut edit = Name {
            defs: funcs[f].body.definitions(),
            copies: copies(&funcs[f].body),
            t: &mut t,
            params: &params,
            platform,
            diags: &mut *diags,
            vertices: &mut vertices,
            left: 0,
        };
        let mut new = Copier::run(&funcs[f].body, &mut edit);
        // The loads of whole inputs go, unless something else needs them.
        clean(&mut new, &mut t);
        funcs[f].body = new;
    }
    for g in vertices.iter() {
        let global = &mut m.globals[*g];
        global.ty = m.types.array(global.ty, 3);
        if let Some(io) = &mut global.io {
            io.interp = Interp {
                per_vertex: true,
                ..Interp::default()
            };
        }
    }
    // The source can also say it of an input, whether or not something reads it in this way.
    let is_told = |g: &Global| g.io.is_some_and(|io| io.interp.per_vertex);
    let inputs = m
        .globals
        .iter()
        .filter(|(_, g)| g.kind == GlobalKind::Input);
    let vertices: Set<GlobalId> = inputs.filter(|(_, g)| is_told(g)).map(|g| g.0).collect();
    if !vertices.is_empty() {
        for &f in order {
            check_vertices(m, f, &vertices, platform, diags);
        }
    }
    (diags.errors() == before).then_some(())
}

/// Reports the inputs that are read as one value although they have one for each vertex.
fn check_vertices(
    m: &mut Module<Mono>,
    f: FuncId,
    vertices: &Set<GlobalId>,
    platform: &Platform,
    diags: &mut Diags,
) {
    let b = &m.funcs[f].body;
    let is_whole = |i: &&InstId| {
        let place = b.args(**i).first().and_then(|a| a.as_const());
        b.insts[**i].op == Op::Load
            && place.is_some_and(
                |c| matches!(m.consts.get(c), Const::Global(g) if vertices.contains(g)),
            )
    };
    let whole: List<InstId> = b
        .order
        .as_slice()
        .iter()
        .filter(is_whole)
        .copied()
        .collect();
    if whole.is_empty() {
        return;
    }
    let needed = shown::needed(b);
    let mut told = List::new();
    for i in whole {
        let v = b.insts[i].results.at(0);
        if !needed[v] {
            told.push(v);
            continue;
        }
        let what = text!(
            "reading an input that has a value for each vertex as one value for {}",
            platform.lang.name()
        );
        let at = Span::at(b.insts[i].loc, 1);
        let help = "read it with GetAttributeAtVertex everywhere";
        diags.push(Diag::unsupported(at, what).help(help));
    }
    let (mut t, funcs) = split(m);
    let body = &funcs[f].body;
    let new = Copier::run(body, &mut Forget { t: &mut t, told });
    funcs[f].body = new;
}

/// Copies a function without the values that only a debugger would show.
struct Forget<'a, 'b> {
    t: &'a mut Tables<'b>,
    told: List<ValueId>,
}

impl Edit<Mono, Mono> for Forget<'_, '_> {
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
        let result = c.src.insts[id].results.first();
        let Some(v) = result.filter(|v| self.told.contains(v)) else {
            return false;
        };
        let none = Facts::<Mono>::undef(self.t, c.src.values[v]);
        c.map(v, none);
        true
    }
}

/// The local variables that have one value from their only write on, each with that value.
///
/// The write has to stand beside the variable.
/// Another one could run several times, or take its value from an instruction that is out of sight where the variable is read.
fn copies(b: &Body<Mono>) -> Map<ValueId, Option<Val>> {
    // Which variable an address leads into.
    let mut inside: Map<ValueId, ValueId> = Map::new();
    // A variable without a value here has another one at times.
    let mut known: Map<ValueId, Option<Val>> = Map::new();
    let mut open = List::from([b.root]);
    while let Some(region) = open.pop() {
        let mut own: Set<ValueId> = Set::new();
        for &id in b.insts_of(region) {
            let (i, args) = (&b.insts[id], b.args(id));
            open.extend(i.regions.iter());
            let of = |v: &Val| v.as_value().and_then(|v| inside.get(&v).copied());
            match (i.op, i.results.first()) {
                (Op::Var, Some(v)) => {
                    inside.insert(v, v);
                    own.insert(v);
                }
                (Op::FieldPtr | Op::ElemPtr, Some(v)) => {
                    if let Some(variable) = of(&args[0]) {
                        inside.insert(v, variable);
                    }
                }
                (Op::Load, _) => {}
                (Op::Store, _) => {
                    let whole = args[0].as_value().filter(|v| own.contains(v));
                    if let Some(v) = of(&args[0]) {
                        let is_first = whole.is_some() && !known.contains_key(&v);
                        known.insert(v, is_first.then_some(args[1]));
                    }
                    if let Some(v) = of(&args[1]) {
                        known.insert(v, None);
                    }
                }
                _ => {
                    for v in args.iter().filter_map(of) {
                        known.insert(v, None);
                    }
                }
            }
        }
    }
    known
}

struct Look<'a> {
    types: &'a Types,
    structs: &'a Structs,
    consts: &'a Consts,
    globals: &'a Table<GlobalId, Global>,
    params: &'a [Param],
    b: &'a Body<Mono>,
    defs: &'a Table<ValueId, Option<InstId>>,
    copies: &'a Map<ValueId, Option<Val>>,
}

impl Look<'_> {
    /// The input that an address names.
    fn global(&self, v: Val) -> Option<GlobalId> {
        match *self.consts.get(v.as_const()?) {
            Const::Global(g) if self.globals[g].kind == GlobalKind::Input => Some(g),
            _ => None,
        }
    }
    /// The input that a variable of the program stands for, as an `in` outside of functions does in GLSL.
    ///
    /// Only such a variable says how it is exchanged, and it gets its value once, at the start of the entry point.
    fn stands_for(&self, variable: Val) -> Option<Val> {
        if let Some(v) = variable.as_value() {
            // An array that the code indexes with a variable is in memory.
            return self.copies.get(&v).copied().flatten();
        }
        let Const::Global(g) = *self.consts.get(variable.as_const()?) else {
            return None;
        };
        let g = &self.globals[g];
        if g.kind != GlobalKind::Static || g.space != Space::Private || g.io.is_none() {
            return None;
        }
        let mut all = self.b.order.as_slice().iter();
        let store = all.find(|&&i| {
            self.b.insts[i].op == Op::Store && self.b.args(i).first() == Some(&variable)
        });
        self.b.args(*store?).get(1).copied()
    }
    fn input(&self, v: Val) -> Option<Found> {
        let b = self.b;
        let mut v = v.as_value()?;
        let mut parts = List::new();
        loop {
            let found = |global, io: Option<Io>| Found {
                input: v,
                global,
                parts: List::new(),
                io: io.unwrap_or_default(),
                ty: b.values[v],
            };
            let Some(i) = self.defs[v] else {
                let k = b.params().iter().position(|p| p == v)?;
                let io = self.params.get(k)?.io;
                return io.map(|io| Found {
                    parts,
                    ..found(None, Some(io))
                });
            };
            let next = b.args(i).first()?;
            match b.insts[i].op {
                Op::Load => {
                    let mut place = *next;
                    let mut inside = List::new();
                    while let Some(p) = place.as_value().and_then(|p| self.defs[p])
                        && matches!(b.insts[p].op, Op::FieldPtr | Op::ElemPtr)
                    {
                        inside.push(p);
                        place = b.args(p)[0];
                    }
                    if let Some(value) = self.stands_for(place) {
                        parts.extend(inside);
                        v = value.as_value()?;
                        continue;
                    }
                    let g = self.global(place)?;
                    parts.extend(inside);
                    return Some(Found {
                        parts,
                        ty: self.globals[g].ty,
                        ..found(Some(g), self.globals[g].io)
                    });
                }
                Op::Field => {
                    let of = next.as_value()?;
                    let Type::Struct(s) = self.types.get(b.values[of]) else {
                        return None;
                    };
                    let io = self.structs[s].fields[b.insts[i].data as usize].io;
                    if self.defs[of].is_none() && b.params().iter().any(|p| p == of) && io.is_some()
                    {
                        return Some(Found {
                            parts,
                            ..found(None, io)
                        });
                    }
                    parts.push(i);
                }
                // The members of a block are inputs of their own.
                Op::Make if matches!(self.types.get(b.values[v]), Type::Struct(_)) => {
                    let part = b.insts[parts.pop()?];
                    if !matches!(part.op, Op::Field | Op::FieldPtr) {
                        return None;
                    }
                    v = b.args(i).get(part.data as usize)?.as_value()?;
                    continue;
                }
                Op::Swizzle | Op::Elem => parts.push(i),
                _ => return None,
            }
            v = next.as_value()?;
        }
    }
}

struct Name<'a, 'b> {
    t: &'a mut Tables<'b>,
    params: &'a [Param],
    defs: Table<ValueId, Option<InstId>>,
    copies: Map<ValueId, Option<Val>>,
    platform: &'a Platform,
    diags: &'a mut Diags,
    vertices: &'a mut Set<GlobalId>,
    /// How many more values can become part of the present one.
    left: usize,
}

impl Name<'_, '_> {
    fn report(&mut self, loc: Loc, what: Attribute, is_input: bool, is_known: bool) {
        let at = Span::at(loc, 1);
        self.diags.push(if what == Attribute::Vertex {
            Diag::error(
                39027,
                at,
                "'GetAttributeAtVertex' must reference a vertex input directly, and the vertex input must be decorated with 'pervertex' or 'nointerpolation'.",
            )
            .help(match is_input {
                true => "add `nointerpolation` to the declaration of the input",
                false => "pass a parameter of the entry point, or a member of one",
            })
        } else if is_known {
            let what = "a number that is no input cannot be computed for another place";
            Diag::error(31208, at, what).help("pass an input of the fragment shader")
        } else {
            Diag::unsupported(at, "computing something that is not an input for another place")
                .help("pass a parameter of the entry point, or a member of one")
        });
    }
}

impl Edit<Mono, Mono> for Name<'_, '_> {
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
        if i.op != Op::Attribute {
            return false;
        }
        let what = Attribute::from_bits(i.data);
        let old = i.results.at(0);
        let args = c.src.args(id);
        let place = args.get(1).map(|p| c.val(*p, self));
        self.left = PIECES;
        let v = self.compute(c, i, what, args[0], place, STEPS);
        let v = v.unwrap_or_else(|is_input| {
            self.report(i.loc, what, is_input, args[0].as_value().is_none());
            Facts::<Mono>::undef(self.t, c.src.values[old])
        });
        c.map(old, v);
        true
    }
}

impl Name<'_, '_> {
    /// The value of an input at the place, or whether there is an input at all if that is not possible.
    fn compute(
        &mut self,
        c: &mut Copier<'_, Mono, Mono>,
        i: Inst,
        what: Attribute,
        value: Val,
        place: Option<Val>,
        steps: usize,
    ) -> Result<Val, bool> {
        self.left = self.left.saturating_sub(1);
        if self.left == 0 {
            return Err(false);
        }
        let look = Look {
            types: self.t.types,
            structs: self.t.structs,
            consts: self.t.consts,
            globals: self.t.globals,
            params: self.params,
            b: c.src,
            defs: &self.defs,
            copies: &self.copies,
        };
        let Some(found) = look.input(value) else {
            // The lines of a matrix are inputs of their own on some targets.
            let from = value.as_value().and_then(|v| self.defs[v]).ok_or(false)?;
            let part = c.src.insts[from];
            let made = self
                .pieces(c.src, from)
                .filter(|_| steps > 0)
                .ok_or(false)?;
            let mut args = List::new();
            for (k, a) in c.src.args(from).iter().enumerate() {
                args.push(match k < made {
                    true => self.compute(c, i, what, *a, place, steps - 1)?,
                    false => c.val(*a, self),
                });
            }
            let ty = c.src.values[part.results.at(0)];
            return Ok(c.out.val(part.op, part.data, &args, ty));
        };
        let interp = found.io.interp;
        if what == Attribute::Vertex {
            if !interp.flat && !interp.per_vertex {
                return Err(true);
            }
        } else if interp.flat || self.number(found.ty).is_some_and(|s| !s.is_float()) {
            // It is the same everywhere in a triangle, and no target computes it anew.
            return Ok(c.val(value, self));
        } else if self.platform.lang == Lang::Glsl && found.io.system == Some(System::Position) {
            let what = "computing `SV_Position` for another place in GLSL";
            let help =
                "pass the position a second time with a semantic of its own, and compute that";
            let d = Diag::unsupported(Span::at(i.loc, 1), what);
            self.diags.push(d.help(help));
        }
        let Found { mut parts, ty, .. } = found;
        // What the targets compute is a number or a vector, so elements of arrays are chosen before.
        let (mut inner, mut elements) = (ty, List::new());
        while let Type::Array { elem, .. } = self.t.types.get(inner) {
            let p = parts.pop().ok_or(false)?;
            elements.push(c.val(c.src.args(p)[1], self));
            inner = elem;
        }
        let from = match found.global {
            Some(g) => {
                let from = Val::constant(self.t.consts.add(Const::Global(g)));
                match (what, place) {
                    (Attribute::Vertex, Some(corner)) => {
                        self.vertices.insert(g);
                        let to = self.t.types.ptr(ty, Space::Input);
                        c.out.val(Op::ElemPtr, 0, &[from, corner], to)
                    }
                    _ => from,
                }
            }
            None => c.val(Val::value(found.input), self),
        };
        let place = match found.global {
            Some(_) if what != Attribute::Vertex => place.map(|p| self.converted(c, what, p)),
            _ => place,
        };
        let is_global = found.global.is_some();
        let mut v = self.element(c, i, (from, ty, is_global), &elements, place)?;
        for &p in parts.iter().rev() {
            let mut args = List::from([v]);
            args.extend(c.src.args(p)[1..].iter().map(|a| c.val(*a, self)));
            let part = c.src.insts[p];
            let ty = c.src.values[part.results.at(0)];
            let (op, ty) = match (part.op, self.t.types.get(ty)) {
                (Op::FieldPtr, Type::Ptr { to, .. }) => (Op::Field, to),
                (Op::ElemPtr, Type::Ptr { to, .. }) => (Op::Elem, to),
                (op, _) => (op, ty),
            };
            v = c.out.val(op, part.data, &args, ty);
        }
        Ok(v)
    }
    /// The scalars that a value is made of, also when it is an array.
    fn number(&self, mut ty: TypeId) -> Option<Scalar> {
        while let Type::Array { elem, .. } = self.t.types.get(ty) {
            ty = elem;
        }
        self.t.types.get(ty).scalar()
    }
    /// Computes the element of an input, or of the values of its corners, that the indices lead to.
    fn element(
        &mut self,
        c: &mut Copier<'_, Mono, Mono>,
        i: Inst,
        (from, ty, is_global): (Val, TypeId, bool),
        indices: &[Val],
        place: Option<Val>,
    ) -> Result<Val, bool> {
        self.left = self.left.saturating_sub(1);
        if self.left == 0 {
            return Err(false);
        }
        let Some((&index, rest)) = indices.split_first() else {
            if Attribute::from_bits(i.data) == Attribute::Vertex && is_global {
                return Ok(c.out.val(Op::Load, 0, &[from], ty));
            }
            let mut args = List::from([from]);
            args.extend(place);
            return Ok(c.out.val(Op::Attribute, i.data, &args, ty));
        };
        let Type::Array { elem, len, .. } = self.t.types.get(ty) else {
            return Err(false);
        };
        let of = |s: &mut Self, c: &mut Copier<'_, Mono, Mono>, index: Val| {
            let (op, to) = match is_global {
                true => (Op::ElemPtr, s.t.types.ptr(elem, Space::Input)),
                false => (Op::Elem, elem),
            };
            let from = c.out.val(op, 0, &[from, index], to);
            s.element(c, i, (from, elem, is_global), rest, place)
        };
        if self.platform.lang != Lang::Dxil || index.is_const() {
            return of(self, c, index);
        }
        // The operations of DXIL name an input by constants, so all elements are computed and one of them counts.
        let mut all = List::new();
        for k in 0..len {
            let k = Facts::<Mono>::uint(self.t, k);
            all.push(of(self, c, k)?);
        }
        let mut one = ty;
        for _ in indices {
            if let Type::Array { elem, .. } = self.t.types.get(one) {
                one = elem;
            }
        }
        let made = self.t.types.array(one, len);
        let made = c.out.val(Op::Make, 0, &all, made);
        Ok(c.out.val(Op::Elem, 0, &[made, index], one))
    }
    /// How many of the operands are taken apart or put together by an instruction that does nothing else.
    fn pieces(&self, b: &Body<Mono>, id: InstId) -> Option<usize> {
        let types = &self.t.types;
        let ty = |v: ValueId| types.get(b.values[v]);
        let args = b.args(id);
        let result = ty(b.insts[id].results.at(0));
        match b.insts[id].op {
            Op::Make if !matches!(result, Type::Struct(_)) => Some(args.len()),
            Op::Elem | Op::Swizzle | Op::Transpose => Some(1),
            // The same matrix, with another order in memory.
            Op::Cast => match (ty(args[0].as_value()?), result) {
                (Type::Matrix { scalar: a, .. }, Type::Matrix { scalar: b, .. }) if a == b => {
                    Some(1)
                }
                _ => None,
            },
            _ => None,
        }
    }
    /// The place in the form of the targets with inputs in globals.
    fn converted(&mut self, c: &mut Copier<'_, Mono, Mono>, what: Attribute, place: Val) -> Val {
        if what == Attribute::Snapped {
            let constant = place.as_const().map(|k| self.t.consts.get(k));
            let ty = match (place.as_value(), constant) {
                (Some(v), _) => Some(c.out.ty(v)),
                (_, Some(&Const::Composite(t, _) | &Const::Zero(t) | &Const::Undef(t))) => Some(t),
                (_, Some(&Const::Calc { ty, .. })) => Some(ty),
                _ => None,
            };
            let scalar = ty.and_then(|t| self.t.types.get(t).scalar());
            return match scalar {
                Some(Scalar::F32) => place,
                _ => self.in_pixels(c, place),
            };
        }
        let int = self.t.types.scalar(Scalar::I32);
        c.out.val(Op::Cast, 0, &[place], int)
    }
    /// Turns sixteenths of a pixel into the two floats that the other targets want.
    fn in_pixels(&mut self, c: &mut Copier<'_, Mono, Mono>, place: Val) -> Val {
        let ty = self.t.types.vector(Scalar::F32, 2);
        let x = c.out.val(Op::Cast, 0, &[place], ty);
        let part = Scalar::F32.float_bits(1.0 / 16.0);
        let part = Val::constant(self.t.consts.add(Const::Scalar(Scalar::F32, part)));
        let part = c.out.val(Op::Splat, 0, &[part], ty);
        c.out.val(Op::Mul, 0, &[x, part], ty)
    }
}
