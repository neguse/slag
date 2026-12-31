//! Derivatives that the program gives itself.

use super::make::Make;
use super::{Env, Split};
use slag_base::{List, Loc, Name, Shared, Span};
use slag_ir::*;
use slag_lower::{GenericFunc, GenericParam};
use slag_sema::{Custom, Derived, Res, View};

/// How a derivative that the program gives receives what a call of the derivative of `func` passes.
///
/// A method with `[constref]` takes the address of `this`, but nobody who calls a derivative has more than the value.
pub(crate) fn passes(env: &mut Env<'_>, how: Derived, func: TermId, by: TermId) -> Res<List<Pass>> {
    let wanted = env.w.derived_at(how, func)?;
    let params = wanted.params.iter();
    let params = params.filter(|p| !env.w.is_function(p.ty));
    let mut out: List<Pass> = params.map(|p| p.pass).collect();
    if let Term::Ref { sym, .. } = env.w.terms.get(by)
        && let Some(first) = env.w.passed_params(sym)?.first()
        && let Some(pass) = out.first_mut()
        && (*pass, first.pass) == (Pass::In, Pass::ConstRef)
    {
        *pass = Pass::ConstRef;
    }
    Ok(out)
}
/// Whether the calls of a derivative differ from those of the function that the program gives for it.
pub(crate) fn is_wrapped(env: &mut Env<'_>, how: Derived, func: TermId, by: TermId) -> Res<bool> {
    let by_address = passes(env, how, func, by)?.first() == Some(&Pass::ConstRef);
    // An extension for the way back can return something.
    let result = env.w.derived_at(how, func)?.result;
    Ok(by_address || result == TermId::VOID && env.shape(by)?.result.ty != TermId::VOID)
}
/// The derivative of `func` that the program gives, for callers that pass the value of `this` and get what every derivative returns.
pub(crate) fn whole(
    env: &mut Env<'_>,
    how: Derived,
    func: TermId,
    by: TermId,
) -> Res<Option<Shared<GenericFunc>>> {
    let Some(user) = env.closed(by)? else {
        return Ok(None);
    };
    let by_address = passes(env, how, func, by)?.first() == Some(&Pass::ConstRef);
    let result = env.w.derived_at(how, func)?.result;
    // An extension for the way back can return something.
    let returns_more = result == TermId::VOID && user.result != TermId::VOID;
    if !by_address && !returns_more {
        return Ok(Some(user));
    }
    let mut params = user.params.clone();
    if by_address {
        params[0].pass = Pass::In;
    }
    let mut types = List::new();
    for p in &params {
        types.push(match p.pass {
            Pass::In => p.ty,
            _ => env.w.terms.add(Term::Mode {
                pass: Pass::Ref,
                ty: p.ty,
            }),
        });
    }
    let mut m = Make::new(env.again(), &types);
    m.b.loc = user.span.start;
    let mut args: List<Val> = (0..params.len()).map(|i| m.b.param(i)).collect();
    if by_address {
        let place = m.var(params[0].ty);
        m.store(place, args[0]);
        args[0] = place;
    }
    if result == TermId::VOID {
        m.run(by, &args)?;
        m.b.emit(Op::Return, 0, &[], &[]);
    } else {
        let v = m.b.val(Op::Call, by.0, &args, result);
        m.b.emit(Op::Return, 0, &[v], &[]);
    }
    let body = m.b.finish();
    Ok(Some(Shared::new(GenericFunc {
        params,
        result,
        body,
        span: user.span,
    })))
}

