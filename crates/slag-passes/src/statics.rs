//! `static` variables that hold resources become variables of the entry point.
//!
//! No target can keep a resource in a variable. The passes after this one find out which parameter a local variable names,
//! but only inside one function, so the functions that use such a variable have to be put in the place of their calls first.
//! Every run of an entry point has its own `static` variables, so a variable at its start lives exactly as long.

use crate::calls;
use crate::facts::{Facts, Tables, has_resource, split};
use slag_base::{List, Map, Range, Set, Table};
use slag_ir::*;

fn is_kept(t: &Tables, g: GlobalId) -> bool {
    let g = &t.globals[g];
    g.kind == GlobalKind::Static && has_resource(t.types, t.structs, g.ty)
}

fn global_of(t: &Tables, v: Val) -> Option<GlobalId> {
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
    let mut users: Table<FuncId, bool> = funcs.ids().map(|_| false).collect();
    if !t.globals.ids().any(|g| is_meant(&t, g)) {
        return users;
    }
    for &f in order {
        let b = &funcs[f].body;
        users[f] = b.order.as_slice().iter().any(|&i| {
            let calls = b.insts[i].op == Op::Call && users[FuncId(b.insts[i].data)];
            let mut args = b.args(i).iter();
            calls || args.any(|a| global_of(&t, *a).is_some_and(|g| is_meant(&t, g)))
        });
    }
    users
}

/// Gives every entry point its own variables. The functions that [`users`] names must be gone from `order`.
///
/// Values between stages that GLSL has in variables follow, unless some other function still uses them.
/// The code after this sees through a local variable, and then no copy of the value is left.
pub fn make_local(m: &mut Module<Mono>, order: &[FuncId]) {
    let mut entries: List<FuncId> = m.roots();
    entries.sort_unstable();
    entries.dedup();
    let (mut t, funcs) = split(m);
    let mut elsewhere: Set<GlobalId> = Set::new();
    for f in order.iter().filter(|f| entries.binary_search(f).is_err()) {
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
        };
        funcs[f].body = Copier::run(b, &mut edit);
    }
}

/// Copies a function that uses other variables in the place of some global ones.
pub struct Locals<'a, 'b> {
    t: &'a mut Tables<'b>,
    /// The variables that have not been made yet.
    kept: List<GlobalId>,
    vars: Map<GlobalId, Val>,
}

impl<'a, 'b> Locals<'a, 'b> {
    /// The new variables exist already.
    pub fn with(t: &'a mut Tables<'b>, vars: Map<GlobalId, Val>) -> Self {
        let kept = List::new();
        Locals { t, kept, vars }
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
            let (name, ty, init) = {
                let g = &self.t.globals[g];
                (g.name, g.ty, g.init)
            };
            let ptr = Facts::<Mono>::local(self.t, ty);
            let var = c.out.val(Op::Var, name.0, &[], ptr);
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
