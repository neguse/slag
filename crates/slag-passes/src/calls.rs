//! Which functions call which, and putting functions in the place of their calls.

use crate::facts::{Facts, Tables, split};
use crate::pointers;
use slag_base::{Diag, Diags, List, Loc, Names, Set, Span, Table, text};
use slag_ir::*;

/// How many constructs may contain each other. The passes, emitters and compilers of targets recurse over them.
pub const DEPTH: usize = 250;

/// How many calls of a circle are shown with the one that closes it.
const MOST_CALLS: usize = 8;

/// The functions that entry points reach, each after all that it calls. Reports a function that reaches itself.
///
/// A module that nothing outside starts is a part of a program, and all its functions count.
pub fn callees_first<P: Expanded>(
    m: &Module<P>,
    names: &Names,
    diags: &mut Diags,
) -> Option<List<FuncId>> {
    #[derive(Clone, Copy, PartialEq)]
    enum State {
        New,
        Open,
        Done,
    }
    let mut state = Table::new();
    state.resize(m.funcs.len(), State::New);
    let mut out = List::new();
    let mut roots: List<FuncId> = m.roots();
    if roots.is_empty() {
        roots = m.funcs.ids().collect();
    }
    for root in roots {
        // Each open function with the position in its instructions, which are searched in the order of the text.
        let mut open: List<(FuncId, List<InstId>, usize)> = List::new();
        if state[root] == State::New {
            state[root] = State::Open;
            open.push((root, m.funcs[root].body.walk(), 0));
        }
        while let Some((f, order, at)) = open.last_mut() {
            let f = *f;
            let Some(&i) = order.get(*at) else {
                state[f] = State::Done;
                out.push(f);
                open.pop();
                continue;
            };
            *at += 1;
            let i = &m.funcs[f].body.insts[i];
            if !i.op.names_function() {
                continue;
            }
            let g = FuncId(i.data);
            match state[g] {
                State::New => {
                    state[g] = State::Open;
                    open.push((g, m.funcs[g].body.walk(), 0));
                }
                State::Open => {
                    let name = names.get(m.funcs[g].name);
                    let mut d = Diag::error(
                        55201,
                        Span::at(i.loc, 1),
                        text!("'{name}' calls itself, which shaders cannot do"),
                    )
                    .here("this call leads back to the function that contains it")
                    .label(m.funcs[g].span, text!("'{name}' is declared here"));
                    let from = open.iter().position(|(f, ..)| *f == g).unwrap_or(0);
                    let on_the_way = &open[from..open.len() - 1];
                    for (f, order, at) in on_the_way.iter().take(MOST_CALLS) {
                        let call = &m.funcs[*f].body.insts[order[*at - 1]];
                        d = d.label(Span::at(call.loc, 1), "and this call is on the way");
                    }
                    diags.push(d.help(
                        "replace the recursion by a loop, with an array as the stack if it needs one",
                    ));
                    return None;
                }
                State::Done => {}
            }
        }
    }
    Some(out)
}

/// The functions for which something holds, and those that lead to one of them by a call. `order` has callees first.
pub fn reaching<P: Phase>(
    funcs: &Table<FuncId, Func<P>>,
    order: &[FuncId],
    holds: impl Fn(&Func<P>) -> bool,
) -> Table<FuncId, bool> {
    let mut found: Table<FuncId, bool> = funcs.ids().map(|_| false).collect();
    for &f in order {
        let b = &funcs[f].body;
        let mut all = b.order.as_slice().iter().map(|&i| &b.insts[i]);
        let calls = all.any(|i| i.op.names_function() && found[FuncId(i.data)]);
        found[f] = calls || holds(&funcs[f]);
    }
    found
}

/// The same for functions that have one of some instructions.
pub fn reaching_ops<P: Phase>(
    funcs: &Table<FuncId, Func<P>>,
    order: &[FuncId],
    ops: &[Op],
) -> Table<FuncId, bool> {
    reaching(funcs, order, |f| {
        let mut all = f.body.order.as_slice().iter();
        all.any(|&i| ops.contains(&f.body.insts[i].op))
    })
}

/// Whether an operand is the address of a whole variable or a parameter.
fn is_whole<P: Phase>(b: &Body<P>, defs: &Table<ValueId, Option<InstId>>, v: Val) -> bool {
    v.as_value()
        .is_some_and(|v| defs[v].is_none_or(|d| b.insts[d].op == Op::Var))
}

