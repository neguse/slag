//! Values that exist only in the variable where they were made: a search along a ray, and what a ray has hit.
//!
//! No target can load, store or pass on such a value. The source can, because it returns them from functions and gives them to others.
//! So functions that take or give one move to the place of their calls, and a variable whose value moves to another one becomes the same variable.

use crate::calls;
use crate::facts::split;
use slag_base::{Diag, Diags, List, Names, Span, Table};
use slag_ir::*;

fn is_object(t: Type) -> bool {
    matches!(t, Type::RayQuery { .. })
}

fn holds_object(m: &Module<Mono>, t: TypeId) -> bool {
    let t = match m.types.get(t) {
        Type::Ptr { to, .. } => to,
        _ => t,
    };
    contains(&m.types, &m.structs, t, is_object)
}

/// Leaves only variables with such values, and instructions that work on them. Reports a copy that has to remain one.
pub fn settle(m: &mut Module<Mono>, names: &Names, diags: &mut Diags) -> Option<()> {
    if !m.types.iter().any(|(_, t)| is_object(t)) {
        return Some(());
    }
    let order = calls::callees_first(m, names, diags)?;
    give_by_address(m, &order);
    calls::inline(m, &order, diags, |m, f| {
        let b = &m.funcs[f].body;
        b.params().iter().any(|v| holds_object(m, b.values[v]))
    })?;
    // Nobody calls the functions that have moved.
    let order = calls::callees_first(m, names, diags)?;
    let before = diags.errors();
    for (_, g) in m.globals.iter().filter(|(_, g)| is_mixed(m, g.ty)) {
        let (what, help) = IN_STRUCT;
        diags.push(Diag::unsupported(g.span, what).help(help));
    }
    for &f in &order {
        let b = &m.funcs[f].body;
        if !b.values.iter().any(|(_, t)| holds_object(m, *t)) {
            continue;
        }
        let (mut t, funcs) = split(m);
        crate::clean(&mut funcs[f].body, &mut t);
        m.funcs[f].body = forget(m, &m.funcs[f].body);
        while let Some(new) = join(m, &m.funcs[f].body) {
            m.funcs[f].body = new;
        }
        let (mut t, funcs) = split(m);
        crate::clean(&mut funcs[f].body, &mut t);
        check(m, &m.funcs[f], diags);
    }
    (diags.errors() == before).then_some(())
}

/// Lets each function that gives such a value write it to a variable of its caller.
fn give_by_address(m: &mut Module<Mono>, order: &[FuncId]) {
    let ids = m.funcs.ids();
    let givers: Table<FuncId, Option<TypeId>> = ids
        .map(|f| m.funcs[f].result)
        .map(|t| holds_object(m, t).then_some(t))
        .collect();
    if givers.iter().all(|(_, t)| t.is_none()) {
        return;
    }
    let void = m.types.add(Type::Void);
    for &f in order {
        let (t, funcs) = split(m);
        let b = &funcs[f].body;
        let mut params: List<TypeId> = b.params().iter().map(|v| b.values[v]).collect();
        params.extend(givers[f].map(|t2| t.types.ptr(t2, Space::Local)));
        let mut c = Copier::new(b, Builder::new(&params));
        for (k, v) in b.params().iter().enumerate() {
            let new = c.out.param(k);
            c.map(v, new);
        }
        let mut edit = Give {
            to: givers[f].map(|_| c.out.param(params.len() - 1)),
            givers: &givers,
            types: t.types,
        };
        c.region_insts(b.root, &mut edit);
        let new = c.out.finish();
        funcs[f].body = new;
        if givers[f].is_some() {
            funcs[f].params.push(Param {
                mode: Mode::Ref,
                ..Param::default()
            });
            funcs[f].result = void;
        }
    }
}

struct Give<'a> {
    /// Where the function writes what it gives.
    to: Option<Val>,
    givers: &'a Table<FuncId, Option<TypeId>>,
    types: &'a mut Types,
}

impl Edit<Mono, Mono> for Give<'_> {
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
        let mut args = c.vals(c.src.args(id), self);
        match (i.op, self.to) {
            (Op::Return, Some(to)) => {
                c.out.emit(Op::Store, 0, &[to, args[0]], &[]);
                c.out.emit(Op::Return, 0, &[], &[]);
                true
            }
            (Op::Call, _) => {
                let Some(ty) = self.givers[FuncId(i.data)] else {
                    return false;
                };
                let var = c.out.val(Op::Var, 0, &[], self.types.ptr(ty, Space::Local));
                args.push(var);
                let call = c.out.emit(Op::Call, i.data, &args, &[]);
                c.out.set_flags(call, i.flags);
                let v = c.out.val(Op::Load, 0, &[var], ty);
                c.map(i.results.at(0), v);
                true
            }
            _ => false,
        }
    }
}

/// Where each instruction is.
struct Places {
    /// The number of an instruction in the order of the text.
    at: Table<InstId, usize>,
    /// The region with an instruction.
    region: Table<InstId, RegionId>,
    /// The instruction with a region.
    around: Table<RegionId, Option<InstId>>,
}

