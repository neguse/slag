//! Reads resources out of the memory of Metal.
//!
//! The elements of a buffer can hold textures, samplers and other buffers there. The host writes a number of 64 bits for each of them.
//! This pass makes them such numbers in memory, so that all that follows sees only data in buffers.
//! What is loaded becomes a resource again where it is loaded.

use crate::facts::{Facts, Tables, has_resource, split};
use crate::pairs;
use slag_base::{Diag, Diags, List, Map, Span, text};
use slag_ir::*;

/// Arrays of resources with more elements can only be read element by element.
const MOST: u32 = 64;

/// Changes the types of all buffers and pointers whose memory has resources in it, and every load from there.
pub fn read_from_memory(m: &mut Module<Mono>, order: &[FuncId], diags: &mut Diags) {
    let mut stored = Stored::default();
    let mut new = List::new();
    let all: List<(TypeId, Type)> = m.types.iter().collect();
    for (id, t) in all {
        let (inside, changed): (_, fn(Type, TypeId) -> Type) = match t {
            Type::StructuredBuffer { elem, .. } => (elem, |t, new| match t {
                Type::StructuredBuffer {
                    access,
                    rules,
                    single,
                    ..
                } => Type::StructuredBuffer {
                    elem: new,
                    access,
                    rules,
                    single,
                },
                t => t,
            }),
            Type::Ptr { to, space } if is_memory(space) => (to, |t, to| match t {
                Type::Ptr { space, .. } => Type::Ptr { to, space },
                t => t,
            }),
            _ => continue,
        };
        if has_resource(&m.types, &m.structs, inside) {
            new.push((id, changed(t, stored.of(m, inside))));
        }
    }
    let loads_bytes = |f: &Func<Mono>| {
        let all = f.body.insts.iter();
        let mut raw = all.filter(|(_, i)| i.op == Op::ByteLoad);
        raw.any(|(_, i)| has_resource(&m.types, &m.structs, f.body.values[i.results.at(0)]))
    };
    if new.is_empty() && !m.funcs.iter().any(|(_, f)| loads_bytes(f)) {
        return;
    }
    // What the bytes of a raw buffer mean is known only at the instruction.
    let mut raw = List::new();
    for (_, f) in m.funcs.iter() {
        let loads = f.body.insts.iter().filter(|(_, i)| i.op == Op::ByteLoad);
        raw.extend(loads.map(|(_, i)| f.body.values[i.results.at(0)]));
    }
    for t in raw {
        stored.of(m, t);
    }
    m.types.replace(&new);
    let (mut t, funcs) = split(m);
    // Nobody calls the other functions any more, so it does not matter what they do. Only their types have to fit.
    let mut dropped = Diags::new();
    for (id, f) in funcs.iter_mut() {
        let mut edit = Read {
            t: &mut t,
            stored: &stored,
            diags: match order.contains(&id) {
                true => &mut *diags,
                false => &mut dropped,
            },
        };
        f.body = Copier::run(&f.body, &mut edit);
    }
}

/// What helps when a raw buffer should hold a resource.
const HANDLE: &str = "use a handle, such as 'Texture2D.Handle', for what the buffer holds";

