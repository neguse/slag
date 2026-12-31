//! Takes the arrays out of the immediate data of WGSL, which is its name for push constants.
//!
//! The language allows no arrays there, and in memory a matrix is an array of its lines, too.
//! Such an array becomes a matrix again, whose columns are the lines, and every other one a struct with a field for each element.
//! Where only the running shader knows the index, all elements are loaded and one of them is taken.

use crate::facts::{Tables, split};
use slag_base::{Diag, Diags, List, Map, Names, Span, text};
use slag_ir::*;

/// How many elements all arrays of a block may have together. Devices have room for some hundred bytes.
const MOST: u32 = 1024;

/// Changes the blocks and everything that reads them. All loads are those of numbers and vectors by now.
pub fn settle(m: &mut Module<Mono>, names: &mut Names, diags: &mut Diags) {
    let mut contents: Map<GlobalId, TypeId> = Map::new();
    let mut types = Map::new();
    let (_, used) = m.reached(m.roots());
    for &g in used.iter() {
        let global = &m.globals[g];
        let is_push = |b: &Binding| b.class == BindClass::PushConstant;
        let Type::ConstantBuffer { elem, rules } = m.types.get(global.ty) else {
            continue;
        };
        if !global.bindings.iter().any(is_push) || elements(m, elem) == 0 {
            continue;
        }
        if elements(m, elem) > MOST {
            let what = text!("push constants with more than {MOST} elements in arrays for WGSL");
            let help = "put the arrays into a constant buffer";
            diags.push(Diag::unsupported(global.span, what, help));
            continue;
        }
        let new = convert(m, names, &mut types, rules, elem);
        m.globals[g].ty = m.types.add(Type::ConstantBuffer { elem: new, rules });
        contents.insert(g, new);
    }
    if contents.is_empty() {
        return;
    }
    let (mut t, funcs) = split(m);
    for (_, f) in funcs.iter_mut() {
        let mut edit = Reader {
            t: &mut t,
            contents: &contents,
            handles: Map::new(),
            places: Map::new(),
            diags,
        };
        f.body = Copier::run(&f.body, &mut edit);
    }
}

/// How many elements the arrays in a type have.
fn elements(m: &Module<Mono>, ty: TypeId) -> u32 {
    match m.types.get(ty) {
        Type::Array { elem, len, .. } => len.saturating_mul(elements(m, elem).max(1)),
        Type::Struct(s) => {
            (m.structs[s].fields.iter()).fold(0, |n: u32, f| n.saturating_add(elements(m, f.ty)))
        }
        _ => 0,
    }
}

/// The size of a number and the alignment of the vector around it.
fn natural(line: Type) -> Option<(u32, u32)> {
    match line {
        Type::Scalar(s) => Some((s.bits() / 8, s.bits() / 8)),
        Type::Vector(s, n) => Some((s.bits() / 8, (n as u32).next_power_of_two() * s.bits() / 8)),
        _ => None,
    }
}

/// The matrix of the language that lies in memory like an array of vectors.
fn as_matrix(line: Type, len: u32, stride: u32) -> Option<Type> {
    let (Type::Vector(scalar @ (Scalar::F32 | Scalar::F16), cols), 2..=4) = (line, len) else {
        return None;
    };
    (natural(line)?.1 == stride).then_some(Type::Matrix {
        scalar,
        rows: len as u8,
        cols,
        major: Major::Row,
    })
}

/// Gives the type without arrays. `types` has those that are known already.
fn convert(
    m: &mut Module<Mono>,
    names: &mut Names,
    types: &mut Map<TypeId, TypeId>,
    rules: Rules,
    ty: TypeId,
) -> TypeId {
    if let Some(&t) = types.get(&ty) {
        return t;
    }
    let new = match m.types.get(ty) {
        Type::Array { elem, len, stride }
            if let Some(matrix) = as_matrix(m.types.get(elem), len, stride) =>
        {
            m.types.add(matrix)
        }
        Type::Array { elem, len, stride } => {
            let elem = convert(m, names, types, rules, elem);
            let align = alignment(m, rules, elem);
            let fields = (0..len).map(|k| Field {
                offset: Some(k * stride),
                ..Field::new(names.add(&text!("e{k}")), elem)
            });
            let fields: List<Field> = fields.collect();
            let s = m.structs.push(StructDef {
                name: names.add("Elements"),
                fields,
                memory: Some(Memory {
                    rules,
                    size: len * stride,
                    align,
                    differs: false,
                }),
                outside: None,
                keeps: false,
                declared: None,
                note: None,
                span: Span::NONE,
            });
            m.types.add(Type::Struct(s))
        }
        Type::Struct(s) if elements(m, ty) > 0 => {
            let mut def = m.structs[s].clone();
            for f in def.fields.iter_mut() {
                f.ty = convert(m, names, types, rules, f.ty);
            }
            let s = m.structs.push(def);
            m.types.add(Type::Struct(s))
        }
        _ => ty,
    };
    types.insert(ty, new);
    new
}

fn alignment(m: &Module<Mono>, rules: Rules, ty: TypeId) -> u32 {
    match m.types.get(ty) {
        Type::Struct(s) => m.structs[s].memory.map_or(1, |m| m.align),
        Type::Matrix { scalar, cols, .. } => natural(Type::Vector(scalar, cols)).map_or(1, |n| n.1),
        t => natural(t).map_or(1, |(size, whole)| match rules {
            Rules::Scalar => size,
            _ => whole,
        }),
    }
}

