//! Code of the target that meets a `static` variable with a resource in it.
//!
//! No target can keep a resource in a variable, so upstream gives every function what it uses as an argument.
//! Nobody can do that for a function whose code the program itself has written, and upstream refuses those.
//! The same programs are refused here, so that a program which both compilers take means the same.

use crate::facts::{Tables, split};
use crate::statics::{global_of, is_kept, reaching};
use slag_base::{Diag, Diags, List, Names, Set, Span, Table, text};
use slag_ir::*;

type Defs = Table<ValueId, Option<InstId>>;

/// Looks at all functions before any call is replaced by a body.
pub fn refuse(m: &mut Module<Mono>, order: &[FuncId], names: &Names, diags: &mut Diags) {
    let (t, funcs) = split(m);
    if !t.globals.ids().any(|g| is_kept(&t, g)) {
        return;
    }
    let has_text = |f: FuncId| funcs[f].body.insts.iter().any(|(_, i)| i.op.is_native());
    let bodies: List<(FuncId, Defs)> = order
        .iter()
        .map(|&f| (f, funcs[f].body.definitions()))
        .collect();
    let mut has_code: Table<FuncId, bool> = funcs.ids().map(|_| false).collect();
    for &f in order {
        let mut insts = funcs[f].body.insts.iter();
        has_code[f] = insts.any(|(_, i)| match i.op {
            Op::Call => has_code[FuncId(i.data)],
            op => op.is_foreign(),
        });
    }

    let mut changed: Set<GlobalId> = Set::new();
    for (f, defs) in &bodies {
        let b = &funcs[*f].body;
        for (id, _) in b.insts.iter().filter(|(_, i)| i.op == Op::Store) {
            let &[place, value] = b.args(id) else {
                continue;
            };
            let Some(g) = global_of(&t, place).filter(|&g| is_kept(&t, g)) else {
                continue;
            };
            let made = value.as_value().and_then(|v| defs[v]);
            let made = made.filter(|&d| b.insts[d].op == Op::Call);
            let made = made.map(|d| FuncId(b.insts[d].data));
            // The function that computes an initial value stands where the variable does.
            let Some(made) = made.filter(|&f| funcs[f].span == t.globals[g].span) else {
                changed.insert(g);
                continue;
            };
            if has_code[made] {
                let name = names.get(t.globals[g].name);
                let what = text!(
                    "the value of '{name}' comes from code of the target, so nobody knows whether each entry point may run it"
                );
                diags.push(
                    Diag::error(56013, t.globals[g].span, what)
                        .help("set the variable at the start of the entry point"),
                );
            }
        }
    }

    let users = reaching(&t, funcs, order, |g| changed.contains(&g));
    for &f in order.iter().filter(|&&f| users[f] && has_text(f)) {
        let name = names.get(funcs[f].name);
        let what = text!(
            "'{name}' is code of the target, so it cannot use a static variable that holds a resource"
        );
        diags.push(
            Diag::error(56014, funcs[f].span, what)
                .help("make the resource a parameter, and write '$0' for it in the code"),
        );
    }
    for (f, defs) in &bodies {
        let b = &funcs[*f].body;
        for (id, i) in b.insts.iter() {
            let is_text = i.op.is_foreign() || i.op == Op::Call && has_text(FuncId(i.data));
            if !is_text {
                continue;
            }
            let place = |v: &Val| {
                let v = without_casts(b, defs, *v);
                global_of(&t, v).or_else(|| copied(&t, b, defs, v))
            };
            let mut places = b.args(id).iter().filter_map(place);
            if places.any(|g| is_kept(&t, g)) {
                let what = "code of the target gets the address of a static variable that holds a resource";
                diags.push(Diag::error(56009, Span::at(i.loc, 1), what).help(
                    "copy the resource into a variable of the function, and pass that by value",
                ));
            }
        }
    }
}

/// The address before it became one that the program can write down.
fn without_casts(b: &Body<Mono>, defs: &Defs, mut v: Val) -> Val {
    while let Some(d) = v.as_value().and_then(|v| defs[v])
        && b.insts[d].op == Op::PtrCast
    {
        v = b.args(d)[0];
    }
    v
}

/// The global that an argument for `inout` is a copy of. The copy gets its value right before the call.
fn copied(t: &Tables, b: &Body<Mono>, defs: &Defs, v: Val) -> Option<GlobalId> {
    let var = defs[v.as_value()?]?;
    if b.insts[var].op != Op::Var {
        return None;
    }
    let mut stores = b.insts.iter().filter(|(_, i)| i.op == Op::Store);
    let (store, _) = stores.find(|(id, _)| b.args(*id)[0] == v)?;
    let load = defs[b.args(store)[1].as_value()?]?;
    match b.insts[load].op {
        Op::Load => global_of(t, b.args(load)[0]),
        _ => None,
    }
}
