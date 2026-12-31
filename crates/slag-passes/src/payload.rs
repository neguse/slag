//! The variable that the threads of an amplification shader fill for their meshes.
//!
//! What starts the meshes waits for all threads, and only then somebody reads the variable.
//! A thread that copies it before that can miss what the others write later.
//! So on targets with a memory for it the variable itself has to be there.

use crate::calls::has_data;
use crate::entry::variable;
use crate::facts::{Facts, Tables, split};
use slag_base::{Diag, Diags, List, Map, Names, Set, Span};
use slag_ir::borders::type_handed_on;
use slag_ir::*;

/// Starts mesh shaders with the content of `args[3]`, which has to be at `to` for that.
pub fn send(t: &mut Tables<'_>, out: &mut Builder<Mono>, args: &[Val], to: Val, is_alone: bool) {
    let mut args = List::from(args);
    let from = args[3];
    if to != from {
        let ptr = Facts::<Mono>::ty_of(t, out, from);
        let ty = Facts::<Mono>::pointee(t, ptr);
        if let Type::Ptr { space, .. } = t.types.get(ptr)
            && space == Space::Shared
            && !is_alone
        {
            // Starting the meshes waits for the other threads, but this copy comes before.
            let all = Barrier {
                sync: true,
                shared: true,
                ..Barrier::from_bits(0)
            };
            out.emit(Op::Barrier, all.to_bits(), &[], &[]);
        }
        let mut v = out.val(Op::Load, 0, &[from], ty);
        let have = Facts::<Mono>::ty_of(t, out, to);
        let around = Facts::<Mono>::pointee(t, have);
        if around != ty {
            // Direct3D has it inside of a struct.
            v = out.val(Op::Make, 0, &[v], around);
        }
        out.emit(Op::Store, 0, &[to, v], &[]);
        args[3] = to;
    }
    out.emit(Op::DispatchMesh, 0, &args, &[]);
}

/// Lets an exported function start its meshes with what it has put into a variable.
pub struct Sends<'a, 'b> {
    pub t: &'a mut Tables<'b>,
    pub to: GlobalId,
}

impl Edit<Mono, Mono> for Sends<'_, '_> {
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
        if c.src.insts[id].op != Op::DispatchMesh {
            return false;
        }
        let args = c.vals(c.src.args(id), self);
        let to = Val::constant(self.t.consts.add(Const::Global(self.to)));
        // Nobody knows how many threads the groups of the caller have.
        send(self.t, &mut c.out, &args, to, false);
        true
    }
}

/// Gives meshes a variable where the program hands them something without content.
///
/// All that has no content is left out later, but the instruction cannot do without an address.
/// Direct3D wants a payload of the same size on both sides, so there the program has to have one. `None` when it does not.
pub fn fill_payloads(
    m: &mut Module<Mono>,
    lang: Lang,
    names: &mut Names,
    diags: &mut Diags,
) -> Option<()> {
    let mut hollow: List<(FuncId, Set<InstId>)> = List::new();
    let before = diags.errors();
    for (f, x) in m.funcs.iter() {
        let b = &x.body;
        let is_hollow = |&i: &InstId| {
            b.insts[i].op == Op::DispatchMesh
                && type_handed_on(m, b, b.args(i)[3]).is_some_and(|t| !has_data(m, t))
        };
        let all = b.order.as_slice().iter().copied();
        let calls: Set<InstId> = all.filter(is_hollow).collect();
        if lang.is_d3d() {
            for &i in calls.iter() {
                let what = "mesh payloads without members";
                let d = Diag::absent(Span::at(b.insts[i].loc, 1), lang.device(), what);
                diags.push(
                    d.help("put a number into the payload, and give the mesh shader the same type"),
                );
            }
        } else if !calls.is_empty() {
            hollow.push((f, calls));
        }
    }
    if hollow.is_empty() {
        return (diags.errors() == before).then_some(());
    }
    let ty = m.types.scalar(Scalar::U32);
    let mut filler = variable(names.add("payload"), ty, GlobalKind::Shared, None);
    filler.space = Space::Shared;
    let filler = m.globals.push(filler);
    let to = Val::constant(m.consts.add(Const::Global(filler)));
    for (f, calls) in hollow {
        let new = Copier::run(&m.funcs[f].body, &mut Fill { calls, to });
        m.funcs[f].body = new;
    }
    Some(())
}

