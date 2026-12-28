//! Indexes that are known and lead outside of what they choose from.
//!
//! The checker and the expansion have reported those that the source gives as constants.
//! Others are known only after variables, calls and loops are gone.
//! No validator accepts them, and what a device does with them differs from one to the next.
//! The numbers of vertices and primitives that a mesh shader gives are such a case too.

use crate::facts::{Facts, Tables, split};
use slag_base::{Code, Diag, Diags, List, Loc, Map, Set, Severity, Span, Text, text};
use slag_ir::*;

const OUTSIDE: u32 = 30029;
const TOO_MANY: Code = Code::own(805);

/// What an index chooses from.
struct Choice {
    /// What it is called, and what its parts are called.
    whole: &'static str,
    part: &'static str,
    /// How many parts there are. Nobody knows it for a buffer.
    len: Option<u32>,
    /// Whether it is a list that a mesh shader gives.
    is_given: bool,
}

impl Choice {
    /// Whether upstream refuses an index outside of it too. It writes everything else without a word.
    fn is_refused(&self) -> bool {
        self.len.is_some() && !self.is_given
    }
}

/// Reports the indexes that are wrong whatever the callers of a function give.
///
/// The bodies have to be clean, so that what never runs is gone.
pub fn report(m: &mut Module<Mono>, order: &[FuncId], diags: &mut Diags) {
    let (mut t, funcs) = split(m);
    let mut seen = Set::new();
    for &f in order {
        let b = &funcs[f].body;
        for &id in b.order.as_slice() {
            let Some((index, choice)) = outside(&mut t, b, id) else {
                continue;
            };
            // The others get a warning later.
            let at = b.insts[id].loc;
            if choice.is_refused() && seen.insert(at) {
                diags.push(Diag::error(OUTSIDE, Span::at(at, 1), said(index, &choice)));
            }
        }
    }
}

/// Leaves out what the other wrong indexes read and write, and warns about them. Gives whether there were any.
///
/// Only some call or some device is at fault here, and the code may never run with it.
pub fn leave_out(m: &mut Module<Mono>, order: &[FuncId], diags: &mut Diags) -> bool {
    let meshes = m.entries.iter().filter(|(_, e)| e.stage == Stage::Mesh);
    let rooms: Map<FuncId, [u32; 2]> = meshes
        .map(|(_, e)| (e.func, [e.setup.vertices, e.setup.primitives]))
        .collect();
    let (mut t, funcs) = split(m);
    let mut seen = Set::new();
    let mut any = false;
    for &f in order {
        let b = &funcs[f].body;
        let room = rooms.get(&f).copied().unwrap_or([u32::MAX; 2]);
        let mut wrong = Set::new();
        for &id in b.order.as_slice() {
            let at = b.insts[id].loc;
            let mut found = List::new();
            if let Some((index, choice)) = outside(&mut t, b, id) {
                found.push(warning(at, index, &choice));
            }
            if b.insts[id].op == Op::MeshCounts {
                let given = b.args(id).iter().zip(room).zip(["vertices", "primitives"]);
                for ((&n, room), what) in given {
                    let n = Facts::<Mono>::number(&t, n).filter(|&n| n > room as u64);
                    found.extend(n.map(|n| too_many(at, what, n, room)));
                }
            }
            if found.is_empty() {
                continue;
            }
            wrong.insert(id);
            if seen.insert(at) {
                for d in found {
                    diags.push(d);
                }
            }
        }
        if wrong.is_empty() {
            continue;
        }
        any = true;
        let mut edit = Leave {
            t: &mut t,
            room,
            wrong,
            nowhere: Set::new(),
        };
        let new = Copier::run(b, &mut edit);
        funcs[f].body = new;
    }
    any
}