/// Where something in a block is.
#[derive(Clone)]
enum Place {
    /// An address, and the type of what is there.
    At(Val, TypeId),
    /// One of several places. The index says which.
    Among(Val, List<Place>),
}

struct Reader<'a, 'b> {
    t: &'a mut Tables<'b>,
    /// What is in each changed block.
    contents: &'a Map<GlobalId, TypeId>,
    /// The values that stand for a changed block.
    handles: Map<ValueId, GlobalId>,
    /// The addresses in changed blocks, by their old values.
    places: Map<ValueId, Place>,
    diags: &'a mut Diags,
}

type C<'x, 'y> = &'x mut Copier<'y, Mono, Mono>;

impl Reader<'_, '_> {
    fn block(&self, v: Val) -> Option<GlobalId> {
        let Some(v) = v.as_value() else {
            return match self.t.consts.get(v.as_const()?) {
                Const::Global(g) => Some(*g),
                _ => None,
            };
        };
        self.handles.get(&v).copied()
    }
    fn step(&mut self, c: C, op: Op, data: u32, args: &[Val], to: TypeId) -> Place {
        let space = Space::Uniform;
        let ty = self.t.types.add(Type::Ptr { to, space });
        Place::At(c.out.val(op, data, args, ty), to)
    }
    fn field(&mut self, c: C, p: &Place, k: u32) -> Place {
        match p {
            Place::At(at, ty) => {
                let Type::Struct(s) = self.t.types.get(*ty) else {
                    return p.clone();
                };
                let to = self.t.structs[s].fields[k as usize].ty;
                self.step(c, Op::FieldPtr, k, &[*at], to)
            }
            Place::Among(index, places) => {
                let places = places.iter().map(|p| self.field(c, p, k)).collect();
                Place::Among(*index, places)
            }
        }
    }
    fn element(&mut self, c: C, p: &Place, index: Val) -> Place {
        let (at, ty) = match p {
            Place::At(at, ty) => (*at, *ty),
            Place::Among(i, places) => {
                let places = places.iter().map(|p| self.element(c, p, index)).collect();
                return Place::Among(*i, places);
            }
        };
        let scalar = match self.t.types.get(ty) {
            Type::Struct(s) => {
                let len = self.t.structs[s].fields.len() as u32;
                let number = index.as_const().and_then(|k| fold::numbers(self.t, k));
                return match number.map(|n| n.bits()[0]) {
                    // An index behind the end reads something else of the buffer in WGSL.
                    Some(k) => self.field(c, p, k.min(len as u64 - 1) as u32),
                    None => {
                        let places = (0..len).map(|k| self.field(c, p, k)).collect();
                        Place::Among(index, places)
                    }
                };
            }
            Type::Matrix { scalar, cols, .. } => self.t.types.vector(scalar, cols as u32),
            t => self.t.types.scalar(t.scalar().unwrap_or(Scalar::F32)),
        };
        self.step(c, Op::ElemPtr, 0, &[at, index], scalar)
    }
    fn load(&mut self, c: C, data: u32, p: &Place, ty: TypeId) -> Val {
        match p {
            Place::At(at, _) => c.out.val(Op::Load, data, &[*at], ty),
            Place::Among(index, places) => {
                let all: List<Val> = places.iter().map(|p| self.load(c, data, p, ty)).collect();
                let array = self.t.types.array(ty, all.len() as u32);
                let array = c.out.val(Op::Make, 0, &all, array);
                c.out.val(Op::Elem, 0, &[array, *index], ty)
            }
        }
    }
}

impl Edit<Mono, Mono> for Reader<'_, '_> {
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
        let args = c.src.args(id);
        let Some(&first) = args.first() else {
            return false;
        };
        if let Some(g) = self.block(first)
            && let Some(&content) = self.contents.get(&g)
        {
            let result = c.src.result(id).expect("a block is only read");
            match i.op {
                Op::Load => {
                    let ty = self.t.globals[g].ty;
                    let v = c.out.val(Op::Load, i.data, &[first], ty);
                    self.handles.insert(result, g);
                    c.map(result, v);
                }
                _ => {
                    let at = c.val(first, self);
                    let place = self.step(c, i.op, i.data, &[at], content);
                    self.places.insert(result, place);
                }
            }
            return true;
        }
        let place = |v: Val| v.as_value().and_then(|v| self.places.get(&v)).cloned();
        let Some(p) = place(first) else {
            return false;
        };
        let result = c.src.result(id).expect("push constants are only read");
        match i.op {
            Op::FieldPtr => {
                let new = self.field(c, &p, i.data);
                self.places.insert(result, new);
            }
            Op::ElemPtr => {
                let index = c.val(args[1], self);
                let new = self.element(c, &p, index);
                self.places.insert(result, new);
            }
            Op::Load => {
                let v = self.load(c, i.data, &p, c.src.values[result]);
                c.map(result, v);
            }
            _ => {
                let what = text!(
                    "'{}' with an address in push constants for WGSL",
                    i.op.name()
                );
                let span = Span::at(i.loc, 1);
                self.diags.push(Diag::unsupported(
                    span,
                    what,
                    "copy the value to a variable first",
                ));
                let ty = c.src.values[result];
                c.map(result, Val::constant(self.t.consts.add(Const::Undef(ty))));
            }
        }
        true
    }
}
