//! Inputs of a fragment shader that are computed for another place than the pixel.
//!
//! The source names the input by a value, because functions can take it as a parameter.
//! Targets need the input itself, so this pass looks for the input from which the value was read.

use crate::clean;
use crate::facts::{Facts, Tables, split};
use slag_base::{Diag, Diags, List, Loc, Set, Span, Table, text};
use slag_ir::*;

/// The functions that compute an input anew, themselves or through what they call. `order` has callees first.
///
/// Only the entry point has the inputs, so these have to be put in the place of their calls.
pub fn users(m: &Module<Mono>, order: &[FuncId]) -> Table<FuncId, bool> {
    let mut users: Table<FuncId, bool> = m.funcs.iter().map(|_| false).collect();
    for &f in order {
        let b = &m.funcs[f].body;
        users[f] = b.order.as_slice().iter().any(|&i| match b.insts[i].op {
            Op::Attribute => true,
            Op::Call => users[FuncId(b.insts[i].data)],
            _ => false,
        });
    }
    users
}

/// Where the value of an [`Op::Attribute`] comes from.
struct Found {
    /// The input as a whole: a load from a global, or a parameter or its member.
    input: ValueId,
    global: Option<GlobalId>,
    /// The instructions that take a part of the input, or of its address, the first one last.
    parts: List<InstId>,
    interp: Interp,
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
            t: &mut t,
            params: &params,
            platform,
            diags: &mut *diags,
            vertices: &mut vertices,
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
    for f in with {
        check_vertices(m, f, &vertices, platform, diags);
    }
    (diags.errors() == before).then_some(())
}

/// Reports the inputs that are read as one value although they have become arrays.
fn check_vertices(
    m: &Module<Mono>,
    f: FuncId,
    vertices: &Set<GlobalId>,
    platform: &Platform,
    diags: &mut Diags,
) {
    let b = &m.funcs[f].body;
    for &i in b.order.as_slice() {
        let is_whole = b.insts[i].op == Op::Load
            && b.args(i)[0].as_const().is_some_and(
                |c| matches!(m.consts.get(c), Const::Global(g) if vertices.contains(g)),
            );
        if is_whole {
            let what = text!(
                "an input that is read both at a vertex and as one value for {}",
                platform.lang.name()
            );
            let at = Span::at(b.insts[i].loc, 1);
            let help = "read it with GetAttributeAtVertex everywhere";
            diags.push(Diag::unsupported(at, what).help(help));
        }
    }
}

struct Look<'a> {
    types: &'a Types,
    structs: &'a Structs,
    consts: &'a Consts,
    globals: &'a Table<GlobalId, Global>,
    params: &'a [Param],
    b: &'a Body<Mono>,
    defs: &'a Table<ValueId, Option<InstId>>,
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
        let Const::Global(g) = *self.consts.get(variable.as_const()?) else {
            return None;
        };
        if self.globals[g].kind != GlobalKind::Static || self.globals[g].io.is_none() {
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
                interp: io.map_or(Interp::default(), |io| io.interp),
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
                    let g = self.global(*next)?;
                    return Some(Found {
                        parts,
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
    platform: &'a Platform,
    diags: &'a mut Diags,
    vertices: &'a mut Set<GlobalId>,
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
        let v = self.compute(c, i, what, args[0], place);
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
    ) -> Result<Val, bool> {
        // The rows of a matrix are inputs of their own on some targets.
        let made = value.as_value().and_then(|v| self.defs[v]);
        if let Some(made) = made.filter(|m| c.src.insts[*m].op == Op::Make) {
            let ty = c.src.values[c.src.insts[made].results.at(0)];
            let is_matrix = matches!(
                self.t.types.get(ty),
                Type::Matrix { .. } | Type::Array { .. }
            );
            if is_matrix {
                let rows: Result<List<Val>, bool> = c
                    .src
                    .args(made)
                    .iter()
                    .map(|row| self.compute(c, i, what, *row, place))
                    .collect();
                return Ok(c.out.val(Op::Make, 0, &rows?, ty));
            }
        }
        let look = Look {
            types: self.t.types,
            structs: self.t.structs,
            consts: self.t.consts,
            globals: self.t.globals,
            params: self.params,
            b: c.src,
            defs: &self.defs,
        };
        let found = look.input(value).ok_or(false)?;
        if what == Attribute::Vertex && !found.interp.flat && !found.interp.per_vertex {
            return Err(true);
        }
        let ty = found.ty;
        let mut v = match found.global {
            Some(g) if what == Attribute::Vertex => {
                self.vertices.insert(g);
                let index = place.expect("the verifier has seen a place");
                let from = Val::constant(self.t.consts.add(Const::Global(g)));
                let to = self.t.types.ptr(ty, Space::Input);
                let from = c.out.val(Op::ElemPtr, 0, &[from, index], to);
                c.out.val(Op::Load, 0, &[from], ty)
            }
            Some(g) => {
                let number = self.t.types.get(ty).scalar();
                if number.is_none_or(|s| !s.is_float()) {
                    let what = text!(
                        "computing an input of integers for another place in {}",
                        self.platform.lang.name()
                    );
                    self.diags.push(Diag::unsupported(Span::at(i.loc, 1), what));
                }
                let from = Val::constant(self.t.consts.add(Const::Global(g)));
                let mut args = List::from([from]);
                args.extend(place.map(|p| self.converted(c, what, p)));
                c.out.val(Op::Attribute, i.data, &args, ty)
            }
            None => {
                let mut args = List::from([c.val(Val::value(found.input), self)]);
                args.extend(place);
                c.out.val(Op::Attribute, i.data, &args, ty)
            }
        };
        for &p in found.parts.iter().rev() {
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
