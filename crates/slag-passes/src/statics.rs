//! `static` variables that hold resources become variables of the entry point.
//!
//! No target can keep a resource in a variable. The passes after this one find out which parameter a local variable names,
//! but only inside one function, so the functions that use such a variable have to be put in the place of their calls first.
//! Every run of an entry point has its own `static` variables, so a variable at its start lives exactly as long.

use crate::facts::{Facts, Tables, has_resource, split};
use crate::{calls, shown};
use slag_base::{List, Map, Range, Set, Table};
use slag_ir::*;

pub(crate) fn is_kept(t: &Tables, g: GlobalId) -> bool {
    let g = &t.globals[g];
    g.kind == GlobalKind::Static && has_resource(t.types, t.structs, g.ty)
}

pub(crate) fn global_of(t: &Tables, v: Val) -> Option<GlobalId> {
    match t.consts.get(v.as_const()?) {
        Const::Global(g) => Some(*g),
        _ => None,
    }
}

/// The functions that use such a variable themselves or through what they call. `order` has callees first.
pub fn users(m: &mut Module<Mono>, order: &[FuncId]) -> Table<FuncId, bool> {
    users_of(m, order, is_kept)
}

/// The same for the variables that `is_meant` chooses.
pub fn users_of(
    m: &mut Module<Mono>,
    order: &[FuncId],
    is_meant: impl Fn(&Tables, GlobalId) -> bool,
) -> Table<FuncId, bool> {
    let (t, funcs) = split(m);
    if !t.globals.ids().any(|g| is_meant(&t, g)) {
        return funcs.ids().map(|_| false).collect();
    }
    reaching(&t, funcs, order, |g| is_meant(&t, g))
}

/// The same for a module that is taken apart already.
pub(crate) fn reaching(
    t: &Tables,
    funcs: &Table<FuncId, Func<Mono>>,
    order: &[FuncId],
    is_meant: impl Fn(GlobalId) -> bool,
) -> Table<FuncId, bool> {
    calls::reaching(funcs, order, |f| {
        let b = &f.body;
        let mut args = b.order.as_slice().iter().flat_map(|&i| b.args(i));
        args.any(|a| global_of(t, *a).is_some_and(&is_meant))
    })
}

/// Gives every entry point its own variables. The functions that [`users`] names must be gone from `order`.
///
/// Values between stages that GLSL has in variables follow, unless some other function still uses them.
/// The code after this sees through a local variable, and then no copy of the value is left.
/// If `shown` has the platform, a debugger goes on showing them.
pub fn make_local(m: &mut Module<Mono>, order: &[FuncId], shown: Option<&Platform>) {
    let entries = m.roots();
    let (t, funcs) = split(m);
    let mut elsewhere: Set<GlobalId> = Set::new();
    for f in order.iter().filter(|f| !entries.contains(f)) {
        let b = &funcs[*f].body;
        for a in b.order.as_slice().iter().flat_map(|&i| b.args(i)) {
            if let Some(g) = global_of(&t, *a) {
                elsewhere.insert(g);
            }
        }
    }
    let is_local = |t: &Tables, g: GlobalId| {
        let own = &t.globals[g];
        let is_own = own.kind == GlobalKind::Static && own.space == Space::Private;
        let is_exchanged = is_own && own.io.is_some();
        is_kept(t, g) || is_exchanged && !elsewhere.contains(&g)
    };
    replace(m, entries, shown, is_local);
}

/// The same for all of them, when no entry point calls another function.
///
/// Nobody else reads them then, so whatever has no index that the shader chooses becomes a value.
/// Some programs that read DXIL do not know a number that lies in memory alone.
pub fn make_all_local(m: &mut Module<Mono>, shown: Option<&Platform>) {
    let mut entries = m.roots();
    // What an exported function leaves in a variable is there when it is called again.
    entries.retain(|f| !m.funcs[*f].inline.is_exported());
    replace(m, entries, shown, |t, g| {
        let g = &t.globals[g];
        g.kind == GlobalKind::Static && g.space == Space::Private
    });
}

/// Gives each of these functions its own copy of the variables that `is_local` chooses.
fn replace(
    m: &mut Module<Mono>,
    mut entries: List<FuncId>,
    shown: Option<&Platform>,
    is_local: impl Fn(&Tables, GlobalId) -> bool,
) {
    entries.sort_unstable();
    entries.dedup();
    let (mut t, funcs) = split(m);
    for f in entries {
        let b = &funcs[f].body;
        let mut kept: List<GlobalId> = List::new();
        for &i in b.order.as_slice() {
            let all = b.args(i).iter().filter_map(|a| global_of(&t, *a));
            kept.extend(all.filter(|g| is_local(&t, *g)));
        }
        if kept.is_empty() {
            continue;
        }
        kept.sort_unstable();
        kept.dedup();
        let mut edit = Locals {
            t: &mut t,
            kept,
            vars: Map::new(),
            shown,
        };
        funcs[f].body = Copier::run(b, &mut edit);
    }
}

