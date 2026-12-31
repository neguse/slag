//! Initial values that are not constant. Each entry point computes those that it needs before anything else runs.
//!
//! The language leaves the order open, but a value can depend on it, because its functions may change other variables.
//! Upstream has the order in which a reader meets the variables who looks up every name at once, on every target.

use crate::Expansion;
use slag_base::{List, Map, Set, list};
use slag_ir::*;
use slag_sema::World;

/// What some functions need, with everything behind it.
#[derive(Default)]
struct Needed {
    funcs: Set<FuncId>,
    globals: Set<GlobalId>,
    /// The variables with a value to compute. Each one comes after those that its value needs.
    starts: List<GlobalId>,
}

/// What a reader still has to look up.
enum Name {
    Func(FuncId),
    Global(GlobalId),
    /// The function that computes the value of the variable has been read to its end.
    Start(GlobalId),
}

impl Expansion {
    /// The functions that compute the values with which variables start.
    fn first_values(&self) -> Map<GlobalId, FuncId> {
        let all = self.starts.iter();
        all.filter_map(|s| Some((s.global, s.func?))).collect()
    }
    /// Lets each entry point compute the initial values that it needs.
    pub(crate) fn compute_starts(&mut self) {
        let values = self.first_values();
        if values.is_empty() {
            return;
        }
        // Several entry points in one output share the order of the first one that needs a variable.
        let mut all = Needed::default();
        for (_, e) in self.module.entries.iter() {
            for f in e.setup.patch.into_iter().chain([e.func]) {
                self.look_up(f, &values, &mut all);
            }
        }
        // The function for what a patch has only once runs on its own on some targets, and several shaders can have the same one.
        // Behind the entry points come the functions that others call.
        let roots: Set<FuncId> = self.module.roots().into_iter().collect();
        for &f in roots.iter() {
            self.look_up(f, &values, &mut all);
        }
        for &f in roots.iter() {
            let mut own = Needed::default();
            self.look_up(f, &values, &mut own);
            let calls = all.starts.iter().filter(|g| own.globals.contains(g));
            let calls: List<(GlobalId, FuncId)> =
                calls.filter_map(|g| Some((*g, *values.get(g)?))).collect();
            if !calls.is_empty() {
                let body = self.with_starts(f, &calls);
                self.module.funcs[f].body = body;
            }
        }
    }
    /// Adds what a function needs to what is known already.
    fn look_up(&self, f: FuncId, values: &Map<GlobalId, FuncId>, found: &mut Needed) {
        let mut open = list![Name::Func(f)];
        while let Some(name) = open.pop() {
            let first = open.len();
            match name {
                Name::Func(f) if found.funcs.insert(f) => {
                    let body = &self.module.funcs[f].body;
                    for id in body.walk() {
                        if body.insts[id].op.names_function() {
                            open.push(Name::Func(FuncId(body.insts[id].data)));
                        }
                        for c in body.args(id).iter().filter_map(|v| v.as_const()) {
                            self.globals_in(c, &mut |g| open.push(Name::Global(g)));
                        }
                    }
                }
                Name::Global(g) if found.globals.insert(g) => {
                    if let Some(c) = self.module.globals[g].init {
                        self.globals_in(c, &mut |g| open.push(Name::Global(g)));
                    }
                    if let Some(&f) = values.get(&g) {
                        open.push(Name::Func(f));
                        open.push(Name::Start(g));
                    }
                }
                Name::Start(g) => found.starts.push(g),
                Name::Func(_) | Name::Global(_) => {}
            }
            // The last one in the list is the next to be looked up.
            open[first..].reverse();
        }
    }
    /// The variables that a function or something that it calls uses.
    pub(crate) fn reached_globals(&self, f: FuncId) -> Set<GlobalId> {
        let mut found = Needed::default();
        self.look_up(f, &Map::new(), &mut found);
        found.globals
    }
    /// Whether a function gives the same whenever it runs, and changes nothing that anybody else sees.
    pub(crate) fn only_calculates(&self, w: &World, f: FuncId) -> bool {
        let mut found = Needed::default();
        self.look_up(f, &self.first_values(), &mut found);
        let is_constant = |&g: &GlobalId| match self.module.globals[g].kind {
            GlobalKind::Const | GlobalKind::Specialization(_) => true,
            _ => (self.starts.iter()).any(|s| s.global == g && w.is_constant(s.sym)),
        };
        let is_own = |b: &Body<Mono>, address: Val| {
            let ty = address
                .as_value()
                .map(|v| self.module.types.get(b.values[v]));
            let Some(Type::Ptr { space, .. }) = ty else {
                return false;
            };
            space == Space::Local
        };
        let changes_nothing = |&f: &FuncId| {
            let b = &self.module.funcs[f].body;
            b.insts.iter().all(|(id, i)| match i.op {
                Op::Var | Op::Call => true,
                Op::Store | Op::StoreSwizzle => is_own(b, b.args(id)[0]),
                op => !matches!(op.effect(), Effect::Writes | Effect::Cross),
            })
        };
        found.globals.iter().all(is_constant) && found.funcs.iter().all(changes_nothing)
    }
    /// The variables whose addresses are in a constant.
    pub(crate) fn globals_in(&self, c: ConstId, found: &mut dyn FnMut(GlobalId)) {
        match self.module.consts.get(c) {
            Const::Global(g) => found(*g),
            Const::Composite(_, items) | Const::Calc { args: items, .. } => {
                items.iter().for_each(|&i| self.globals_in(i, found));
            }
            _ => {}
        }
    }
    fn with_starts(&mut self, f: FuncId, calls: &[(GlobalId, FuncId)]) -> Body<Mono> {
        let old = self.module.funcs[f].body.clone();
        let types: List<TypeId> = old.params().iter().map(|v| old.values[v]).collect();
        let mut b = Builder::new(&types);
        for &(g, init) in calls {
            let ty = self.module.globals[g].ty;
            let v = b.val(Op::Call, init.0, &[], ty);
            let at = self.module.global_addr(g);
            let store = b.emit(Op::Store, 0, &[at, v], &[]);
            b.set_flags(store, flags::INITIAL);
        }
        let mut c = Copier::new(&old, b);
        for (i, v) in old.params().iter().enumerate() {
            let new = c.out.param(i);
            c.map(v, new);
        }
        c.region_insts(old.root, &mut Same);
        c.out.finish()
    }
}

/// Copies without a change.
struct Same;

impl Edit<Mono, Mono> for Same {
    fn ty(&mut self, t: TypeId) -> TypeId {
        t
    }
    fn constant(&mut self, c: ConstId) -> Val {
        Val::constant(c)
    }
    fn callee(&mut self, f: FuncId) -> FuncId {
        f
    }
    fn inst(&mut self, _: &mut Copier<'_, Mono, Mono>, _: InstId) -> bool {
        false
    }
}