/// Puts another address behind some of the instructions that start meshes.
struct Fill {
    calls: Set<InstId>,
    to: Val,
}

impl Edit<Mono, Mono> for Fill {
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
        if !self.calls.contains(&id) {
            return false;
        }
        let mut args = c.vals(c.src.args(id), self);
        args[3] = self.to;
        c.out.emit(Op::DispatchMesh, 0, &args, &[]);
        true
    }
}

/// Moves the variables that go to meshes into the memory from which these read.
///
/// One that the program also uses for something else stays where it is, and is copied when all threads have arrived.
pub fn move_payloads(m: &mut Module<Mono>) {
    let mut moved: List<GlobalId> = List::new();
    for (_, f) in m.funcs.iter() {
        for g in given(m, &f.body).into_iter().flatten() {
            let of = &m.globals[g];
            if of.space == Space::Shared && of.init.is_none() && !moved.contains(&g) {
                moved.push(g);
            }
        }
    }
    if moved.is_empty() {
        return;
    }
    // A shader has one such variable, and other stages have no such memory.
    for (_, e) in m.entries.iter() {
        let (funcs, globals) = m.reached([Some(e.func), e.setup.patch].into_iter().flatten());
        let all = funcs.iter().flat_map(|&f| given(m, &m.funcs[f].body));
        let mut all = all.collect::<List<_>>().into_iter();
        let own = all.next().flatten();
        let is_only = all.all(|g| g == own);
        moved.retain(|g| !globals.contains(g) || is_only && own == Some(*g));
    }
    let is_exported = |f: &FuncId| m.funcs[*f].inline.is_exported();
    let (_, globals) = m.reached(m.funcs.ids().filter(is_exported));
    moved.retain(|g| !globals.contains(g));
    for g in moved {
        let addresses = m
            .funcs
            .iter()
            .map(|(f, x)| Some((f, inside(m, &x.body, g)?)));
        let Some(addresses) = addresses.collect::<Option<List<_>>>() else {
            continue;
        };
        m.globals[g].space = Space::Payload;
        for (f, values) in addresses {
            for &v in values.iter() {
                if let Type::Ptr { to, .. } = m.types.get(m.funcs[f].body.values[v]) {
                    m.funcs[f].body.values[v] = m.types.ptr(to, Space::Payload);
                }
            }
        }
    }
}

/// Puts the variables that go to meshes into structs, because Direct3D takes nothing else.
///
/// A copy into a struct would do as well, but DXC fails when it copies an array of vectors there.
pub fn wrap_payloads(m: &mut Module<Mono>, names: &mut Names) {
    let mut found: List<GlobalId> = List::new();
    for (_, f) in m.funcs.iter() {
        for g in given(m, &f.body).into_iter().flatten() {
            let of = &m.globals[g];
            let is_struct = matches!(m.types.get(of.ty), Type::Struct(_));
            if of.kind == GlobalKind::Shared && !is_struct && !found.contains(&g) {
                found.push(g);
            }
        }
    }
    found.retain(|&g| !is_in_constant(m, g));
    if found.is_empty() {
        return;
    }
    // By the constant that names the variable, the type of the address that the program uses.
    let mut wrapped = Map::new();
    for g in found {
        let of = m.globals[g].ty;
        let own = m.types.ptr(of, m.globals[g].space);
        m.globals[g].ty = struct_for(m, names, of);
        wrapped.insert(m.consts.add(Const::Global(g)), own);
    }
    let (_, funcs) = split(m);
    for f in funcs.ids().collect::<List<_>>() {
        let src = &funcs[f].body;
        let uses = |&(c, _): &(&ConstId, &TypeId)| {
            let mut all = src.order.as_slice().iter();
            all.any(|&i| src.args(i).contains(&Val::constant(*c)))
        };
        let used: List<(ConstId, TypeId)> =
            wrapped.iter().filter(uses).map(|(&c, &t)| (c, t)).collect();
        if used.is_empty() {
            continue;
        }
        let params: List<TypeId> = src.params().iter().map(|v| src.values[v]).collect();
        let mut c = Copier::new(src, Builder::new(&params));
        c.out.loc = funcs[f].span.start;
        for (k, old) in src.params().iter().enumerate() {
            let new = c.out.param(k);
            c.map(old, new);
        }
        let mut edit = Wrap { inside: Map::new() };
        for (g, own) in used {
            let whole = Val::constant(g);
            let content = c.out.val(Op::FieldPtr, 0, &[whole], own);
            edit.inside.insert(g, content);
        }
        c.region_insts(src.root, &mut edit);
        let body = c.out.finish();
        funcs[f].body = body;
    }
}

