//! Indexes that are known and lead outside of what they choose from.
//!
//! They only count when they are left once everything that never runs is gone.
//! A program often takes care of a list that can be empty, as in `N > 0 ? list[N - 1] : 0`, and it is right for every `N`.
//! No validator accepts what is left, and what a device does with it differs from one to the next.
//! The numbers of vertices and primitives that a mesh shader gives are such a case too.

use crate::entry::type_name;
use crate::facts::{Facts, Tables, split};
use crate::legalize::drop_unused;
use crate::unroll::unroll_known;
use slag_base::{
    Code, Diag, Diags, List, Loc, Map, Names, OncePerPlace, Set, Severity, Span, Table, Text, text,
};
use slag_ir::index::Parts;
use slag_ir::*;

const TOO_MANY: Code = Code::own(805);

/// What an index chooses from.
struct Choice {
    /// Nobody knows how many there are in a buffer.
    parts: Parts<'static>,
    /// Whether it is a list that a mesh shader gives.
    is_given: bool,
}

impl Choice {
    /// Whether upstream refuses an index outside of it too. It writes everything else without a word.
    fn is_refused(&self) -> bool {
        self.parts.count.is_some() && !self.is_given
    }
}

/// Reports the indexes that are wrong whatever the callers of a function give.
///
/// The bodies have to be clean, so that what never runs is gone, and `order` has only the functions that something still calls.
pub fn report(m: &mut Module<Mono>, order: &[FuncId], names: &Names, diags: &mut Diags) {
    let (mut t, funcs) = split(m);
    let mut once = OncePerPlace::new();
    for &f in order {
        let b = &funcs[f].body;
        for &id in b.order.as_slice() {
            let Some((index, choice)) = outside(&mut t, names, b, id) else {
                continue;
            };
            // The others get a warning later.
            let at = b.insts[id].loc;
            if choice.is_refused() && once.is_first(at, choice.parts.count) {
                diags.push(
                    choice
                        .parts
                        .refuse(Severity::Error, Span::at(at, 1), index as i64),
                );
            }
        }
    }
}

/// Reports the same for a program that runs as it is, without the passes that simplify it.
pub fn check(m: &Module<Mono>, names: &Names, room: &Room, diags: &mut Diags) {
    let mut m = m.clone();
    let (mut t, funcs) = split(&mut m);
    let has_any = funcs.iter().any(|(_, f)| {
        let mut all = f.body.order.as_slice().iter();
        all.any(|&id| outside(&mut t, names, &f.body, id).is_some())
    });
    if !has_any {
        return;
    }
    let mut order = drop_unused(&mut m, names);
    if unroll_known(&mut m, &order, room) {
        order = drop_unused(&mut m, names);
    }
    report(&mut m, &order, names, diags);
}

/// The functions for which some call has a constant that they take as an index outside of an array.
///
/// Such a function often stands for one of several types, and only another one has the element.
/// The compiler for HLSL before shader model 6.0 refuses the whole shader for it, although the call may never run.
/// `order` has callees first.
pub fn given(m: &mut Module<Mono>, order: &[FuncId]) -> Set<FuncId> {
    let (mut t, funcs) = split(m);
    let every = |value: u64| -> Table<FuncId, List<u64>> {
        let all = |f: &Func<Mono>| f.body.params().iter().map(|_| value).collect();
        funcs.iter().map(|(_, f)| all(f)).collect()
    };
    // The length of the shortest array in which each parameter chooses an element.
    let mut lengths = every(u64::MAX);
    for &f in order {
        let b = &funcs[f].body;
        let defs = b.definitions();
        for &id in b.order.as_slice() {
            let i = &b.insts[id];
            let mut uses: List<(Val, u64)> = List::new();
            match i.op {
                Op::Elem | Op::ElemPtr => {
                    let ty = match b.args(id)[0].as_value() {
                        Some(v) => b.values[v],
                        None => Facts::<Mono>::const_ty(&mut t, b.args(id)[0]),
                    };
                    let ty = match t.types.get(ty) {
                        Type::Ptr { to, .. } => to,
                        _ => ty,
                    };
                    if let Type::Array { len, .. } = t.types.get(ty) {
                        uses.push((b.args(id)[1], len.into()));
                    }
                }
                Op::Call => {
                    let there = lengths[FuncId(i.data)].iter().copied();
                    uses.extend(b.args(id).iter().copied().zip(there));
                }
                _ => {}
            }
            for (v, len) in uses {
                if let Some(k) = parameter(b, &defs, v) {
                    lengths[f][k] = lengths[f][k].min(len);
                }
            }
        }
    }
    // The largest constant that each parameter gets.
    let mut most = every(0);
    let mut found = Set::new();
    for &f in order.iter().rev() {
        let b = &funcs[f].body;
        let defs = b.definitions();
        for &id in b.order.as_slice() {
            if b.insts[id].op != Op::Call {
                continue;
            }
            let g = FuncId(b.insts[id].data);
            for (k, &v) in b.args(id).iter().enumerate() {
                let handed_on = parameter(b, &defs, v).map(|k| most[f][k]);
                let n = Facts::<Mono>::number(&t, v).or(handed_on).unwrap_or(0);
                most[g][k] = most[g][k].max(n);
                if n >= lengths[g][k] {
                    found.insert(g);
                }
            }
        }
    }
    found
}

