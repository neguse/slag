//! Warns when a reverse derivative may repeat something that others see.

use super::make::const_type;
use slag_base::{Diag, List, Set, text};
use slag_ir::*;
use slag_lower::Bodies;
use slag_sema::{Res, World};

/// Says that a function that asks to be computed again also does something else than computing.
pub fn check_repeated(w: &mut World, bodies: &mut Bodies, sym: Sym) -> Res<()> {
    if w.is_repeated(sym) && has_effects(w, bodies, sym)? {
        let name = text!("{}", w.sym_name(sym));
        let place = w.syms[sym].span;
        w.diags.push(
            Diag::warning(
                42050,
                place,
                text!("a reverse derivative may run '{name}' again, with everything that it writes"),
            )
            .help("write '[PreferRecompute(SideEffectBehavior.Allow)]' if that does no harm, or '[PreferCheckpoint]' instead"),
        );
    }
    Ok(())
}

/// Whether a function writes to something other than its variables and arguments, or calls a function that does.
fn has_effects(w: &mut World, bodies: &mut Bodies, sym: Sym) -> Res<bool> {
    let mut seen = Set::from_iter([sym]);
    let mut open = List::from([sym]);
    while let Some(s) = open.pop() {
        let Some(f) = bodies.copying(w, s)? else {
            continue;
        };
        w.meter.work(f.body.insts.len());
        // The addresses of variables and arguments, and of their parts.
        let mut own: Set<ValueId> = f.body.params().iter().collect();
        for id in f.body.walk() {
            let i = f.body.insts[id];
            let args = f.body.args(id);
            let is_own = |v: Option<&Val>| {
                let v = v.and_then(|v| v.as_value());
                v.is_some_and(|v| own.contains(&v))
            };
            if i.op == Op::Call {
                for &a in args {
                    let ty = match a.as_value() {
                        Some(v) => f.body.values[v],
                        None => const_type(w, a.as_const().unwrap_or(TermId::ERROR))?,
                    };
                    let is_address = matches!(w.terms.get(ty), Term::Mode { .. });
                    if is_address && !is_own(Some(&a)) {
                        return Ok(true);
                    }
                }
                if let Term::Ref { sym, .. } = w.terms.get(TermId(i.data))
                    && seen.insert(sym)
                {
                    open.push(sym);
                }
            } else if i.op == Op::Var || i.op.gives_address() && is_own(args.first()) {
                own.insert(i.results.at(0));
            } else if i.op.effect() == Effect::Writes && !is_own(args.first()) {
                return Ok(true);
            }
        }
    }
    Ok(false)
}