/// Gives every `out` and `inout` argument a variable of its own, unless it is one already.
///
/// This is what the source language says: the value is copied in and copied back.
/// Afterwards a pointer argument is the address of a whole variable, or belongs to a parameter that is a reference.
///
/// A function that takes the place of its calls because of pointers gets the variable itself.
/// It can give the address of a parameter away, and the copy would hide what the program writes there after the call.
pub fn copy_arguments(m: &mut Module<Mono>) {
    let modes = modes_of(m);
    let follows = |f| pointers::wants_inlining(m, f);
    let mut following: Table<FuncId, bool> = m.funcs.ids().map(follows).collect();
    if following.iter().any(|(_, f)| *f) && !pointers::are_needed(m) {
        following = m.funcs.ids().map(|_| false).collect();
    }
    let (mut t, funcs) = split(m);
    for (_, f) in funcs.iter_mut() {
        let defs = f.body.definitions();
        let is_own = |t: &Tables, b: &Body<Mono>, v: Val| {
            let ty = v.as_value().map(|v| t.types.get(b.values[v]));
            matches!(
                ty,
                Some(Type::Ptr {
                    space: Space::Local,
                    ..
                })
            )
        };
        let is_copied = |t: &Tables, b: &Body<Mono>, (g, mode): (FuncId, Mode), v: Val| {
            matches!(mode, Mode::Out | Mode::InOut)
                && !is_whole(b, &defs, v)
                && !(following[g] && is_own(t, b, v))
        };
        copy_arguments_in(&mut f.body, &modes, &mut t, is_copied);
    }
}

/// Gives every argument that is the address of a loop counter a variable of its own.
///
/// SPIRV-Cross declares such a counter in the head of the loop.
/// It does not see that a call in front of the loop changes the variable, and hands the first number over instead of a place, which Apple's compiler refuses.
pub fn copy_counters(m: &mut Module<Mono>, platform: &Platform) {
    if platform.lang != Lang::Spirv {
        return;
    }
    let modes = modes_of(m);
    let (mut t, funcs) = split(m);
    for (_, f) in funcs.iter_mut() {
        let b = &f.body;
        let is_number = |v: Val| {
            let ty = v.as_value().map(|v| t.types.get(b.values[v]));
            let Some(Type::Ptr { to, space }) = ty else {
                return false;
            };
            space == Space::Local && matches!(t.types.get(to), Type::Scalar(_))
        };
        let mut counters: Set<Val> = Set::new();
        for &i in b.order.as_slice() {
            if b.insts[i].op == Op::Loop {
                b.walk_from(b.insts[i].regions.at(1), |i| {
                    for v in b.args(i).iter().filter(|v| is_number(**v)) {
                        counters.insert(*v);
                    }
                });
            }
        }
        copy_arguments_in(&mut f.body, &modes, &mut t, |_, _, (_, mode), v| {
            mode != Mode::In && counters.contains(&v)
        });
    }
}

/// How each function takes its arguments.
fn modes_of<P: Expanded>(m: &Module<P>) -> Table<FuncId, List<Mode>> {
    let modes = |f: &Func<P>| f.params.iter().map(|p| p.mode).collect();
    m.funcs.iter().map(|(_, f)| modes(f)).collect()
}