/// Refuses resources that the shader would find by a number, where the target has nothing that does it, and all else without bytes in raw buffers.
///
/// Raw buffers can hold such a number only on Metal, where the host has written it.
/// Every other buffer that holds a resource has been refused with its layout, but what the bytes of a raw buffer mean is known only at the instruction.
pub fn refuse(m: &Module<Mono>, order: &[FuncId], lang: Lang, diags: &mut Diags) {
    let holds = |t: TypeId| has_resource(&m.types, &m.structs, t);
    for &f in order {
        let b = &m.funcs[f].body;
        // The data beside a resource can be loaded everywhere.
        let takes_only_data = |i: Inst| i.op == Op::Field && !holds(b.values[i.results.at(0)]);
        let needs_resource = |v: Val| {
            let mut uses = b
                .order
                .as_slice()
                .iter()
                .filter(|&&u| b.args(u).contains(&v));
            uses.any(|&u| !takes_only_data(b.insts[u]))
        };
        for &id in b.order.as_slice() {
            let i = b.insts[id];
            let absent = |what: &str| Diag::absent(Span::at(i.loc, 1), lang.device(), what);
            diags.push(match i.op {
                Op::ResourceAt => {
                    if lang.has_resource_at(m.types.get(b.values[i.results.at(0)])) {
                        continue;
                    }
                    absent("way to find a resource by its address or by a number of the device")
                        .help("bind it as a parameter of the shader")
                }
                Op::ByteLoad if lang != Lang::Metal => {
                    let v = i.results.at(0);
                    if !holds(b.values[v]) || !needs_resource(Val::value(v)) {
                        continue;
                    }
                    absent("way to load a resource from a byte address buffer").help(HANDLE)
                }
                Op::ByteStore => {
                    let Some(what) = without_bytes(m, b, b.args(id)[2], lang) else {
                        continue;
                    };
                    let help = match what {
                        "a resource" => HANDLE,
                        _ => "write numbers from which the reader can make it again",
                    };
                    absent(&text!("way to write {what} into a byte address buffer")).help(help)
                }
                _ => continue,
            });
        }
    }
}

/// What a value is, or what it holds, that has no bytes.
fn without_bytes(m: &Module<Mono>, b: &Body<Mono>, v: Val, lang: Lang) -> Option<&'static str> {
    // The address of a variable is a number on Metal.
    let of = |t: Type| match t {
        Type::Ptr { .. } if lang == Lang::Metal => None,
        t => t.without_bytes(),
    };
    let ty = match v.operand::<ConstId>() {
        Operand::Value(v) => b.values[v],
        Operand::Const(c) => match *m.consts.get(c) {
            Const::Scalar(..) => return None,
            Const::String(_) => return of(Type::String),
            Const::Global(g) => {
                let g = &m.globals[g];
                return of(Type::Ptr {
                    to: g.ty,
                    space: g.space,
                });
            }
            Const::Zero(t) | Const::Undef(t) | Const::Composite(t, _) => t,
            Const::Calc { ty, .. } => ty,
        },
    };
    find_in(&m.types, &m.structs, ty, of)
}

/// Whether the host writes numbers there.
fn is_memory(space: Space) -> bool {
    space.is_device() || space == Space::Storage
}

/// The types that stand in memory for those with resources.
#[derive(Default)]
struct Stored(Map<TypeId, TypeId>);

impl Stored {
    fn of(&mut self, m: &mut Module<Mono>, ty: TypeId) -> TypeId {
        if !has_resource(&m.types, &m.structs, ty) {
            return ty;
        }
        if let Some(&t) = self.0.get(&ty) {
            return t;
        }
        let new = match m.types.get(ty) {
            // The texture and its sampler follow each other.
            Type::Struct(_) if pairs::is_pair(&m.types, &m.structs, ty) => {
                m.types.vector(Scalar::U64, 2)
            }
            Type::Struct(s) => {
                let mut def = m.structs[s].clone();
                for f in def.fields.iter_mut() {
                    f.ty = self.of(m, f.ty);
                }
                let s = m.structs.push(def);
                m.types.add(Type::Struct(s))
            }
            Type::Array { elem, len, stride } => {
                let elem = self.of(m, elem);
                m.types.add(Type::Array { elem, len, stride })
            }
            Type::LateArray { elem, len, stride } => {
                let elem = self.of(m, elem);
                m.types.add(Type::LateArray { elem, len, stride })
            }
            Type::RuntimeArray { elem, stride } => {
                let elem = self.of(m, elem);
                m.types.add(Type::RuntimeArray { elem, stride })
            }
            // This is what the instruction takes that makes one from a number.
            Type::AccelerationStructure => m.types.vector(Scalar::U32, 2),
            _ => m.types.scalar(Scalar::U64),
        };
        self.0.insert(ty, new);
        new
    }
}