/// The two halves of a reverse derivative that `__func_extension __apply(f)` gives.
///
/// The user's function returns the result together with a value whose `operator()` goes the way back.
/// That value is the context.
#[inline(never)]
pub(crate) fn split(env: &mut Env<'_>, func: TermId) -> Res<Option<Split>> {
    let Some(by) = env.w.custom(Custom::Apply, func)? else {
        return Ok(None);
    };
    let shape = env.shape(func)?.of_values();
    let user = env.shape(by)?;
    if shape
        .params
        .iter()
        .zip(&user.params)
        .any(|(p, q)| p.ty != q.ty)
    {
        env.unsupported(
            "a function for '__apply' that takes a pointer without its derivative",
            "let the function take a 'DifferentialPtrPair'",
        );
        return Ok(None);
    }
    let parts = env.w.tuple_items(user.result.ty);
    let [result, context] = parts[..] else {
        env.unsupported(
            "a function for '__apply' that does not return a tuple of two values",
            "return the result and what the way back needs, as a tuple",
        );
        return Ok(None);
    };
    let Term::Ref { sym, .. } = env.w.terms.get(func) else {
        return Ok(None);
    };
    let view = env.w.view(func)?;
    let call = match env.w.way_back(sym, &view, context, env.at)? {
        Ok(t) => t,
        Err(d) => {
            env.w.diags.push(d);
            return Ok(None);
        }
    };
    let span = env.w.syms[sym].span;
    let name = env.w.names.add("context");

    let mut params: List<GenericParam> = List::new();
    let mut types = List::new();
    for p in env.w.passed_params(sym)?.iter().zip(&shape.params) {
        params.push(GenericParam {
            name: p.0.name,
            loc: p.0.span.start,
            pass: p.1.pass,
            ty: p.1.ty,
        });
        types.push(match p.1.pass {
            Pass::In => p.1.ty,
            _ => address(env, p.1.ty),
        });
    }
    params.push(GenericParam {
        name,
        loc: Loc::NONE,
        pass: Pass::Out,
        ty: context,
    });
    types.push(address(env, context));
    let mut m = Make::new(env.again(), &types);
    m.b.loc = span.start;
    let args: List<Val> = (0..shape.params.len()).map(|i| m.b.param(i)).collect();
    let both = m.b.val(Op::Call, by.0, &args, user.result.ty);
    let value = m.b.val(Op::Field, 1, &[both], context);
    let to = m.b.param(shape.params.len());
    m.store(to, value);
    let value = m.b.val(Op::Field, 0, &[both], result);
    if shape.result.ty == TermId::VOID {
        m.b.emit(Op::Return, 0, &[], &[]);
    } else {
        m.b.emit(Op::Return, 0, &[value], &[]);
    }
    let apply = GenericFunc {
        params,
        result: shape.result.ty,
        body: m.b.finish(),
        span,
    };

    let propagate = going_back(env, &view, context, call, span)?;
    Ok(Some(Split {
        context,
        apply: Shared::new(apply),
        propagate: Shared::new(propagate),
    }))
}
fn address(env: &mut Env<'_>, ty: TermId) -> TermId {
    env.w.terms.add(Term::Mode {
        pass: Pass::Ref,
        ty,
    })
}
/// The half that calls `operator()` of the context.
///
/// Everybody who calls such a half expects that it adds to the derivatives of what the function reads, and clears those of what it writes.
fn going_back(
    env: &mut Env<'_>,
    view: &View,
    context: TermId,
    call: TermId,
    span: Span,
) -> Res<GenericFunc> {
    let wanted = env.w.params_back(view)?;
    let (of_params, of_result) = wanted.split_at(view.params.len());
    let mut params = List::from([GenericParam {
        name: env.w.names.add("context"),
        loc: Loc::NONE,
        pass: Pass::ConstRef,
        ty: context,
    }]);
    let mut types = List::from([address(env, context)]);
    let with_derivative = of_params.iter().filter(|p| p.ty != TermId::NONE);
    for p in with_derivative {
        params.push(GenericParam {
            name: Name::NONE,
            loc: Loc::NONE,
            pass: Pass::InOut,
            ty: p.ty,
        });
        types.push(address(env, p.ty));
    }
    for p in of_result {
        params.push(GenericParam {
            name: p.name,
            loc: Loc::NONE,
            pass: Pass::In,
            ty: p.ty,
        });
        types.push(p.ty);
    }

    let back = env.shape(call)?;
    let mut m = Make::new(env.again(), &types);
    m.b.loc = span.start;
    let mut args = List::new();
    if back.has_this {
        let of = m.part_for(m.b.param(0), context, call)?;
        args.push(match back.params[0].pass {
            Pass::In => m.load(of)?,
            _ => of,
        });
    }
    let mut after = List::new();
    let mut n = 1;
    for p in of_params {
        if p.ty == TermId::NONE {
            args.push(m.zero(p.ty));
            continue;
        }
        let a = m.b.param(n);
        n += 1;
        match p.pass {
            Pass::In => {
                args.push(m.load(a)?);
                after.push((a, p.ty, None));
            }
            Pass::InOut => args.push(a),
            _ => {
                let v = m.var(p.ty);
                let zero = m.zero_value(p.ty)?;
                m.store(v, zero);
                args.push(v);
                after.push((a, p.ty, Some(v)));
            }
        }
    }
    if !of_result.is_empty() {
        args.push(m.b.param(n));
    }
    // Further parameters have values of their own.
    for p in args.len()..back.params.len() {
        let value = m.default_value(call, p - back.has_this as usize, args.first().copied())?;
        args.push(value);
    }
    m.run(call, &args)?;
    for (a, ty, v) in after {
        let new = match v {
            Some(v) => {
                let (old, more) = (m.load(a)?, m.load(v)?);
                m.sum(old, more, ty)?
            }
            None => m.zero_value(ty)?,
        };
        m.store(a, new);
    }
    m.b.emit(Op::Return, 0, &[], &[]);
    Ok(GenericFunc {
        params,
        result: TermId::VOID,
        body: m.b.finish(),
        span,
    })
}
