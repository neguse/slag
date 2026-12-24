//! Atomic operations have a meaning only in memory that several threads can reach.

use slag_base::{Diag, Diags, Span};
use slag_ir::*;

/// The kind of memory that an address leads to.
pub fn space_of(m: &Module<Mono>, b: &Body<Mono>, place: Val) -> Option<Space> {
    match (place.as_value(), place.as_const()) {
        (Some(v), _) => match m.types.get(b.values[v]) {
            Type::Ptr { space, .. } => Some(space),
            _ => None,
        },
        (_, Some(c)) => match *m.consts.get(c) {
            Const::Global(g) => Some(m.globals[g].space),
            _ => None,
        },
        _ => None,
    }
}

/// Reports atomic operations on the variables of a single thread.
///
/// A function has a form for each memory that its callers pass, so the type of an address says where it leads.
pub fn check(m: &Module<Mono>, funcs: impl Iterator<Item = FuncId>, diags: &mut Diags) {
    for f in funcs {
        let b = &m.funcs[f].body;
        for &i in b.order.as_slice() {
            let (loc, args) = (b.insts[i].loc, b.args(i));
            let Some(&place) = args.first().filter(|_| b.insts[i].op == Op::Atomic) else {
                continue;
            };
            if matches!(space_of(m, b, place), Some(Space::Local | Space::Private)) {
                diags.push(
                    Diag::error(
                        41403,
                        Span::at(loc, 1),
                        "an atomic operation needs memory that other threads can reach",
                    )
                    .here("this changes a variable that only one thread has")
                    .help("declare the variable 'groupshared', use an element of a buffer, or write the operation without atomics"),
                );
            }
        }
    }
}