/// Takes the only element of an array, a vector or a matrix for every index that is not known. Gives whether there were any.
///
/// Every other index is wrong, and the whole would stay in memory for one that no device can follow.
/// This has to come after the warnings, which need to know the index.
/// Arrays in buffers stay as they are, because old programs give one element to an array that goes on behind it.
pub fn name_only_elements(m: &mut Module<Mono>, order: &[FuncId]) -> bool {
    let (mut t, funcs) = split(m);
    let mut any = false;
    for &f in order {
        let b = &mut funcs[f].body;
        for &id in b.order.as_slice() {
            let i = &b.insts[id];
            if !matches!(i.op, Op::Elem | Op::WithElem | Op::ElemPtr) {
                continue;
            }
            let args = b.args.slice_mut(i.args);
            let ty = match args[0].as_value() {
                Some(v) => b.values[v],
                None => Facts::<Mono>::const_ty(&mut t, args[0]),
            };
            let ty = match t.types.get(ty) {
                Type::Ptr {
                    to,
                    space: Space::Local | Space::Private,
                } => to,
                _ => ty,
            };
            let is_only = matches!(
                t.types.get(ty),
                Type::Array { len: 1, .. } | Type::Vector(_, 1) | Type::Matrix { rows: 1, .. }
            );
            if is_only && Facts::<Mono>::number(&t, args[1]).is_none() {
                args[1] = Facts::<Mono>::uint(&mut t, 0);
                any = true;
            }
        }
    }
    any
}

fn said(index: u64, c: &Choice) -> Text {
    let Choice { whole, part, .. } = c;
    let index = index as i64;
    match c.len {
        None => text!("index {index} is outside of this {whole}"),
        Some(1) => text!("index {index} is outside of this {whole}, which has 1 {part}"),
        Some(n) => text!("index {index} is outside of this {whole}, which has {n} {part}s"),
    }
}

fn warning(at: Loc, index: u64, c: &Choice) -> Diag {
    let help = match c.len {
        None => text!("the first {} has the index 0", c.part),
        Some(1) => text!("the only {} has the index 0", c.part),
        Some(n) => text!("the indexes go from 0 to {}", n - 1),
    };
    let here = match c.is_refused() {
        true => {
            "a call leads to this index. What is read here is not defined, and what is written is lost"
        }
        false if c.is_given => "what is written here is lost",
        false => "what is read here is not defined, and what is written is lost",
    };
    Diag::warning(OUTSIDE, Span::at(at, 1), said(index, c))
        .here(here)
        .help(help)
}

/// Vulkan refuses such a shader when both numbers are known, and other devices do whatever they like.
fn too_many(at: Loc, what: &str, n: u64, room: u32) -> Diag {
    let text = text!("this mesh shader gives {n} {what}, but has room for {room}");
    Diag::new(Severity::Warning, TOO_MANY, Span::at(at, 1), text)
        .here("what does not fit is lost")
        .help(text!("make the list of {what} longer, or give fewer"))
}

/// The index of an instruction and what it chooses from, when it is known that there is no such part.
fn outside(t: &mut Tables<'_>, b: &Body<Mono>, id: InstId) -> Option<(u64, Choice)> {
    let i = &b.insts[id];
    if !matches!(
        i.op,
        Op::Elem | Op::WithElem | Op::ElemPtr | Op::BufPtr | Op::OutletPtr | Op::OutletSet
    ) {
        return None;
    }
    let args = b.args(id);
    let index = Facts::<Mono>::number(t, args[1])?;
    let ty = match args[0].as_value() {
        Some(v) => b.values[v],
        None => Facts::<Mono>::const_ty(t, args[0]),
    };
    let (ty, is_given) = match t.types.get(ty) {
        // Where the lists are global variables, only a mesh shader chooses a part of an output.
        Type::Ptr { to, space } => (to, space == Space::Output),
        Type::Outlet { of, .. } => (of, true),
        _ => (ty, false),
    };
    let (whole, part, len) = match t.types.get(ty) {
        Type::Array { len, .. } if is_given => ("list", "element", Some(len)),
        Type::Array { len, .. } => ("array", "element", Some(len)),
        Type::Vector(_, n) => ("vector", "component", Some(n as u32)),
        Type::Matrix { rows, .. } => ("matrix", "row", Some(rows as u32)),
        Type::CoopVec { len, .. } => ("vector", "component", Some(len)),
        Type::RuntimeArray { .. } | Type::LateArray { .. } => ("array", "element", None),
        Type::StructuredBuffer { .. } => ("buffer", "element", None),
        _ => return None,
    };
    let choice = Choice {
        whole,
        part,
        len,
        is_given,
    };
    let is_outside = match len {
        // The expansion has taken care of arrays without elements.
        Some(len) => len > 0 && index >= len as u64,
        // No device has a buffer for a negative index, or for one that was negative before it became a `uint`.
        None => (index as i64) < 0 || index == u32::MAX as u64,
    };
    is_outside.then_some((index, choice))
}