fn copy_arguments_in<P: Expanded>(
    body: &mut Body<P>,
    modes: &Table<FuncId, List<Mode>>,
    t: &mut Tables,
    is_copied: impl Fn(&Tables, &Body<P>, (FuncId, Mode), Val) -> bool,
) {
    let b = &*body;
    let any = b.order.as_slice().iter().any(|&i| {
        let g = FuncId(b.insts[i].data);
        b.insts[i].op == Op::Call
            && modes[g]
                .iter()
                .zip(b.args(i))
                .any(|(mode, a)| is_copied(t, b, (g, *mode), *a))
    });
    if !any {
        return;
    }
    struct Copy<'a, 'b, C> {
        t: &'a mut Tables<'b>,
        modes: &'a Table<FuncId, List<Mode>>,
        is_copied: C,
    }
    impl<P: Expanded, C: Fn(&Tables, &Body<P>, (FuncId, Mode), Val) -> bool> Edit<P, P>
        for Copy<'_, '_, C>
    {
        fn ty(&mut self, ty: TypeId) -> TypeId {
            ty
        }
        fn constant(&mut self, c: ConstId) -> Val {
            Val::constant(c)
        }
        fn callee(&mut self, f: FuncId) -> FuncId {
            f
        }
        fn inst(&mut self, c: &mut Copier<'_, P, P>, id: InstId) -> bool {
            let i = c.src.insts[id];
            if i.op != Op::Call {
                return false;
            }
            let old = c.src.args(id);
            let mut args = c.vals(old, self);
            // The address, the variable and the type of what is in it.
            let mut back: List<(Val, Val, TypeId)> = List::new();
            let g = FuncId(i.data);
            for (k, mode) in self.modes[g].iter().enumerate() {
                if !(self.is_copied)(self.t, c.src, (g, *mode), old[k]) {
                    continue;
                }
                // Two references to one variable stay two to the same one.
                if let Some((_, var, _)) = back.iter().find(|(from, ..)| *from == args[k]) {
                    args[k] = *var;
                    continue;
                }
                let ptr = Facts::<P>::ty_of(self.t, &c.out, args[k]);
                let ty = Facts::<P>::pointee(self.t, ptr);
                let local = Facts::<P>::local(self.t, ty);
                let var = c.out.val(Op::Var, 0, &[], local);
                if *mode != Mode::Out {
                    let v = c.out.val(Op::Load, 0, &[args[k]], ty);
                    c.out.emit(Op::Store, 0, &[var, v], &[]);
                }
                back.push((args[k], var, ty));
                args[k] = var;
            }
            let results: List<TypeId> = i.results.iter().map(|v| c.src.values[v]).collect();
            let new = c.out.emit(Op::Call, i.data, &args, &results);
            c.out.set_flags(new, i.flags);
            for (to, var, ty) in back {
                let v = c.out.val(Op::Load, 0, &[var], ty);
                c.out.emit(Op::Store, 0, &[to, v], &[]);
            }
            if let Some(v) = i.results.first() {
                let new = c.out.result(new, 0);
                c.map(v, new);
            }
            true
        }
    }
    *body = Copier::run(
        b,
        &mut Copy {
            t,
            modes,
            is_copied,
        },
    );
}

/// Whether a parameter of this type leads to memory that a function cannot reach through a value.
fn is_way(types: &Types, ty: TypeId) -> bool {
    matches!(types.get(ty), Type::Ptr { space, .. } if !space.is_device())
}

/// Whether values of the type have any content.
pub fn has_data<P: Expanded>(m: &Module<P>, ty: TypeId) -> bool {
    match m.types.get(ty) {
        Type::Struct(s) => m.structs[s].fields.iter().any(|f| has_data(m, f.ty)),
        Type::Array { elem, len, .. } => len != 0 && has_data(m, elem),
        Type::LateArray { elem, .. } => has_data(m, elem),
        _ => true,
    }
}

/// Whether a function has to know what a pointer that it gets leads to.
///
/// Nothing can be read or written through the address of an empty value, so such a one is no reason against `[noinline]`.
fn follows<P: Expanded>(m: &Module<P>, f: FuncId, ty: TypeId) -> bool {
    is_way(&m.types, ty)
        && (m.funcs[f].inline != Inline::Never
            || !matches!(m.types.get(ty), Type::Ptr { to, .. } if !has_data(m, to)))
}

/// Whether a function gives the caller a place, such as a `ref` accessor that gives a part of `this`.
///
/// Only the caller knows which variable that is, and few targets have a type for its address.
pub fn gives_place<P: Expanded>(m: &Module<P>, f: FuncId) -> bool {
    is_way(&m.types, m.funcs[f].result)
}

/// Whether an operand may be the address of something else than a whole variable, when some parameters may.
fn is_part<P: Phase>(
    b: &Body<P>,
    defs: &Table<ValueId, Option<InstId>>,
    partial: &List<bool>,
    v: Val,
) -> bool {
    let mut params = b.params().iter().zip(partial.iter());
    !is_whole(b, defs, v) || params.any(|(p, partial)| *partial && Val::value(p) == v)
}