/// The number of the parameter that a value is, whatever type of integer it has become.
fn parameter(b: &Body<Mono>, defs: &Table<ValueId, Option<InstId>>, mut v: Val) -> Option<usize> {
    while let Some(d) = v.as_value().and_then(|v| defs[v])
        && b.insts[d].op == Op::Cast
    {
        v = b.args(d)[0];
    }
    b.params().iter().position(|p| Val::value(p) == v)
}

/// Leaves out what the other wrong indexes read and write, and warns about them. Gives whether there were any.
///
/// Only some call or some device is at fault here, and the code may never run with it.
pub fn leave_out(m: &mut Module<Mono>, order: &[FuncId], names: &Names, diags: &mut Diags) -> bool {
    let meshes = m.entries.iter().filter(|(_, e)| e.stage == Stage::Mesh);
    let rooms: Map<FuncId, [u32; 2]> = meshes
        .map(|(_, e)| (e.func, [e.setup.vertices, e.setup.primitives]))
        .collect();
    let (mut t, funcs) = split(m);
    let mut once = OncePerPlace::new();
    let mut any = false;
    for &f in order {
        let b = &funcs[f].body;
        let room = rooms.get(&f).copied().unwrap_or([u32::MAX; 2]);
        let mut wrong = Set::new();
        for &id in b.order.as_slice() {
            let at = b.insts[id].loc;
            let mut found = List::new();
            if let Some((index, choice)) = outside(&mut t, names, b, id) {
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
            if once.is_first(at, ()) {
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

fn warning(at: Loc, index: u64, c: &Choice) -> Diag {
    let here = match c.is_refused() {
        true => {
            "a call leads to this index. What is read here is not defined, and what is written is lost"
        }
        false if c.is_given => "what is written here is lost",
        false => "what is read here is not defined, and what is written is lost",
    };
    c.parts
        .refuse(Severity::Warning, Span::at(at, 1), index as i64)
        .here(here)
}

/// Vulkan refuses such a shader when both numbers are known, and other devices do whatever they like.
fn too_many(at: Loc, what: &str, n: u64, room: u32) -> Diag {
    let text = text!("this mesh shader gives {n} {what}, but has room for {room}");
    Diag::new(Severity::Warning, TOO_MANY, Span::at(at, 1), text)
        .here("what does not fit is lost")
        .help(text!("make the list of {what} longer, or give fewer"))
}

/// The index of an instruction and what it chooses from, when it is known that there is no such part.
fn outside(t: &mut Tables<'_>, names: &Names, b: &Body<Mono>, id: InstId) -> Option<(u64, Choice)> {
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
    let is_outside = match len {
        Some(len) => index >= len as u64,
        // No device has a buffer for a negative index, or for one that was negative before it became a `uint`.
        None => (index as i64) < 0 || index == u32::MAX as u64,
    };
    if !is_outside {
        return None;
    }
    let whole = match spelled(t, names, ty).filter(|_| len.is_some() && !is_given) {
        Some(name) => text!("'{name}'"),
        None => text!("this {whole}"),
    };
    let choice = Choice {
        parts: Parts {
            whole,
            part,
            count: len,
        },
        is_given,
    };
    Some((index, choice))
}

/// A type in the words of the source, as far as it has some of its own.
fn spelled(t: &Tables<'_>, names: &Names, mut ty: TypeId) -> Option<Text> {
    let mut lengths = Text::new();
    while let Type::Array { elem, len, .. } = t.types.get(ty) {
        lengths.push_str(&text!("[{len}]"));
        ty = elem;
    }
    let inner = match t.types.get(ty) {
        Type::Struct(s) => names.get(t.structs[s].name).into(),
        Type::Matrix {
            scalar, rows, cols, ..
        } => text!("{}{rows}x{cols}", scalar.name()),
        ty @ (Type::Scalar(_) | Type::Vector(..)) => type_name(ty),
        _ => return None,
    };
    Some(text!("{inner}{lengths}"))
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