struct Read<'a, 'b> {
    t: &'a mut Tables<'b>,
    stored: &'a Stored,
    diags: &'a mut Diags,
}

impl Read<'_, '_> {
    /// Makes a value of the source from what is in memory for it.
    fn value(&mut self, c: &mut Copier<'_, Mono, Mono>, v: Val, ty: TypeId) -> Option<Val> {
        let from = Facts::<Mono>::ty_of(self.t, &c.out, v);
        if from == ty {
            return Some(v);
        }
        let parts: List<TypeId> = match self.t.types.get(ty) {
            Type::Struct(s) => self.t.structs[s].fields.iter().map(|f| f.ty).collect(),
            Type::Array { elem, len, .. } if len <= MOST => (0..len).map(|_| elem).collect(),
            Type::Array { .. } | Type::LateArray { .. } | Type::RuntimeArray { .. } => return None,
            _ => return Some(c.out.val(Op::ResourceAt, 0, &[v], ty)),
        };
        let is_pair = pairs::is_pair(self.t.types, self.t.structs, ty);
        let mut args = List::new();
        for (k, &ty) in parts.iter().enumerate() {
            let k = k as u32;
            let part = match self.t.types.get(from) {
                Type::Struct(s) => {
                    let of = self.t.structs[s].fields[k as usize].ty;
                    c.out.val(Op::Field, k, &[v], of)
                }
                Type::Array { elem, .. } => {
                    let k = Facts::<Mono>::uint(self.t, k);
                    c.out.val(Op::Elem, 0, &[v, k], elem)
                }
                _ if is_pair => {
                    // Both kinds of samplers stand for the one that the host has written.
                    let k = Facts::<Mono>::uint(self.t, k.min(1));
                    let number = self.t.types.scalar(Scalar::U64);
                    c.out.val(Op::Elem, 0, &[v, k], number)
                }
                _ => return None,
            };
            args.push(self.value(c, part, ty)?);
        }
        Some(c.out.val(Op::Make, 0, &args, ty))
    }
    fn refuse(&mut self, loc: slag_base::Loc, what: &str, help: &str) {
        let d = Diag::unsupported(Span::at(loc, 1), what, help);
        self.diags.push(d);
    }
}

impl Edit<Mono, Mono> for Read<'_, '_> {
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
        match i.op {
            Op::Load | Op::ByteLoad | Op::BufConsume => {
                let ty = c.src.values[i.results.at(0)];
                let Some(&there) = self.stored.0.get(&ty) else {
                    return false;
                };
                let args = c.vals(args, self);
                let from = Facts::<Mono>::ty_of(self.t, &c.out, args[0]);
                // Resources that are bound one by one are not in memory.
                if i.op == Op::Load
                    && !matches!(self.t.types.get(from), Type::Ptr { space, .. } if is_memory(space))
                {
                    return false;
                }
                let new = c.out.emit(i.op, i.data, &args, &[there]);
                c.out.set_flags(new, i.flags);
                let v = c.out.result(new, 0);
                let v = self.value(c, v, ty).unwrap_or_else(|| {
                    let what = "loading a long array of resources from a buffer on Metal";
                    self.refuse(i.loc, what, "load each element where it is used");
                    Facts::<Mono>::undef(self.t, ty)
                });
                c.map(i.results.at(0), v);
                true
            }
            Op::Store | Op::BufAppend => {
                let mut type_of = |v: Val| match v.as_value() {
                    Some(v) => c.src.values[v],
                    None => Facts::<Mono>::const_ty(self.t, v),
                };
                let (to, ty) = (type_of(args[0]), type_of(args[args.len() - 1]));
                let is_there = match self.t.types.get(to) {
                    Type::Ptr { space, .. } => is_memory(space),
                    _ => i.op != Op::Store,
                };
                if is_there && has_resource(self.t.types, self.t.structs, ty) {
                    let what = "writing a resource into a buffer on Metal";
                    self.refuse(i.loc, what, "let the host write it");
                    return true;
                }
                false
            }
            _ => false,
        }
    }
}