/// The parameters of every function that some call gives the address of a part of a variable.
///
/// A function passes such an address on to those that it calls, so callers come before what they call.
fn partial_arguments<P: Expanded>(m: &Module<P>, order: &[FuncId]) -> Table<FuncId, List<bool>> {
    let none = |(_, f): (FuncId, &Func<P>)| f.body.params().iter().map(|_| false).collect();
    let mut all: Table<FuncId, List<bool>> = m.funcs.iter().map(none).collect();
    for &f in order.iter().rev() {
        let b = &m.funcs[f].body;
        let defs = b.definitions();
        for &i in b.order.as_slice() {
            if b.insts[i].op != Op::Call {
                continue;
            }
            let g = FuncId(b.insts[i].data);
            let params = &m.funcs[g].body;
            for (k, (p, &a)) in params.params().iter().zip(b.args(i)).enumerate() {
                if follows(m, g, params.values[p]) && is_part(b, &defs, &all[f], a) {
                    all[g][k] = true;
                }
            }
        }
    }
    all
}

/// The functions that some call gives one variable through two parameters, and that write to one of the two.
///
/// WGSL refuses such calls, and in HLSL and GLSL each parameter is a copy, which hides what is written to the other one.
/// `order` has callees first.
pub fn sharing<P: Expanded>(m: &Module<P>, order: &[FuncId]) -> Set<FuncId> {
    let written = written_arguments(m, order);
    let none = |(_, f): (FuncId, &Func<P>)| f.body.params().iter().map(|_| false).collect();
    // The parameters whose variable may be that of another parameter as well.
    let mut twice: Table<FuncId, List<bool>> = m.funcs.iter().map(none).collect();
    let mut found = Set::new();
    for &f in order.iter().rev() {
        let b = &m.funcs[f].body;
        let is_twice = |v: Val| {
            let mut params = b.params().iter().zip(twice[f].iter());
            params.any(|(p, twice)| *twice && Val::value(p) == v)
        };
        let mut pairs: List<(FuncId, usize, usize)> = List::new();
        for &i in b.order.as_slice() {
            if b.insts[i].op != Op::Call {
                continue;
            }
            let args = b.args(i).iter().enumerate();
            let ways = args.filter(|(_, a)| {
                let ty = a.as_value().map(|v| b.values[v]);
                ty.is_some_and(|ty| is_way(&m.types, ty))
            });
            let ways: List<(usize, Val)> = ways.map(|(k, &a)| (k, a)).collect();
            for (at, &(j, x)) in ways.iter().enumerate() {
                for &(k, y) in &ways[at + 1..] {
                    if x == y || is_twice(x) && is_twice(y) {
                        pairs.push((FuncId(b.insts[i].data), j, k));
                    }
                }
            }
        }
        for (g, j, k) in pairs {
            (twice[g][j], twice[g][k]) = (true, true);
            if written[g][j] || written[g][k] {
                found.insert(g);
            }
        }
    }
    found
}

/// The parameters through which every function writes, itself or in those that it calls.
fn written_arguments<P: Expanded>(m: &Module<P>, order: &[FuncId]) -> Table<FuncId, List<bool>> {
    let none = |(_, f): (FuncId, &Func<P>)| f.body.params().iter().map(|_| false).collect();
    let mut all: Table<FuncId, List<bool>> = m.funcs.iter().map(none).collect();
    for &f in order {
        let b = &m.funcs[f].body;
        // The parameter that an address starts from.
        let mut from: Table<ValueId, Option<usize>> = Table::new();
        from.resize(b.values.len(), None);
        for (k, p) in b.params().iter().enumerate() {
            from[p] = Some(k);
        }
        let mut written: List<bool> = b.params().iter().map(|_| false).collect();
        for i in b.walk() {
            let inst = &b.insts[i];
            let args = b.args(i);
            let origin = |v: &Val| v.as_value().and_then(|v| from[v]);
            match inst.op {
                Op::FieldPtr | Op::ElemPtr => {
                    let k = origin(&args[0]);
                    from[inst.results.at(0)] = k;
                }
                Op::Call => {
                    for (a, writes) in args.iter().zip(all[FuncId(inst.data)].iter()) {
                        if let Some(k) = origin(a).filter(|_| *writes) {
                            written[k] = true;
                        }
                    }
                }
                op if op.effect() == Effect::Reads || op.effect() == Effect::Pure => {}
                _ => {
                    for k in args.iter().filter_map(origin) {
                        written[k] = true;
                    }
                }
            }
        }
        all[f] = written;
    }
    all
}

/// Whether a body is not much longer than its call: a few instructions without branches.
///
/// In place of the call they say more than the name of a function that the source does not have.
pub fn is_short<P: Phase>(body: &Body<P>) -> bool {
    const MOST: usize = 6;
    let insts = body.insts_of(body.root);
    insts.len() <= MOST && insts.iter().all(|&i| body.insts[i].regions.is_empty())
}