struct Leave<'a, 'b> {
    t: &'a mut Tables<'b>,
    /// How many vertices and primitives there can be.
    room: [u32; 2],
    /// The instructions whose index or number is wrong.
    wrong: Set<InstId>,
    /// The addresses that come from them.
    nowhere: Set<ValueId>,
}

type C<'a, 'b> = &'a mut Copier<'b, Mono, Mono>;

impl Edit<Mono, Mono> for Leave<'_, '_> {
    fn ty(&mut self, ty: TypeId) -> TypeId {
        ty
    }
    fn constant(&mut self, c: ConstId) -> Val {
        Val::constant(c)
    }
    fn callee(&mut self, f: FuncId) -> FuncId {
        f
    }
    fn inst(&mut self, c: C<'_, '_>, id: InstId) -> bool {
        let i = c.src.insts[id];
        let first = c.src.args(id).first().copied();
        let is_wrong = self.wrong.contains(&id);
        let leads_nowhere = first
            .and_then(|a| a.as_value())
            .is_some_and(|v| self.nowhere.contains(&v));
        if !is_wrong && !leads_nowhere {
            return false;
        }
        let result = i.results.first();
        match i.op {
            Op::WithElem => {
                let same = c.val(c.src.args(id)[0], self);
                c.map(result.expect("a new value"), same);
            }
            Op::MeshCounts => {
                let mut args: List<Val> = c.vals(c.src.args(id), self);
                for (n, room) in args.iter_mut().zip(self.room) {
                    if Facts::<Mono>::number(self.t, *n).is_some_and(|n| n > room as u64) {
                        *n = Facts::<Mono>::uint(self.t, room);
                    }
                }
                c.out.emit(i.op, i.data, &args, &[]);
            }
            Op::ElemPtr | Op::BufPtr | Op::OutletPtr if is_wrong => {
                let v = result.expect("an address");
                let ty = c.src.values[v];
                let new = match self.t.types.get(ty) {
                    // Nobody else sees this variable, so a function can write to it.
                    Type::Ptr {
                        space: Space::Local,
                        ..
                    } => c.out.val(Op::Var, 0, &[], ty),
                    // What uses the address goes away, but until then the address has to be a right one.
                    _ => {
                        self.nowhere.insert(v);
                        let mut args: List<Val> = c.vals(c.src.args(id), self);
                        args[1] = Facts::<Mono>::uint(self.t, 0);
                        c.out.val(i.op, i.data, &args, ty)
                    }
                };
                c.map(v, new);
            }
            Op::FieldPtr | Op::ElemPtr | Op::PtrCast => {
                self.nowhere.insert(result.expect("an address"));
                return false;
            }
            Op::Call => return false,
            _ => {
                for v in i.results.iter() {
                    let none = Facts::<Mono>::undef(self.t, c.src.values[v]);
                    c.map(v, none);
                }
            }
        }
        true
    }
}
