//! The variables of GLSL that the stages of ray tracing exchange.
//!
//! The source names them by a number, which it can also hand to a function. Every target has to know the variable itself.
//! Direct3D has no such variables, so there they become parameters of the entry point.

use crate::facts::{Facts, Tables, split};
use crate::statics::{Locals, users_of};
use crate::{calls, clean, literals, shown};
use slag_base::{Code, Diag, Diags, List, Loc, Map, Names, Set, Severity, Span, Text, text};
use slag_ir::*;

const MISPLACED: Code = Code::own(507);

/// Finds out which variables the program means, and reports those that a stage cannot have.
///
/// If `shown` has the platform, a debugger shows those that become variables of an entry point.
pub fn settle(
    m: &mut Module<Mono>,
    platform: &Platform,
    shown: Option<&Platform>,
    room: &mut Room,
    names: &Names,
    diags: &mut Diags,
) -> Option<()> {
    find(m, room, names, diags)?;
    let is_d3d = platform.lang.is_d3d();
    let is_bare = |(_, f): (FuncId, &Func<Mono>)| names_no_attributes(&f.body);
    let has_reports = is_d3d && m.funcs.iter().any(is_bare);
    if !has_reports && !m.globals.iter().any(|(_, g)| is_exchanged(g)) {
        return Some(());
    }
    let before = diags.errors();
    for (_, e) in m.entries.iter() {
        check(m, e, names, diags);
    }
    if diags.errors() != before {
        return None;
    }
    if is_d3d {
        make_params(m, shown, room, names, diags)?;
    }
    Some(())
}

/// Whether a function reports hits as GLSL does. The attributes are in a variable then, which the instruction does not name.
fn names_no_attributes(b: &Body<Mono>) -> bool {
    let mut all = b.order.as_slice().iter().map(|&i| &b.insts[i]);
    all.any(|i| i.op == Op::ReportHit && i.args.len() == 2)
}

/// Whether the source has declared a variable for what stages exchange.
pub fn is_exchanged(g: &Global) -> bool {
    g.kind == GlobalKind::Static && stages(g.space).is_some()
}

/// The stages that can have a variable in this memory. `None` for memory that is not for rays.
fn stages(space: Space) -> Option<&'static [Stage]> {
    use Stage::*;
    Some(match space {
        Space::RayPayload | Space::HitObjectAttribute => &[RayGeneration, ClosestHit, Miss],
        Space::RayPayloadIn => &[AnyHit, ClosestHit, Miss],
        Space::CallableData => &[RayGeneration, ClosestHit, Miss, Callable],
        Space::CallableDataIn => &[Callable],
        Space::HitAttribute => &[Intersection, AnyHit, ClosestHit],
        _ => return None,
    })
}

/// What the variables in this memory hold.
fn content(space: Space) -> &'static str {
    match space {
        Space::RayPayload => "the payload of a ray",
        Space::RayPayloadIn => "the payload that a shader gets from its ray",
        Space::CallableData => "the data for a callable shader",
        Space::CallableDataIn => "the data that a callable shader gets",
        Space::HitAttribute => "the attributes of a hit",
        _ => "the attributes of a hit object",
    }
}