/// The struct in which Direct3D gets something that is no struct.
pub fn struct_for(m: &mut Module<Mono>, names: &mut Names, of: TypeId) -> TypeId {
    let name = names.add("MeshPayload");
    let is_same = |s: &StructDef| s.name == name && s.fields.len() == 1 && s.fields[0].ty == of;
    let known = m.structs.iter().find(|(_, s)| is_same(s)).map(|(s, _)| s);
    let s = match known {
        Some(s) => s,
        None => m.structs.push(StructDef {
            name,
            fields: List::from([Field::new(names.add("data"), of)]),
            memory: None,
            outside: None,
            keeps: false,
            declared: None,
            span: Span::NONE,
            note: None,
        }),
    };
    m.types.add(Type::Struct(s))
}

/// Uses the content of variables that have become structs, except where they go to meshes.
struct Wrap {
    /// By the variable, the address of its content.
    inside: Map<ConstId, Val>,
}

impl Edit<Mono, Mono> for Wrap {
    fn ty(&mut self, ty: TypeId) -> TypeId {
        ty
    }
    fn constant(&mut self, c: ConstId) -> Val {
        let content = self.inside.get(&c).copied();
        content.unwrap_or_else(|| Val::constant(c))
    }
    fn callee(&mut self, f: FuncId) -> FuncId {
        f
    }
    fn inst(&mut self, c: &mut Copier<'_, Mono, Mono>, id: InstId) -> bool {
        let i = c.src.insts[id];
        let given = c.src.args(id).get(3).copied();
        let whole = given.filter(|v| {
            let is_known = |g: ConstId| self.inside.contains_key(&g);
            i.op == Op::DispatchMesh && v.as_const().is_some_and(is_known)
        });
        let Some(whole) = whole else {
            return false;
        };
        let mut args = c.vals(c.src.args(id), self);
        args[3] = whole;
        c.out.emit(i.op, i.data, &args, &[]);
        true
    }
}

/// What a function gives to meshes: a variable as a whole, or something else.
fn given(m: &Module<Mono>, b: &Body<Mono>) -> List<Option<GlobalId>> {
    let calls = b.order.as_slice().iter();
    let calls = calls.filter(|&&i| b.insts[i].op == Op::DispatchMesh);
    calls.map(|&i| global(m, b.args(i)[3])).collect()
}

fn global(m: &Module<Mono>, v: Val) -> Option<GlobalId> {
    match m.consts.get(v.as_const()?) {
        Const::Global(g) => Some(*g),
        _ => None,
    }
}

/// The addresses in a function that lead into a variable.
///
/// Gives nothing when one of them goes to where its type is fixed, such as a parameter or another variable.
fn inside(m: &Module<Mono>, b: &Body<Mono>, g: GlobalId) -> Option<Set<ValueId>> {
    let mut found: Set<ValueId> = Set::new();
    for id in b.walk() {
        let i = &b.insts[id];
        for (k, &v) in b.args(id).iter().enumerate() {
            let is_whole = global(m, v) == Some(g);
            if !is_whole && !v.as_value().is_some_and(|v| found.contains(&v)) {
                continue;
            }
            match (i.op, k) {
                (Op::Load | Op::Store | Op::StoreSwizzle | Op::Atomic, 0) => {}
                (Op::FieldPtr | Op::ElemPtr, 0) => {
                    found.insert(i.results.at(0));
                }
                (Op::DispatchMesh, 3) if is_whole => {}
                _ => return None,
            }
        }
    }
    (!is_in_constant(m, g)).then_some(found)
}

/// Whether a constant struct, vector or array holds the address of a variable.
fn is_in_constant(m: &Module<Mono>, g: GlobalId) -> bool {
    m.consts.iter().any(|(_, c)| match c {
        Const::Composite(_, parts) => {
            let mut parts = parts.iter();
            parts.any(|&p| matches!(m.consts.get(p), Const::Global(x) if *x == g))
        }
        _ => false,
    })
}
