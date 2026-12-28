//! Storage blocks of GLSL for targets that have only lists of elements.
//!
//! A block becomes a structured buffer with one element.
//! If it has nothing but an array whose length only the host knows, the elements of the array become those of the buffer.
//! This comes before layout, which places the elements like those of any other buffer, as upstream does.

use crate::facts::{Facts, split};
use slag_base::{Diag, Diags, List, Map, Span, Table, list, text};
use slag_ir::*;

/// What becomes of a type of storage blocks.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Shape {
    /// A list with one element, which is the content.
    One,
    /// A list with the elements of the only member.
    Members,
    /// Members before an array without a length, which no list can have.
    Mixed,
}

/// Replaces storage blocks, unless the target has them.
pub fn replace(m: &mut Module<Mono>, lang: Lang, diags: &mut Diags) {
    if matches!(lang, Lang::Glsl | Lang::Spirv | Lang::Interp) {
        return;
    }
    let mut shapes: Map<TypeId, Shape> = Map::new();
    let mut lists: Map<TypeId, Type> = Map::new();
    for (id, t) in m.types.iter() {
        let Type::StructuredBuffer {
            elem,
            access,
            rules,
            single: true,
        } = t
        else {
            continue;
        };
        let (shape, elem) = shape_of(m, elem);
        shapes.insert(id, shape);
        // As in upstream, only WGSL takes notice of `readonly`. In HLSL the kind of the buffer decides where the host binds it.
        let access = match (lang, access) {
            (Lang::Wgsl, Access::Read) => Access::Read,
            _ => Access::ReadWrite,
        };
        let list = Type::StructuredBuffer {
            elem,
            access,
            rules,
            single: false,
        };
        lists.insert(id, list);
    }
    if lists.is_empty() {
        return;
    }
    // Two blocks may become the same list, or one that the program has already, so their uses get other numbers.
    let types = new_types(&mut m.types, &lists);
    for (_, s) in m.structs.iter_mut() {
        for f in &mut s.fields {
            f.ty = types[f.ty];
        }
    }
    for (_, g) in m.globals.iter_mut() {
        g.ty = types[g.ty];
    }
    let (mut t, funcs) = split(m);
    let mut mixed: List<Span> = List::new();
    for (_, f) in funcs.iter_mut() {
        f.result = types[f.result];
        let mut edit = Lists {
            t: &mut t,
            types: &types,
            shapes: &shapes,
            members: Map::new(),
            mixed: &mut mixed,
        };
        f.body = Copier::run(&f.body, &mut edit);
    }
    if let Some(&at) = mixed.first() {
        let what = text!(
            "{} has only lists of equal elements, and here an array without a length comes after other members",
            lang.title()
        );
        diags.push(
            Diag::error(58002, at, what)
                .help("put the array into a block of its own, or give it a length"),
        );
    }
}

fn shape_of(m: &Module<Mono>, content: TypeId) -> (Shape, TypeId) {
    if let Type::Struct(s) = m.types.get(content) {
        let fields = &m.structs[s].fields;
        if let Some(f) = fields.last()
            && let Type::RuntimeArray { elem, .. } = m.types.get(f.ty)
        {
            return match fields.len() {
                1 => (Shape::Members, elem),
                _ => (Shape::Mixed, content),
            };
        }
    }
    (Shape::One, content)
}

/// For each type the one that has lists in place of blocks.
fn new_types(types: &mut Types, lists: &Map<TypeId, Type>) -> Table<TypeId, TypeId> {
    let mut new: Table<TypeId, Option<TypeId>> = Table::new();
    new.resize(types.len(), None);
    let mut out = Table::new();
    for id in new.ids().collect::<List<TypeId>>() {
        // From the outside in until something is known, and back.
        let mut open = list![id];
        while let Some(&id) = open.last() {
            let mut t = lists.get(&id).copied().unwrap_or(types.get(id));
            if let Some(inner) = t.inner_mut() {
                match new.get(*inner) {
                    Some(None) => {
                        open.push(*inner);
                        continue;
                    }
                    Some(Some(known)) => *inner = *known,
                    None => {}
                }
            }
            new[id] = Some(types.add(t));
            open.pop();
        }
        out.push(new[id].unwrap_or(id));
    }
    out
}

struct Lists<'a, 'b> {
    t: &'a mut crate::Tables<'b>,
    types: &'a Table<TypeId, TypeId>,
    shapes: &'a Map<TypeId, Shape>,
    /// The new buffer behind an old address of the only member, or of the content around it.
    members: Map<ValueId, Val>,
    mixed: &'a mut List<Span>,
}

impl Lists<'_, '_> {
    /// What becomes of the block that is an operand of the old body.
    fn shape_of(&mut self, src: &Body<Mono>, block: Val) -> Option<Shape> {
        let ty = match block.as_value() {
            Some(v) => src.values[v],
            None => Facts::<Mono>::const_ty(self.t, block),
        };
        self.shapes.get(&ty).copied()
    }
}

impl Edit<Mono, Mono> for Lists<'_, '_> {
    fn ty(&mut self, ty: TypeId) -> TypeId {
        // The instructions of this pass have the new types already.
        self.types.get(ty).copied().unwrap_or(ty)
    }
    fn constant(&mut self, c: ConstId) -> Val {
        // Nothing else says what a buffer is before the program runs.
        let new = match *self.t.consts.get(c) {
            Const::Undef(t) => Const::Undef(self.ty(t)),
            Const::Zero(t) => Const::Zero(self.ty(t)),
            _ => return Val::constant(c),
        };
        Val::constant(self.t.consts.add(new))
    }
    fn callee(&mut self, f: FuncId) -> FuncId {
        f
    }
    fn inst(&mut self, c: &mut Copier<'_, Mono, Mono>, id: InstId) -> bool {
        let i = c.src.insts[id];
        let args = c.src.args(id);
        let behind = |s: &Self| s.members.get(&args.first()?.as_value()?).copied();
        match i.op {
            Op::ConstPtr => {
                let buffer = c.val(args[0], self);
                let Some(shape) = self.shape_of(c.src, args[0]) else {
                    return false;
                };
                let result = i.results.at(0);
                match shape {
                    Shape::One => {
                        let first = Facts::<Mono>::uint(self.t, 0);
                        let new = c.out.val(
                            Op::BufPtr,
                            0,
                            &[buffer, first],
                            self.ty(c.src.values[result]),
                        );
                        c.map(result, new);
                    }
                    Shape::Members => _ = self.members.insert(result, buffer),
                    Shape::Mixed => {
                        self.mixed.push(Span::at(i.loc, 1));
                        let ty = self.ty(c.src.values[result]);
                        let none = Facts::<Mono>::undef(self.t, ty);
                        c.map(result, none);
                    }
                }
                true
            }
            // The buffer is as long as the array was, and what has no list is reported at its other uses or here.
            Op::BufLen => {
                if self.shape_of(c.src, args[0]) == Some(Shape::Mixed) {
                    self.mixed.push(Span::at(i.loc, 1));
                }
                false
            }
            Op::FieldPtr => match behind(self) {
                Some(buffer) => {
                    self.members.insert(i.results.at(0), buffer);
                    true
                }
                None => false,
            },
            Op::ElemPtr => match behind(self) {
                Some(buffer) => {
                    let result = i.results.at(0);
                    let index = c.val(args[1], self);
                    let new = c.out.val(
                        Op::BufPtr,
                        0,
                        &[buffer, index],
                        self.ty(c.src.values[result]),
                    );
                    c.map(result, new);
                    true
                }
                None => false,
            },
            _ => false,
        }
    }
}