/// Finds other places for initial values that contain addresses of the device.
///
/// SPIR-V has no constants with an address, not even with the one that refers to nothing.
/// Constants of the program become variables, and every entry point stores their values first of all.
pub fn store_addresses(m: &mut Module<Mono>, order: &[FuncId], platform: &Platform) {
    if platform.lang != Lang::Spirv {
        return;
    }
    let is_meant = |t: &Tables, g: GlobalId| {
        let g = &t.globals[g];
        let is_address = |t: Type| {
            matches!(
                t,
                Type::Ptr {
                    space: Space::Device,
                    ..
                }
            )
        };
        matches!(g.kind, GlobalKind::Static | GlobalKind::Const)
            && g.init.is_some()
            && contains(t.types, t.structs, g.ty, is_address)
    };
    let (t, _) = split(m);
    let found: List<GlobalId> = t.globals.ids().filter(|g| is_meant(&t, *g)).collect();
    let entries: Set<FuncId> = m.roots().into_iter().collect();
    for g in found {
        let global = &mut m.globals[g];
        global.kind = GlobalKind::Static;
        let Some(init) = global.init.take() else {
            continue;
        };
        let users = users_of(m, order, |_, other| other == g);
        let store = [m.consts.add(Const::Global(g)), init].map(Val::constant);
        for &f in entries.iter().filter(|f| users[**f]) {
            let mut edit = Start(List::from(store));
            m.funcs[f].body = Copier::run(&m.funcs[f].body, &mut edit);
        }
    }
}

/// Copies a function that first of all stores a value.
struct Start(List<Val>);

impl Edit<Mono, Mono> for Start {
    fn ty(&mut self, ty: TypeId) -> TypeId {
        ty
    }
    fn constant(&mut self, c: ConstId) -> Val {
        Val::constant(c)
    }
    fn callee(&mut self, f: FuncId) -> FuncId {
        f
    }
    fn made(&mut self, c: &mut Copier<'_, Mono, Mono>, _: Range<ValueId>) {
        // The first call is for the parameters of the function, so this is its start.
        let store = core::mem::take(&mut self.0);
        if !store.is_empty() {
            c.out.emit(Op::Store, 0, &store, &[]);
        }
    }
    fn inst(&mut self, _: &mut Copier<'_, Mono, Mono>, _: InstId) -> bool {
        false
    }
}

/// Copies a function that uses other variables in the place of some global ones.
pub struct Locals<'a, 'b> {
    t: &'a mut Tables<'b>,
    /// The variables that have not been made yet.
    kept: List<GlobalId>,
    vars: Map<GlobalId, Val>,
    shown: Option<&'a Platform>,
}

impl<'a, 'b> Locals<'a, 'b> {
    /// The new variables exist already.
    pub fn with(t: &'a mut Tables<'b>, vars: Map<GlobalId, Val>) -> Self {
        Locals {
            t,
            kept: List::new(),
            vars,
            shown: None,
        }
    }
}

impl Edit<Mono, Mono> for Locals<'_, '_> {
    fn ty(&mut self, ty: TypeId) -> TypeId {
        ty
    }
    fn constant(&mut self, c: ConstId) -> Val {
        let var = match self.t.consts.get(c) {
            Const::Global(g) => self.vars.get(g),
            _ => None,
        };
        var.copied().unwrap_or(Val::constant(c))
    }
    fn callee(&mut self, f: FuncId) -> FuncId {
        f
    }
    /// The first call is for the parameters of the function, so this is its start.
    fn made(&mut self, c: &mut Copier<'_, Mono, Mono>, _: Range<ValueId>) {
        for g in core::mem::take(&mut self.kept) {
            let Global { ty, init, .. } = self.t.globals[g];
            let ptr = Facts::<Mono>::local(self.t, ty);
            let var = shown::variable(c, self.t, g, ptr, self.shown);
            if let Some(v) = init {
                c.out.emit(Op::Store, 0, &[var, Val::constant(v)], &[]);
            }
            self.vars.insert(g, var);
        }
    }
    fn inst(&mut self, c: &mut Copier<'_, Mono, Mono>, id: InstId) -> bool {
        if !matches!(c.src.insts[id].op, Op::FieldPtr | Op::ElemPtr) {
            return false;
        }
        let args = c.vals(c.src.args(id), self);
        calls::step_in_other_memory(self.t, c, id, &args)
    }
}