/// Puts the variables in the place of their numbers.
fn find(m: &mut Module<Mono>, room: &mut Room, names: &Names, diags: &mut Diags) -> Option<()> {
    let is_number = |b: &Body<Mono>, i: InstId| b.insts[i].op == Op::Exchanged;
    let has_number = |b: &Body<Mono>| b.order.as_slice().iter().any(|&i| is_number(b, i));
    if !m.funcs.iter().any(|(_, f)| has_number(&f.body)) {
        return Some(());
    }
    let order = calls::callees_first(m, names, diags)?;
    // Only in the place of its call does a function know the number that it gets.
    let wanted = literals::users_of(m, &order, |b, i| 0..is_number(b, i) as usize);
    calls::copy_arguments(m);
    calls::inline(m, &order, room, diags, |_, f| wanted[f])?;
    let before = diags.errors();
    for f in calls::callees_first(m, names, diags)? {
        if !has_number(&m.funcs[f].body) {
            continue;
        }
        let (mut t, funcs) = split(m);
        clean(&mut funcs[f].body, &mut t);
        let b = &m.funcs[f].body;
        let mut found: Map<InstId, GlobalId> = Map::new();
        for &i in b.order.as_slice().iter().filter(|&&i| is_number(b, i)) {
            let at = Span::at(b.insts[i].loc, 1);
            let space = Space::from_bits(b.insts[i].data);
            match variable(m, space, b.args(i)[0]) {
                Ok(g) => _ = found.insert(i, g),
                Err(None) => diags.push(
                    Diag::error(40013, at, "the number of the variable that other shaders get has to be known when the program is compiled")
                        .help("write the number itself, or call the function once for each variable"),
                ),
                Err(Some(n)) => diags.push(
                    Diag::error(39999, at, text!("no variable at location {n} holds {}", content(space)))
                        .help(text!("declare one outside of functions, as in `layout(location = {n}) {} vec4 name;`", word(space))),
                ),
            }
        }
        let new = Copier::run(
            &m.funcs[f].body,
            &mut Known {
                consts: &mut m.consts,
                found,
            },
        );
        m.funcs[f].body = new;
    }
    (diags.errors() == before).then_some(())
}

/// The word that declares a variable for what goes out.
fn word(space: Space) -> &'static str {
    match space {
        Space::RayPayload => "rayPayloadEXT",
        Space::CallableData => "callableDataEXT",
        _ => "hitObjectAttributeNV",
    }
}

/// The variable with a number, or the number that no variable has. A shader can also hand on what it has received.
fn variable(m: &Module<Mono>, space: Space, number: Val) -> Result<GlobalId, Option<u32>> {
    let received = match space {
        Space::RayPayload => Space::RayPayloadIn,
        Space::CallableData => Space::CallableDataIn,
        s => s,
    };
    let number = match number.as_const().map(|c| m.consts.get(c)) {
        Some(Const::Scalar(_, bits)) => *bits as u32,
        Some(Const::Zero(_)) => 0,
        _ => return Err(None),
    };
    let mut all = m
        .globals
        .iter()
        .filter(|(_, g)| is_exchanged(g) && (g.space == space || g.space == received));
    let found = all.find(|(_, g)| g.io.is_some_and(|io| io.location == Some(number)));
    found.map(|(id, _)| id).ok_or(Some(number))
}

/// Copies a function and puts variables in the place of their numbers.
struct Known<'a> {
    consts: &'a mut Consts,
    found: Map<InstId, GlobalId>,
}

impl Edit<Mono, Mono> for Known<'_> {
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
        let Some(&g) = self.found.get(&id) else {
            return false;
        };
        let place = Val::constant(self.consts.add(Const::Global(g)));
        c.map(c.src.insts[id].results.at(0), place);
        true
    }
}

/// Reports the variables that a shader uses although its stage has none, and those of which it can have only one.
fn check(m: &Module<Mono>, e: &EntryPoint, names: &Names, diags: &mut Diags) {
    let mut first: Map<Space, (GlobalId, Loc)> = Map::new();
    for (g, at) in used(m, e.func) {
        let own = &m.globals[g];
        let (Some(stages), true) = (stages(own.space), is_exchanged(own)) else {
            continue;
        };
        let (name, at) = (names.get(own.name), Span::at(at, 1));
        let error = |what: slag_base::Text| Diag::new(Severity::Error, MISPLACED, at, what);
        if !stages.contains(&e.stage) {
            let what = text!(
                "'{name}' holds {}, which {} cannot use",
                content(own.space),
                e.stage.title()
            );
            let of = Text::joined(stages.iter().map(|s| s.name()), ", ");
            diags.push(
                error(what)
                    .here(text!("'{name}' is used here"))
                    .label(own.span, "it is declared here")
                    .help(text!("use it only in shaders of these stages: {of}")),
            );
            continue;
        }
        if !own.space.is_received() && own.space != Space::HitAttribute {
            continue;
        }
        match first.get(&own.space) {
            None => _ = first.insert(own.space, (g, at.start)),
            Some((other, before)) => {
                let what = text!(
                    "a shader can have only one variable for {}",
                    content(own.space)
                );
                diags.push(
                    error(what)
                        .here(text!("'{name}' is used here"))
                        .label(
                            Span::at(*before, 1),
                            text!("'{}' is used here", names.get(m.globals[*other].name)),
                        )
                        .help("put everything into one struct"),
                );
            }
        }
    }
}