/// Whether a function takes the place of its calls for every target.
///
/// The program can ask for it, and the short ones of the library are only other ways to write one instruction.
pub fn takes_place<P: Phase>(f: &Func<P>) -> bool {
    f.inline == Inline::Always || f.inline == Inline::Small && is_short(&f.body)
}

/// Puts the bodies of functions in the place of their calls.
///
/// `wanted` chooses functions. A call that passes an address other than that of a whole variable is always replaced,
/// because no target has a type for all addresses.
///
/// A chain of functions that call the next one twice doubles the program each time, so this stops where the room ends.
pub fn inline<P: Expanded>(
    m: &mut Module<P>,
    order: &[FuncId],
    room: &mut Room,
    diags: &mut Diags,
    wanted: impl Fn(&Module<P>, FuncId) -> bool,
) -> Option<()> {
    let wanted: Table<FuncId, bool> = m.funcs.ids().map(|f| wanted(m, f)).collect();
    let partial = partial_arguments(m, order);
    let most = room.insts(Room::MOST);
    let mut size = 0;
    for &f in order {
        let b = &m.funcs[f].body;
        let defs = b.definitions();
        let mut here: Table<InstId, bool> = Table::new();
        here.resize(b.insts.len(), false);
        let mut any = false;
        let mut total = b.insts.len();
        for &i in b.order.as_slice() {
            if b.insts[i].op != Op::Call {
                continue;
            }
            let g = FuncId(b.insts[i].data);
            let params = &m.funcs[g].body;
            let mut pointers = params.params().iter().zip(b.args(i));
            let pointers = pointers.any(|(p, &a)| {
                follows(m, g, params.values[p]) && is_part(b, &defs, &partial[f], a)
            });
            here[i] = wanted[g] || pointers;
            any |= here[i];
            total += if here[i] { params.insts.len() } else { 0 };
        }
        if any && size + total < most {
            let (mut tables, funcs) = split(m);
            let new = Copier::run(
                &funcs[f].body,
                &mut Inliner {
                    t: &mut tables,
                    funcs,
                    here: &here,
                },
            );
            funcs[f].body = new;
        }
        size += total;
        let span = m.funcs[f].span;
        if size >= most {
            let what =
                "the program becomes too large when its functions are put in place of their calls";
            let help = "call fewer functions that take resources or are marked '[ForceInline]'";
            let why = Diag::error(55204, span, what).help(help);
            room.refuse(Room::MOST, diags, why);
            return None;
        }
        if m.funcs[f].body.depth() > DEPTH {
            diags.push(too_deep(span));
            return None;
        }
    }
    Some(())
}

/// Refuses instructions that call a function for each number of a matrix, when only a copy of it in its caller could run.
pub fn refuse_callbacks<P: Expanded>(
    m: &Module<P>,
    order: &[FuncId],
    diags: &mut Diags,
    needs_copy: impl Fn(&Module<P>, FuncId) -> bool,
) {
    for &f in order {
        let b = &m.funcs[f].body;
        for i in b.walk() {
            let i = &b.insts[i];
            if i.op != Op::Call && i.op.names_function() && needs_copy(m, FuncId(i.data)) {
                let what = "a function for the numbers of a cooperative matrix that uses something which only the function around it has";
                diags.push(Diag::unsupported(
                    Span::at(i.loc, 1),
                    what,
                    "pass what it needs as a parameter",
                ));
            }
        }
    }
}

/// The report for a function whose statements contain each other too often.
pub fn too_deep(span: Span) -> Diag {
    Diag::error(
        55204,
        span,
        text!("more than {DEPTH} statements contain each other in this function"),
    )
    .here("counted with the functions that it calls")
    .help("move inner statements into a function of their own, or use a 'switch' for a long chain of 'else if'")
}

/// Copies a body and replaces some calls by the bodies of their functions.
struct Inliner<'a, 'b, P: Expanded> {
    t: &'a mut Tables<'b>,
    funcs: &'a Table<FuncId, Func<P>>,
    here: &'a Table<InstId, bool>,
}

