//! Gives a module the constants that a host sets, as a driver does when it makes a pipeline.

use crate::Host;
use slag_base::{List, Table};
use slag_ir::fold::{self, split};
use slag_ir::*;

/// The module without calculations and numbers of threads that wait for specialization constants, or `None` when it has none.
///
/// A calculation without a result, such as a division by zero, gives an undefined value.
pub fn specialize<P: Expanded>(m: &Module<P>, host: &Host) -> Option<Module<P>> {
    let has_calculation = m
        .consts
        .iter()
        .any(|(_, c)| matches!(c, Const::Calc { .. }));
    let mut counts = m.entries.iter().flat_map(|(_, e)| e.threads);
    if !has_calculation && counts.all(|t| t.known().is_some()) {
        return None;
    }
    let mut m = m.clone();
    let mut known: Table<ConstId, Option<ConstId>> = Table::new();
    known.resize(m.consts.len(), None);
    // The value of one constant can need the default value of another, which can stand behind it in the table.
    loop {
        let mut has_changed = false;
        let open = known.iter().filter(|(_, v)| v.is_none()).map(|(c, _)| c);
        for c in open.collect::<List<ConstId>>() {
            known[c] = value(&mut m, host, &known, c);
            has_changed |= known[c].is_some();
        }
        if !has_changed {
            break;
        }
    }
    for (_, g) in m.globals.iter_mut() {
        g.init = g.init.map(|c| known[c].unwrap_or(c));
    }
    for (_, e) in m.entries.iter_mut() {
        for t in &mut e.threads {
            let Count::Constant(g, _) = *t else { continue };
            let global = &m.globals[g];
            let set = match global.kind {
                GlobalKind::Specialization(n) => host.constant(n),
                _ => None,
            };
            let init = match global.init.map(|c| m.consts.get(c)) {
                Some(Const::Scalar(_, bits)) => *bits,
                _ => 0,
            };
            // A negative number is as wrong as none.
            *t = Count::Known(u32::try_from(set.unwrap_or(init)).unwrap_or(0));
        }
    }
    Some(m)
}

/// What a constant is worth when the values that it needs are known.
fn value<P: Expanded>(
    m: &mut Module<P>,
    host: &Host,
    known: &Table<ConstId, Option<ConstId>>,
    c: ConstId,
) -> Option<ConstId> {
    let find = |c: &ConstId| known[*c];
    let found = match m.consts.get(c).clone() {
        Const::Calc {
            op: Op::Load,
            ty,
            args,
        } => {
            let Const::Global(g) = *m.consts.get(args[0]) else {
                return None;
            };
            let global = &m.globals[g];
            match (global.kind, m.types.get(ty)) {
                (GlobalKind::Specialization(n), Type::Scalar(s)) if host.constant(n).is_some() => {
                    Const::Scalar(s, host.constant(n)?)
                }
                _ => return global.init.and_then(|c| known[c]),
            }
        }
        Const::Calc { op, ty, args } => {
            let args = args.iter().map(find).collect::<Option<List<ConstId>>>()?;
            let (mut t, _) = split(m);
            match fold::calculation(&mut t, op, 0, &args, ty) {
                Some(c) => return Some(c),
                None => Const::Undef(ty),
            }
        }
        Const::Composite(ty, items) => {
            Const::Composite(ty, items.iter().map(find).collect::<Option<_>>()?)
        }
        _ => return Some(c),
    };
    Some(m.consts.add(found))
}