/// The variables outside of functions that a function uses by itself or through others, each with the first place.
pub(crate) fn used(m: &Module<Mono>, entry: FuncId) -> List<(GlobalId, Loc)> {
    let (mut funcs, mut globals) = (Set::new(), Set::new());
    let mut out = List::new();
    let mut open = List::from([entry]);
    while let Some(f) = open.pop() {
        if !funcs.insert(f) {
            continue;
        }
        let b = &m.funcs[f].body;
        for i in b.walk() {
            if b.insts[i].op.names_function() {
                open.push(FuncId(b.insts[i].data));
            }
            for v in b.args(i) {
                if let Some(Const::Global(g)) = v.as_const().map(|c| m.consts.get(c))
                    && globals.insert(*g)
                {
                    out.push((*g, b.insts[i].loc));
                }
            }
        }
    }
    out
}

/// Gives the entry points parameters for what they receive, and variables of their own for what they send.
fn make_params(
    m: &mut Module<Mono>,
    shown: Option<&Platform>,
    room: &mut Room,
    names: &Names,
    diags: &mut Diags,
) -> Option<()> {
    let order = calls::callees_first(m, names, diags)?;
    // Only the entry point has its parameters, so it has to contain everything that works on them.
    let users = users_of(m, &order, |t, g| is_exchanged(&t.globals[g]));
    let reports = calls::reaching(&m.funcs, &order, |f| names_no_attributes(&f.body));
    calls::copy_arguments(m);
    calls::inline(m, &order, room, diags, |_, f| users[f] || reports[f])?;
    let entries: List<EntryId> = m.entries.ids().collect();
    for e in entries {
        let (func, stage) = (m.entries[e].func, m.entries[e].stage);
        let mut mine: List<GlobalId> = used(m, func).iter().map(|(g, _)| *g).collect();
        mine.retain(|g| is_exchanged(&m.globals[*g]));
        if names_no_attributes(&m.funcs[func].body) {
            let of = |g: &&GlobalId| m.globals[**g].space == Space::HitAttribute;
            let from = mine.iter().find(of).copied();
            let (mut t, funcs) = split(m);
            let mut edit = Reports { t: &mut t, from };
            // Another entry point can have the same function with another variable.
            let f = Func {
                body: Copier::run(&funcs[func].body, &mut edit),
                ..funcs[func].clone()
            };
            let f = funcs.push(f);
            m.entries[e].func = f;
        }
        let func = m.entries[e].func;
        if mine.is_empty() {
            continue;
        }
        mine.sort_unstable();
        let (mut t, funcs) = split(m);
        let f = funcs[func].clone();
        let mut tys: List<TypeId> = f.body.params().iter().map(|v| f.body.values[v]).collect();
        let mut params = f.params.clone();
        // The number of the parameter that each variable becomes.
        let mut places: List<Option<usize>> = List::new();
        for &g in &mine {
            let own = &t.globals[g];
            let mode = match own.space {
                Space::HitAttribute if stage != Stage::Intersection => Mode::In,
                s if s.is_received() => Mode::InOut,
                _ => {
                    places.push(None);
                    continue;
                }
            };
            places.push(Some(params.len()));
            let ty = own.ty;
            params.push(Param {
                name: own.name,
                loc: own.span.start,
                mode,
                ..Param::default()
            });
            tys.push(match mode {
                Mode::In => ty,
                _ => Facts::<Mono>::local(&mut t, ty),
            });
        }
        let mut c = Copier::new(&f.body, Builder::new(&tys));
        c.out.loc = f.span.start;
        for (k, v) in f.body.params().iter().enumerate() {
            let new = c.out.param(k);
            c.map(v, new);
        }
        let mut vars: Map<GlobalId, Val> = Map::new();
        for (&g, place) in mine.iter().zip(&places) {
            let given = place.map(|k| (c.out.param(k), params[k].mode));
            let var = match given {
                Some((v, Mode::InOut)) => v,
                _ => {
                    let Global { ty, init, .. } = t.globals[g];
                    let ty = Facts::<Mono>::local(&mut t, ty);
                    let var = shown::variable(&mut c, &t, g, ty, shown);
                    let start = given.map(|(v, _)| v).or(init.map(Val::constant));
                    if let Some(v) = start {
                        c.out.emit(Op::Store, 0, &[var, v], &[]);
                    }
                    var
                }
            };
            vars.insert(g, var);
        }
        let mut edit = Locals::with(&mut t, vars);
        c.region_insts(f.body.root, &mut edit);
        let body = c.out.finish();
        m.entries[e].func = funcs.push(Func { params, body, ..f });
    }
    // What still has its own code gets no more than the addresses of empty values, now those of an entry point.
    let far = |(f, func): (FuncId, &Func<Mono>)| {
        let b = &func.body;
        let mut given = b.params().iter();
        given.any(|v| is_far(&m.types, b.values[v])).then_some(f)
    };
    let far: List<FuncId> = m.funcs.iter().filter_map(far).collect();
    let copies = m.funcs.len()..;
    let near: Map<FuncId, FuncId> = far
        .iter()
        .zip(copies)
        .map(|(&f, k)| (f, FuncId(k as u32)))
        .collect();
    let starts: List<FuncId> = m.entries.iter().map(|(_, e)| e.func).collect();
    let (mut t, funcs) = split(m);
    let mut edit = Near { t: &mut t, near };
    for &f in &far {
        let body = Copier::run(&funcs[f].body, &mut edit);
        let copy = Func {
            body,
            ..funcs[f].clone()
        };
        funcs.push(copy);
    }
    if !far.is_empty() {
        for &f in &starts {
            funcs[f].body = Copier::run(&funcs[f].body, &mut edit);
        }
    }
    Some(())
}