impl<P: Expanded> Edit<P, P> for Inliner<'_, '_, P> {
    fn ty(&mut self, ty: TypeId) -> TypeId {
        ty
    }
    fn constant(&mut self, c: ConstId) -> Val {
        Val::constant(c)
    }
    fn callee(&mut self, f: FuncId) -> FuncId {
        f
    }
    fn inst(&mut self, c: &mut Copier<'_, P, P>, id: InstId) -> bool {
        if !self.here[id] {
            return false;
        }
        let i = c.src.insts[id];
        let args = c.vals(c.src.args(id), self);
        let before = c.out.body().values.len();
        let result = expand(
            self.t,
            &self.funcs[FuncId(i.data)],
            &mut c.out,
            &args,
            i.loc,
        );
        if let Some(v) = i.results.first() {
            // A function that never returns gives no value, and nothing after it runs.
            let ty = c.src.values[v];
            let new = result.unwrap_or_else(|| Facts::<P>::undef(self.t, ty));
            // The variable of the caller says more about a value than that of the function that has made it.
            if new.as_value().is_some_and(|v| v.0 as usize >= before)
                && let Some(&name) = c.src.names.get(&v)
            {
                c.out.name(new, name);
            }
            c.map(v, new);
        }
        true
    }
}

/// Appends the body of a function and gives its result.
pub fn expand<P: Expanded>(
    t: &mut Tables<'_>,
    f: &Func<P>,
    out: &mut Builder<P>,
    args: &[Val],
    loc: Loc,
) -> Option<Val> {
    let b = &f.body;
    // The code runs straight to its end when only the last instruction returns.
    let last = b.terminator(b.root);
    let straight = b
        .order
        .as_slice()
        .iter()
        .all(|&i| b.insts[i].op != Op::Return || Some(i) == last);
    out.loc = loc;
    let void = matches!(t.types.get(f.result), Type::Void);
    let block = (!straight).then(|| {
        let results: &[TypeId] = if void { &[] } else { &[f.result] };
        let i = out.begin(Op::Block, 0, &[], 1, results);
        out.open(i, 0, &[]);
        i
    });
    let taken = core::mem::replace(out, Builder::new(&[]));
    let mut inner = Copier::new(b, taken);
    inner.keeps_names = f.inline != Inline::Small;
    // The user knows this call, and not the one for which the function was made.
    inner.place = f.span.is_unknown().then_some(loc);
    for (p, &a) in b.params().iter().zip(args) {
        inner.map(p, a);
    }
    let mut edit = Expansion {
        t,
        block,
        result: None,
    };
    inner.region_insts(b.root, &mut edit);
    let result = edit.result;
    *out = inner.out;
    match block {
        Some(i) => {
            out.close();
            (!void).then(|| out.result(i, 0))
        }
        None => result,
    }
}

/// Copies a step from an address to a part of it when the new address may point into other memory than the old one.
pub fn step_in_other_memory<P: Expanded>(
    t: &mut Tables<'_>,
    c: &mut Copier<'_, P, P>,
    id: InstId,
    args: &[Val],
) -> bool {
    let i = c.src.insts[id];
    let old = i.results.at(0);
    let base = Facts::<P>::ty_of(t, &c.out, args[0]);
    let (Type::Ptr { space, .. }, Type::Ptr { to, .. }) =
        (t.types.get(base), t.types.get(c.src.values[old]))
    else {
        return false;
    };
    let ty = t.types.ptr(to, space);
    let new = c.out.val(i.op, i.data, args, ty);
    c.map(old, new);
    true
}

/// Copies the body of a function into its caller.
struct Expansion<'a, 'b> {
    t: &'a mut Tables<'b>,
    /// What a `return` leaves, if it is not simply the end.
    block: Option<InstId>,
    result: Option<Val>,
}

impl<P: Expanded> Edit<P, P> for Expansion<'_, '_> {
    fn ty(&mut self, ty: TypeId) -> TypeId {
        ty
    }
    fn constant(&mut self, c: ConstId) -> Val {
        Val::constant(c)
    }
    fn callee(&mut self, f: FuncId) -> FuncId {
        f
    }
    fn inst(&mut self, c: &mut Copier<'_, P, P>, id: InstId) -> bool {
        let i = c.src.insts[id];
        match i.op {
            Op::Return => {
                let args = c.vals(c.src.args(id), self);
                match self.block {
                    Some(b) => c.out.jump(Op::Break, b, &args),
                    None => self.result = args.first().copied(),
                }
                true
            }
            Op::FieldPtr | Op::ElemPtr => {
                // The argument may point into other memory than the type of the parameter says.
                let args = c.vals(c.src.args(id), self);
                step_in_other_memory(self.t, c, id, &args)
            }
            _ => false,
        }
    }
}
