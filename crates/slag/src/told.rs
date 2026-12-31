//! Leaves out what the passes find a second time.
//!
//! The checker follows a variable as a whole and names it when nothing sets it.
//! The passes follow each resource, so only they see that a struct was filled without its texture.
//! When the whole variable was never set, both see the same mistake.

use slag_base::{Code, Diag, Diags, List, Loc, Map, Set, Sources};
use slag_ir::{FuncId, Module, Mono};

/// Whether a message is about something that nothing has set, or not on every way.
fn is_about_unset(d: &Diag) -> bool {
    const NUMBERS: [u32; 5] = [41015, 41016, 41017, 41018, 41035];
    NUMBERS.map(Code::upstream).contains(&d.code)
}

/// The messages of the passes without the warnings about variables that `told` names already.
///
/// `m` is the program as the passes got it.
pub fn without_told<'a>(
    found: Diags,
    told: impl Iterator<Item = &'a Diag>,
    m: &Module<Mono>,
    sources: &Sources,
) -> Diags {
    if !found.iter().any(is_about_unset) {
        return found;
    }
    let line = |at: Loc| sources.place(at).map(|p| (p.source, p.line));
    let told = told.filter(|d| is_about_unset(d));
    let lines: Set<_> = told.filter_map(|d| line(d.labels[0].span.start)).collect();
    let insts = |f: FuncId| m.funcs[f].body.insts.iter().map(|(_, i)| i);
    let is_named = |f: &FuncId| insts(*f).any(|i| line(i.loc).is_some_and(|l| lines.contains(&l)));
    let (mut calls, mut called): (Map<FuncId, _>, Map<FuncId, _>) = (Map::new(), Map::new());
    for f in m.funcs.ids() {
        for i in insts(f).filter(|i| i.op.names_function()) {
            let g = FuncId(i.data);
            calls.get_or_insert_with(f, List::new).push(g);
            called.get_or_insert_with(g, List::new).push(f);
        }
    }
    // A function can return what it has not set, and whoever calls it can give that to others.
    let named = m.funcs.ids().filter(is_named).collect();
    let above = reached(named, &called);
    let mut places = Set::new();
    for &f in reached(above.iter().copied().collect(), &calls).iter() {
        // What stands in the library has the place of its first call, which can be in any function.
        if !m.funcs[f].span.is_unknown() {
            for i in insts(f) {
                places.insert(i.loc);
            }
        }
    }
    let mut out = Diags::new();
    for d in found.iter() {
        if !is_about_unset(d) || !places.contains(&d.labels[0].span.start) {
            out.push(d.clone());
        }
    }
    out
}

/// The functions to which some way leads from the given ones.
fn reached(mut open: List<FuncId>, ways: &Map<FuncId, List<FuncId>>) -> Set<FuncId> {
    let mut seen = Set::new();
    while let Some(f) = open.pop() {
        if seen.insert(f) {
            open.extend(ways.get(&f).into_iter().flatten().copied());
        }
    }
    seen
}
