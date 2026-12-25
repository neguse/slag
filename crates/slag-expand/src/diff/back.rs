//! The function that `bwd_diff(f)` names.

use super::Env;
use super::make::{Kinds, Make};
use slag_base::List;
use slag_ir::*;
use slag_lower::{GenericFunc, GenericParam};
use slag_sema::{Derived, Res};

/// Runs the function, then goes back through it with the derivatives that the caller gives.
///
/// The values in the pairs of the caller stay as they are, also those that the function would change.
pub(crate) fn whole(env: &mut Env<'_>, func: TermId) -> Res<Option<GenericFunc>> {
    let shape = env.shape(func)?.of_values();
    let Some(split) = env.split(func, env.at.start)? else {
        return Ok(None);
    };
    let Term::Ref { sym, .. } = env.w.terms.get(func) else {
        return Ok(None);
    };
    let sig = env.w.derived_at(Derived::Backward, func)?;
    let mut params: List<GenericParam> = List::new();
    let mut types = List::new();
    for p in sig.params.iter() {
        if env.w.is_function(p.ty) {
            continue;
        }
        let ty = env.w.as_tuple(p.ty);
        params.push(GenericParam {
            name: p.name,
            loc: p.span.start,
            pass: p.pass,
            ty,
        });
        types.push(match p.pass {
            Pass::In => ty,
            _ => env.w.terms.add(Term::Mode {
                pass: Pass::Ref,
                ty,
            }),
        });
    }
    let span = env.w.syms[sym].span;
    let mut m = Make::new(env.again(), &types).only(Kinds::Values);
    m.b.loc = span.start;
    let context = m.var(split.context);
    let mut there = List::new();
    let mut back = List::from([context]);
    // The derivatives of inputs, with the pairs that they go into.
    let mut results: List<(Val, usize, Val)> = List::new();
    let mut n = 0;
    for (i, p) in shape.params.iter().enumerate() {
        let Some(d) = p.dual else {
            if p.pass == Pass::Out {
                there.push(m.var(p.ty));
                continue;
            }
            let a = m.b.param(n);
            let is_value = params[n].pass == Pass::In;
            n += 1;
            there.push(if is_value && p.pass != Pass::In {
                let v = m.var(p.ty);
                m.store(v, a);
                v
            } else {
                a
            });
            continue;
        };
        let a = m.b.param(n);
        let shadow = m.var(d.ty);
        if p.pass == Pass::Out {
            n += 1;
            m.store(shadow, a);
            there.push(m.var(p.ty));
            back.push(shadow);
            continue;
        }
        let is_place = params[n].pass != Pass::In;
        n += 1;
        let pair = if is_place { m.load(a)? } else { a };
        let v = m.b.val(Op::Field, 0, &[pair], p.ty);
        there.push(if p.pass == Pass::In {
            v
        } else {
            let place = m.var(p.ty);
            m.store(place, v);
            place
        });
        let start = if p.pass == Pass::InOut {
            m.b.val(Op::Field, 1, &[pair], d.ty)
        } else {
            m.zero_value(d.ty)?
        };
        m.store(shadow, start);
        back.push(shadow);
        if is_place && params[n - 1].pass != Pass::ConstRef {
            results.push((shadow, i, a));
        }
    }
    if shape.result.dual.is_some() {
        back.push(m.b.param(n));
    }
    there.push(context);
    let apply = m.w.derive(Derived::Apply, func)?;
    let result = shape.result.ty;
    let result: &[TermId] = match result {
        TermId::VOID => &[],
        _ => &[result],
    };
    m.b.emit(Op::Call, apply.0, &there, result);
    let propagate = m.w.derive(Derived::Propagate, func)?;
    m.b.emit(Op::Call, propagate.0, &back, &[]);
    for (shadow, i, a) in results {
        if let Some(d) = shape.params[i].dual {
            let v = m.load(shadow)?;
            let at = m.field_ptr(a, 1, d.ty);
            m.store(at, v);
        }
    }
    m.b.emit(Op::Return, 0, &[], &[]);
    Ok(Some(GenericFunc {
        params,
        result: TermId::VOID,
        body: m.b.finish(),
        span,
    }))
}
