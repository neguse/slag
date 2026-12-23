//! Derivatives that the program gives itself.

use super::make::Make;
use super::{Env, Split};
use slag_base::{List, Shared};
use slag_ir::*;
use slag_lower::{GenericFunc, GenericParam};
use slag_sema::{Custom, Res};

/// The two halves of a reverse derivative that `__func_extension __apply(f)` gives.
///
/// The user's function returns the result together with a value whose `operator()` goes the way back.
/// That value is the context.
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
        env.unsupported("a function for '__apply' that takes a pointer without its derivative");
        return Ok(None);
    }
    let parts = env.w.tuple_items(user.result.ty);
    let [result, context] = parts[..] else {
        env.unsupported("a function for '__apply' that does not return a tuple of two values");
        return Ok(None);
    };
    let Some(call) = env.w.call_operator(context)? else {
        let name = env.w.show(context);
        env.unsupported(slag_base::text!(
            "'{name}' as the context of a derivative, because it has no 'operator()'"
        ));
        return Ok(None);
    };
    let back = env.shape(call)?;
    let Term::Ref { sym, .. } = env.w.terms.get(func) else {
        return Ok(None);
    };
    let span = env.w.syms[sym].span;
    let name = env.w.names.add("context");
    let place = |env: &mut Env<'_>, ty| {
        env.w.terms.add(Term::Mode {
            pass: Pass::Ref,
            ty,
        })
    };

    let mut params: List<GenericParam> = List::new();
    let mut types = List::new();
    for p in env.w.params_with_this(sym)?.iter().zip(&shape.params) {
        params.push(GenericParam {
            name: p.0.name,
            pass: p.1.pass,
            ty: p.1.ty,
        });
        types.push(match p.1.pass {
            Pass::In => p.1.ty,
            _ => place(env, p.1.ty),
        });
    }
    params.push(GenericParam {
        name,
        pass: Pass::Out,
        ty: context,
    });
    types.push(place(env, context));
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

    let mut params = List::from([GenericParam {
        name,
        pass: Pass::ConstRef,
        ty: context,
    }]);
    let mut types = List::from([place(env, context)]);
    for p in &shape.params {
        if let Some(d) = p.dual {
            params.push(GenericParam {
                name: Default::default(),
                pass: Pass::InOut,
                ty: d.ty,
            });
            types.push(place(env, d.ty));
        }
    }
    if let Some(d) = shape.result.dual {
        params.push(GenericParam {
            name: env.w.attrs.result_gradient,
            pass: Pass::In,
            ty: d.ty,
        });
        types.push(d.ty);
    }
    let count = types.len();
    let wanted = 1 + shape.params.len() + shape.result.dual.is_some() as usize;
    if back.params.len() != wanted {
        let name = env.w.show(context);
        env.unsupported(slag_base::text!(
            "'{name}' as the context of a derivative, because its 'operator()' has other parameters"
        ));
        return Ok(None);
    }
    let mut m = Make::new(env.again(), &types);
    m.b.loc = span.start;
    let of = m.b.param(0);
    let mut args = List::new();
    args.push(if back.params[0].pass == Pass::In {
        m.load(of)?
    } else {
        of
    });
    let mut n = 1;
    let mut after = List::new();
    for (p, q) in shape.params.iter().zip(&back.params[1..]) {
        let Some(d) = p.dual else {
            args.push(m.zero(q.ty));
            continue;
        };
        let a = m.b.param(n);
        n += 1;
        match p.pass {
            Pass::Out => {
                args.push(m.load(a)?);
                after.push((a, None));
            }
            Pass::InOut => args.push(a),
            _ => {
                let v = m.var(d.ty);
                let zero = m.zero_value(d.ty)?;
                m.store(v, zero);
                args.push(v);
                after.push((a, Some(v)));
            }
        }
    }
    if shape.result.dual.is_some() {
        args.push(m.b.param(count - 1));
    }
    m.b.emit(Op::Call, call.0, &args, &[]);
    for (a, v) in after {
        let ty = m.ty(a)?;
        let ty = m.pointee(ty);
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
    let propagate = GenericFunc {
        params,
        result: TermId::VOID,
        body: m.b.finish(),
        span,
    };
    Ok(Some(Split {
        context,
        apply: Shared::new(apply),
        propagate: Shared::new(propagate),
    }))
}