impl Places {
    fn new(b: &Body<Mono>) -> Places {
        let mut at = Table::new();
        at.resize(b.insts.len(), 0);
        for (k, &i) in b.walk().iter().enumerate() {
            at[i] = k;
        }
        let mut region = Table::new();
        region.resize(b.insts.len(), b.root);
        let mut around = Table::new();
        around.resize(b.regions.len(), None);
        for r in b.regions.ids() {
            for &i in b.insts_of(r) {
                region[i] = r;
                for inner in b.insts[i].regions.iter() {
                    around[inner] = Some(i);
                }
            }
        }
        Places { at, region, around }
    }
    /// Whether the region of `inner` is the one of `outer` or somewhere in it. With `once` no loop may be between them.
    fn encloses(&self, b: &Body<Mono>, outer: InstId, inner: InstId, once: bool) -> bool {
        let mut r = self.region[inner];
        while r != self.region[outer] {
            match self.around[r] {
                Some(i) if !once || b.insts[i].op != Op::Loop => r = self.region[i],
                _ => return false,
            }
        }
        true
    }
}

/// Finds a value that moves from one variable to another one, and makes them the same variable.
fn join(m: &Module<Mono>, b: &Body<Mono>) -> Option<Body<Mono>> {
    let defs = b.definitions();
    let var = |v: Val| {
        let def = defs[v.as_value()?]?;
        (b.insts[def].op == Op::Var).then_some(def)
    };
    let mut places = None;
    for &store in b.order.as_slice() {
        let &[to, value] = b.args(store) else {
            continue;
        };
        if b.insts[store].op != Op::Store {
            continue;
        }
        let Some(value) = value.as_value() else {
            continue;
        };
        if !holds_object(m, b.values[value]) {
            continue;
        }
        let Some(load) = defs[value].filter(|&i| b.insts[i].op == Op::Load) else {
            continue;
        };
        let from = b.args(load)[0];
        let Some(from_var) = var(from) else {
            continue;
        };
        let p = &*places.get_or_insert_with(|| Places::new(b));
        let uses = |v: Val| {
            let is_use = move |i: &&InstId| b.args(**i).contains(&v) && **i != store && **i != load;
            b.order.as_slice().iter().filter(is_use).map(|&i| p.at[i])
        };
        // The old variable has to be of no use afterwards, or the two would have different values.
        if !p.encloses(b, from_var, store, true) || uses(from).any(|at| at > p.at[load]) {
            continue;
        }
        let Some(to_var) = var(to) else {
            continue;
        };
        let begun = p.at[from_var];
        let is_free = |at: usize| at < begun || at > p.at[store];
        let (keep, drop) = if p.at[to_var] < begun
            && p.encloses(b, to_var, from_var, false)
            && uses(to).all(is_free)
        {
            (to, from)
        } else if p.encloses(b, from_var, to_var, false) && uses(to).all(|at| at > p.at[store]) {
            (from, to)
        } else {
            continue;
        };
        let mut edit = Join {
            moved: [store, load],
            keep: keep.as_value()?,
            drop: drop.as_value()?,
        };
        return Some(Copier::run(b, &mut edit));
    }
    None
}

struct Join {
    moved: [InstId; 2],
    keep: ValueId,
    /// Everything that uses it comes after the other one.
    drop: ValueId,
}

impl Edit<Mono, Mono> for Join {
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
        if self.moved.contains(&id) {
            return true;
        }
        let i = c.src.insts[id];
        match i.results.first() {
            Some(v) if v == self.drop => true,
            Some(v) if v == self.keep => {
                c.copy(id, self);
                let new = c.val(Val::value(v), self);
                c.map(self.drop, new);
                true
            }
            _ => false,
        }
    }
}

/// Leaves out what stores no value, which is how a variable begins.
fn forget(m: &Module<Mono>, b: &Body<Mono>) -> Body<Mono> {
    struct Forget<'a>(&'a Module<Mono>);
    impl Edit<Mono, Mono> for Forget<'_> {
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
            let &[_, v] = c.src.args(id) else {
                return false;
            };
            let value = v.as_const().map(|v| self.0.consts.get(v));
            let Some(&(Const::Undef(t) | Const::Zero(t))) = value else {
                return false;
            };
            c.src.insts[id].op == Op::Store && is_object(self.0.types.get(t))
        }
    }
    Copier::run(b, &mut Forget(m))
}

/// Whether a value of the type holds such a value next to others.
fn is_mixed(m: &Module<Mono>, mut t: TypeId) -> bool {
    while let Type::Array { elem, .. } = m.types.get(t) {
        t = elem;
    }
    matches!(m.types.get(t), Type::Struct(_)) && holds_object(m, t)
}

/// Reports the first copy in a function, and structs that are still variables although no target has them in structs.
fn check(m: &Module<Mono>, f: &Func<Mono>, diags: &mut Diags) {
    let b = &f.body;
    for i in b.walk() {
        let i = &b.insts[i];
        let mut results = i.results.iter().map(|v| b.values[v]);
        let problem = results.find_map(|t| match m.types.get(t) {
            Type::Ptr { to, .. } if i.op == Op::Var && is_mixed(m, to) => Some(IN_STRUCT),
            Type::Ptr { .. } => None,
            _ => holds_object(m, t).then_some(COPIED),
        });
        let Some((what, help)) = problem else {
            continue;
        };
        let span = match i.loc {
            slag_base::Loc::NONE => f.span,
            loc => Span::at(loc, 1),
        };
        diags.push(Diag::unsupported(span, what).help(help));
        return;
    }
}

const COPIED: (&str, &str) = (
    "copies of a ray query",
    "use one variable, and pass it to functions as 'inout'",
);
const IN_STRUCT: (&str, &str) = (
    "ray queries in 'static' structs and in arrays of structs",
    "declare the query as a variable of its own",
);
