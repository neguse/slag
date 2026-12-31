//! Blocks of parameters whose whole content is a resource, or on Metal an array of structs that contain some.
//!
//! What tells a resource from the block around it is the field that it is in, and here is none.
//! Metal has a struct for each block with resources, whose fields are what is in the block.
//! So the content gets a struct around it before layout, as in the output of upstream.
//! Nothing changes its place by that, and the description of the parameters can forget it again.

use crate::facts::{Facts, split};
use slag_base::{List, Name, Span};
use slag_ir::*;

/// Puts structs around such contents. Gives the type of each struct and of what is in it.
pub fn wrap(m: &mut Module<Mono>, lang: Lang) -> List<(TypeId, TypeId)> {
    let mut made: List<(TypeId, TypeId)> = List::new();
    let mut new = List::new();
    let all: List<(TypeId, Type)> = m.types.iter().collect();
    for (id, t) in all {
        let (Type::ConstantBuffer { elem, .. } | Type::ParameterBlock { elem, .. }) = t else {
            continue;
        };
        let is_struct = matches!(m.types.get(elem), Type::Struct(_));
        let needs_struct = lang == Lang::Metal && !is_struct && m.has_resource(elem);
        if !needs_struct && !is_resource(&m.types, elem) {
            continue;
        }
        let known = made.iter().find(|(_, content)| *content == elem);
        let around = match known {
            Some(&(around, _)) => around,
            None => {
                let s = m.structs.push(StructDef {
                    name: Name::NONE,
                    fields: List::from([Field::new(Name::NONE, elem)]),
                    memory: None,
                    outside: None,
                    keeps: false,
                    declared: None,
                    note: None,
                    span: Span::NONE,
                });
                let around = m.types.add(Type::Struct(s));
                made.push((around, elem));
                around
            }
        };
        new.push((
            id,
            match t {
                Type::ParameterBlock { rules, .. } => Type::ParameterBlock {
                    elem: around,
                    rules,
                },
                Type::ConstantBuffer { rules, .. } => Type::ConstantBuffer {
                    elem: around,
                    rules,
                },
                t => t,
            },
        ));
    }
    if new.is_empty() {
        return made;
    }
    m.types.replace(&new);
    let (mut t, funcs) = split(m);
    for (_, f) in funcs.iter_mut() {
        f.body = Copier::run(&f.body, &mut Enter { t: &mut t });
    }
    made
}

/// Whether a type is a resource or an array of them, so that no field says where one is.
pub(crate) fn is_resource(types: &Types, mut ty: TypeId) -> bool {
    loop {
        match types.get(ty) {
            Type::Array { elem, .. }
            | Type::LateArray { elem, .. }
            | Type::RuntimeArray { elem, .. } => ty = elem,
            t => return t.is_resource(),
        }
    }
}

/// Goes from the address of a block on to that of its only field.
struct Enter<'a, 'b> {
    t: &'a mut crate::Tables<'b>,
}

impl Edit<Mono, Mono> for Enter<'_, '_> {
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
        if i.op != Op::ConstPtr {
            return false;
        }
        let args = c.vals(c.src.args(id), self);
        let block = Facts::<Mono>::ty_of(self.t, &c.out, args[0]);
        let v = i.results.at(0);
        let inside = c.src.values[v];
        let (
            Type::ConstantBuffer { elem, .. } | Type::ParameterBlock { elem, .. },
            Type::Ptr { to, space },
        ) = (self.t.types.get(block), self.t.types.get(inside))
        else {
            return false;
        };
        if elem == to {
            return false;
        }
        let around = self.t.types.ptr(elem, space);
        let around = c.out.val(Op::ConstPtr, i.data, &args, around);
        let field = c.out.val(Op::FieldPtr, 0, &[around], inside);
        c.map(v, field);
        true
    }
}