/// Copies a shader whose reports of hits do not name the attributes, and names them.
struct Reports<'a, 'b> {
    t: &'a mut Tables<'b>,
    /// The variable that has them. A shader that never writes to one has none, and nobody can read them then.
    from: Option<GlobalId>,
}

impl Edit<Mono, Mono> for Reports<'_, '_> {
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
        let i = &c.src.insts[id];
        if i.op != Op::ReportHit || i.args.len() != 2 {
            return false;
        }
        let mut args = c.vals(c.src.args(id), self);
        args.push(match self.from {
            Some(g) => {
                let place = Val::constant(self.t.consts.add(Const::Global(g)));
                let ty = self.t.globals[g].ty;
                c.out.val(Op::Load, 0, &[place], ty)
            }
            None => Facts::<Mono>::uint(self.t, 0),
        });
        let result = i.results.at(0);
        let ty = c.src.values[result];
        let is_taken = c.out.val(Op::ReportHit, i.data, &args, ty);
        c.map(result, is_taken);
        true
    }
}

/// Whether a type is an address in memory that Direct3D does not have.
fn is_far(types: &Types, ty: TypeId) -> bool {
    matches!(types.get(ty), Type::Ptr { space, .. } if stages(space).is_some())
}

/// Copies a function that gets the address of a variable which an entry point has now, or calls such a one.
struct Near<'a, 'b> {
    t: &'a mut Tables<'b>,
    /// The copies of the functions that get such an address.
    near: Map<FuncId, FuncId>,
}

impl Edit<Mono, Mono> for Near<'_, '_> {
    fn ty(&mut self, ty: TypeId) -> TypeId {
        if !is_far(self.t.types, ty) {
            return ty;
        }
        let to = Facts::<Mono>::pointee(self.t, ty);
        Facts::<Mono>::local(self.t, to)
    }
    fn constant(&mut self, c: ConstId) -> Val {
        Val::constant(c)
    }
    fn callee(&mut self, f: FuncId) -> FuncId {
        self.near.get(&f).copied().unwrap_or(f)
    }
    fn inst(&mut self, _: &mut Copier<'_, Mono, Mono>, _: InstId) -> bool {
        false
    }
}
