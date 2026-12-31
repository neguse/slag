//! Values that exist only in the variable where they were made: a search along a ray, and what a ray has hit.
//!
//! No target can load, store or pass on such a value. The source can, because it returns them from functions and gives them to others.
//! So functions that take or give one move to the place of their calls, and a variable whose value moves to another one becomes the same variable.

use crate::calls;
use crate::facts::split;
use slag_base::{Diag, Diags, List, Names, Set, Span, Table, list, text};
use slag_ir::*;

/// The number of upstream for a parameter of a type that no host can set.
const NOT_FROM_HOST: u32 = 39031;
/// The number of upstream for a parameter that no other stage gives.
const NOT_BETWEEN_STAGES: u32 = 39028;

fn is_object(t: Type) -> bool {
    matches!(t, Type::RayQuery { .. } | Type::HitObject)
}

fn holds_object(m: &Module<Mono>, t: TypeId) -> bool {
    let t = match m.types.get(t) {
        Type::Ptr { to, .. } => to,
        _ => t,
    };
    contains(&m.types, &m.structs, t, is_object)
}

/// Leaves only variables with such values, and instructions that work on them. Reports a copy that has to remain one.
pub fn settle(
    m: &mut Module<Mono>,
    room: &mut Room,
    names: &Names,
    diags: &mut Diags,
) -> Option<()> {
    if !m.types.iter().any(|(_, t)| is_object(t)) {
        return Some(());
    }
    refuse_params(m, names, diags)?;
    let order = calls::callees_first(m, names, diags)?;
    refuse_payloads(m, &order, diags)?;
    give_by_address(m);
    calls::inline(m, &order, room, diags, |m, f| {
        let b = &m.funcs[f].body;
        b.params().iter().any(|v| holds_object(m, b.values[v]))
    })?;
    // Nobody calls the functions that have moved.
    let order = calls::callees_first(m, names, diags)?;
    let before = diags.errors();
    for (_, g) in m.globals.iter().filter(|(_, g)| is_mixed(m, g.ty)) {
        let (what, help) = IN_STRUCT;
        diags.push(Diag::unsupported(g.span, what, help));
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

/// Reports parameters of the module with such a value in them. Only a shader makes one, so a host has nothing to put there.
fn refuse_params(m: &Module<Mono>, names: &Names, diags: &mut Diags) -> Option<()> {
    let before = diags.errors();
    for (_, g) in m.globals.iter() {
        let Some((kind, is_inside)) = given(m, g.ty).filter(|_| g.kind == GlobalKind::Param) else {
            continue;
        };
        let name = names.get(g.name);
        let (what, help) = match is_inside {
            true => (
                text!(
                    "the parameter '{name}' has a {kind} in its type, which only a shader can make"
                ),
                "take it out of the type, and declare it in the function that uses it",
            ),
            false => (
                text!("'{name}' cannot be a parameter, because only a shader can make a {kind}"),
                match g.entry {
                    Some(_) => "declare it in the function instead",
                    None => {
                        "write 'static' in front of it, or declare it in the function that uses it"
                    }
                },
            ),
        };
        diags.push(Diag::error(NOT_FROM_HOST, g.span, what).help(help));
    }
    (diags.errors() == before).then_some(())
}

/// Reports such values in what a ray carries to other shaders.
fn refuse_payloads(m: &Module<Mono>, order: &[FuncId], diags: &mut Diags) -> Option<()> {
    let before = diags.errors();
    for &f in order {
        let b = &m.funcs[f].body;
        for id in b.walk() {
            let i = &b.insts[id];
            let given_on =
                slag_ir::rays::passed(i).and_then(|(_, at, _)| b.args(id).get(at)?.as_value());
            let content = given_on.map(|v| match m.types.get(b.values[v]) {
                Type::Ptr { to, .. } => to,
                _ => b.values[v],
            });
            if let Some((kind, _)) = content.and_then(|t| given(m, t)) {
                let what = text!("a {kind} cannot be passed between stages");
                diags.push(
                    Diag::error(NOT_BETWEEN_STAGES, Span::at(i.loc, 1), what)
                        .help("pass the numbers that the other shader needs from it"),
                );
            }
        }
    }
    (diags.errors() == before).then_some(())
}

/// Which of these values a parameter of the type would have, and whether it is a part of something else there.
fn given(m: &Module<Mono>, ty: TypeId) -> Option<(&'static str, bool)> {
    let mut open: List<(TypeId, bool)> = list![(ty, false)];
    let mut seen: Set<TypeId> = Set::new();
    while let Some((t, is_inside)) = open.pop() {
        if !seen.insert(t) {
            continue;
        }
        match m.types.get(t) {
            Type::RayQuery { .. } => return Some(("ray query", is_inside)),
            Type::HitObject => return Some(("hit object", is_inside)),
            Type::Struct(s) => open.extend(m.structs[s].fields.iter().map(|f| (f.ty, true))),
            Type::Array { elem, .. }
            | Type::LateArray { elem, .. }
            | Type::RuntimeArray { elem, .. } => open.push((elem, is_inside)),
            Type::ConstantBuffer { elem, .. }
            | Type::ParameterBlock { elem, .. }
            | Type::StructuredBuffer { elem, .. } => open.push((elem, true)),
            _ => {}
        }
    }
    None
}

/// Lets each function that gives such a value write it to a variable of its caller.
///
/// This goes for functions that nobody calls any more, too, because all of them stay in the module for now and have to fit to each other.
fn give_by_address(m: &mut Module<Mono>) {
    let ids = m.funcs.ids();
    let givers: Table<FuncId, Option<TypeId>> = ids
        .map(|f| m.funcs[f].result)
        .map(|t| holds_object(m, t).then_some(t))
        .collect();
    if givers.iter().all(|(_, t)| t.is_none()) {
        return;
    }
    let void = m.types.add(Type::Void);
    for f in m.funcs.ids() {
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

/// The variables of a body, and what reads or writes them.
struct Memory<'a> {
    b: &'a Body<Mono>,
    defs: Table<ValueId, Option<InstId>>,
    places: Places,
}

impl Memory<'_> {
    fn def(&self, v: Val) -> Option<InstId> {
        self.defs[v.as_value()?]
    }
    /// The variable in which an address points, and the instructions that lead from there to the address.
    fn root(&self, mut v: Val) -> Option<(InstId, List<InstId>)> {
        let mut way = List::new();
        loop {
            let def = self.def(v)?;
            match self.b.insts[def].op {
                Op::Var => break Some((def, way)),
                Op::ElemPtr | Op::FieldPtr => {
                    way.insert(0, def);
                    v = self.b.args(def)[0];
                }
                _ => break None,
            }
        }
    }
    /// The instructions that work on a variable or on a part of it. Those that only compute the address of a part do not.
    fn accesses(&self, var: InstId) -> List<InstId> {
        let mut addresses = Set::from_iter(self.b.insts[var].results.first());
        let mut out = List::new();
        for &i in self.b.order.as_slice() {
            let is_address = |v: &Val| v.as_value().is_some_and(|v| addresses.contains(&v));
            if !self.b.args(i).iter().any(is_address) {
                continue;
            }
            match self.b.insts[i].op {
                Op::ElemPtr | Op::FieldPtr => {
                    for v in self.b.insts[i].results.iter() {
                        addresses.insert(v);
                    }
                }
                _ => out.push(i),
            }
        }
        out
    }
    /// Whether the value is known at the place of an instruction that comes before a use of it.
    fn is_known(&self, v: Val, at: InstId) -> bool {
        match self.def(v) {
            Some(def) => self.places.at[def] < self.places.at[at],
            None => v.as_value().is_none() || self.b.params().iter().any(|p| Val::value(p) == v),
        }
    }
}

/// Finds a value that moves from one variable to another one, and makes them the same variable.
fn join(m: &Module<Mono>, b: &Body<Mono>) -> Option<Body<Mono>> {
    let memory = Memory {
        b,
        defs: b.definitions(),
        places: Places::new(b),
    };
    let p = &memory.places;
    let uses = b.use_counts();
    for &store in b.order.as_slice() {
        let &[to, value] = b.args(store) else {
            continue;
        };
        if b.insts[store].op != Op::Store {
            continue;
        }
        // The load goes away together with the store, so nothing else may need its value.
        let is_moved = |v: Val| {
            v.as_value()
                .is_some_and(|v| uses[v] == 1 && holds_object(m, b.values[v]))
        };
        let load = memory.def(value).filter(|&i| b.insts[i].op == Op::Load);
        let Some(load) = load.filter(|_| is_moved(value)) else {
            continue;
        };
        let from = b.args(load)[0];
        let (Some((from_var, part)), Some((to_var, way))) = (memory.root(from), memory.root(to))
        else {
            continue;
        };
        let mut edit = Join {
            moved: [store, load],
            keep: from.as_value()?,
            drop: to.as_value()?,
            way: List::new(),
        };
        if way.is_empty() && is_only_read(&memory, [store, load], [to_var, from_var]) {
            return Some(Copier::run(b, &mut edit));
        }
        // The old variable has to be of no use afterwards, or the two would have different values.
        let of_from = memory.accesses(from_var);
        let is_later = |&i: &InstId| p.at[i] > p.at[load] && i != store;
        if !part.is_empty() || !p.encloses(b, from_var, store, true) || of_from.iter().any(is_later)
        {
            continue;
        }
        let of_to = memory.accesses(to_var);
        let begun = p.at[from_var];
        let is_free = |&i: &InstId| i == store || p.at[i] < begun || p.at[i] > p.at[store];
        // The address of a part is computed again where the old variable begins.
        let mut indices = way.iter().flat_map(|&i| &b.args(i)[1..]);
        if p.at[to_var] < begun
            && p.encloses(b, to_var, from_var, false)
            && of_to.iter().all(is_free)
            && indices.all(|&v| memory.is_known(v, from_var))
        {
            core::mem::swap(&mut edit.keep, &mut edit.drop);
            edit.way = way;
        } else if !way.is_empty()
            || !p.encloses(b, from_var, to_var, false)
            || of_to.iter().any(|&i| p.at[i] < p.at[store])
        {
            continue;
        }
        return Some(Copier::run(b, &mut edit));
    }
    None
}

/// Whether an instruction leaves the value at this address as it was.
fn is_reading(i: &Inst) -> bool {
    match i.op {
        Op::Load | Op::RayQueryGet | Op::HitObjectGet | Op::ReorderThread => true,
        Op::HitObject => HitStep::from_bits(i.data).is_reading(),
        _ => false,
    }
}

/// Whether one variable has nothing but the value that these two instructions copy from the other one,
/// and the other one keeps it until nobody reads the first any more.
///
/// This is how a function gets a value that it only looks at.
fn is_only_read(m: &Memory, [store, load]: [InstId; 2], [to, from]: [InstId; 2]) -> bool {
    let (b, p) = (m.b, &m.places);
    // In a loop between them the first round could change what the next one copies.
    if !p.encloses(b, load, store, true) {
        return false;
    }
    let mut last = p.at[store];
    for i in m.accesses(to).into_iter().filter(|&i| i != store) {
        let is_behind = p.at[i] > p.at[store] && p.encloses(b, store, i, false);
        if !is_behind || !is_reading(&b.insts[i]) {
            return false;
        }
        last = last.max(p.at[i]);
    }
    // A change after the last use counts only if a loop leads back to a use without the copy between them.
    let mut changes = m.accesses(from).into_iter();
    changes.all(|i| {
        let at = p.at[i];
        is_reading(&b.insts[i])
            || at < p.at[load]
            || at > last && (p.encloses(b, store, i, true) || !p.encloses(b, store, i, false))
    })
}

struct Join {
    moved: [InstId; 2],
    keep: ValueId,
    /// Everything that uses it comes after the other one.
    drop: ValueId,
    /// The instructions that lead from a variable to `keep`, when that is an address that has to be known earlier than it was.
    way: List<InstId>,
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
            Some(v) if v == self.drop => {
                let way = core::mem::take(&mut self.way);
                for &id in &way {
                    c.copy(id, self);
                }
                if !way.is_empty() {
                    let new = c.val(Val::value(self.keep), self);
                    c.map(self.drop, new);
                }
                true
            }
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
    while let Type::Array { elem, .. } | Type::LateArray { elem, .. } = m.types.get(t) {
        t = elem;
    }
    matches!(m.types.get(t), Type::Struct(_)) && holds_object(m, t)
}

/// Reports the first copy in a function, and structs that are still variables although no target has them in structs.
fn check(m: &Module<Mono>, f: &Func<Mono>, diags: &mut Diags) {
    let b = &f.body;
    let mut found = None;
    for i in b.walk() {
        let i = &b.insts[i];
        let mut results = i.results.iter().map(|v| b.values[v]);
        let problem = results.find_map(|t| match m.types.get(t) {
            Type::Ptr { to, .. } if i.op == Op::Var && is_mixed(m, to) => Some(IN_STRUCT),
            Type::Ptr { .. } => None,
            _ => holds_object(m, t).then_some(COPIED),
        });
        let Some(problem) = problem else {
            continue;
        };
        // What chooses between two values says more than the place where the first of them is read.
        let is_read = i.op == Op::Load;
        if found.is_none() || !is_read {
            // A value that goes to two places is read once, so the second place is where it gets copied.
            let is_used = |j: &&InstId| {
                b.args(**j)
                    .iter()
                    .any(|a| a.as_value() == i.results.first())
            };
            let second = b.order.as_slice().iter().filter(is_used).nth(1);
            let loc = second
                .filter(|_| is_read)
                .map_or(i.loc, |&j| b.insts[j].loc);
            found = Some((loc, problem));
        }
        if !is_read {
            break;
        }
    }
    if let Some((loc, (what, help))) = found {
        let span = match loc {
            slag_base::Loc::NONE => f.span,
            loc => Span::at(loc, 1),
        };
        diags.push(Diag::unsupported(span, what, help));
    }
}

const COPIED: (&str, &str) = (
    "copies of a ray query or a hit object",
    "use one variable, and pass it to functions as 'inout'",
);
const IN_STRUCT: (&str, &str) = (
    "ray queries and hit objects in 'static' structs and in arrays of structs",
    "declare each of them as a variable of its own",
);
