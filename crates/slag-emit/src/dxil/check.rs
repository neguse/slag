//! Checks that the operands of a finished function have the types that its instructions want.
//!
//! The bitcode holds the type of an operand only once, so a wrong one would not make the output unreadable but change what it does.

use super::ir::{Binary, Cast, Function, Module, Op, Ty, TyId, Value};

/// The name of the first instruction with operands that do not fit.
pub fn check(m: &Module, f: &Function) -> Option<&'static str> {
    for b in f.blocks.iter().flat_map(|(_, insts)| insts.iter()) {
        let i = &f.insts[*b];
        if !fits(m, f, i.op, i.ty, i.inner, f.args(*b)) {
            return Some(name(i.op));
        }
    }
    None
}

fn name(op: Op) -> &'static str {
    match op {
        Op::Binary(b) => b.name(),
        Op::Cast(c) => c.name(),
        Op::Cmp(p) => p.name(),
        Op::Rmw(r) => r.name(),
        Op::Select => "select",
        Op::Phi => "phi",
        Op::Alloca => "alloca",
        Op::Load => "load",
        Op::Store => "store",
        Op::Gep => "getelementptr",
        Op::ExtractValue(_) => "extractvalue",
        Op::ExtractElement => "extractelement",
        Op::InsertElement => "insertelement",
        Op::ShuffleVector => "shufflevector",
        Op::Call(_) => "call",
        Op::CmpXchg => "cmpxchg",
        Op::Br => "br",
        Op::Switch => "switch",
        Op::Ret => "ret",
        Op::Unreachable => "unreachable",
    }
}

fn fits(m: &Module, f: &Function, op: Op, ty: TyId, inner: Option<TyId>, args: &[Value]) -> bool {
    let of = |v: Value| m.type_in(f, v);
    let is = |v: Value, t: TyId| of(v) == Some(t);
    let shape = |v: Value| of(v).map(|t| m.ty(t));
    // An integer of any width, or with a width.
    let is_int = |v: Value| matches!(shape(v), Some(Ty::Int(_)));
    let is_bit = |v: Value| matches!(shape(v), Some(Ty::Int(1)));
    let is_block = |v: Value| matches!(v, Value::Block(_));
    let to = |v: Value| match shape(v) {
        Some(Ty::Ptr(t, _)) => Some(*t),
        _ => None,
    };
    let bits = |t: &Ty| match t {
        Ty::Int(n) => (*n, false),
        Ty::Half => (16, true),
        Ty::Float => (32, true),
        Ty::Double => (64, true),
        _ => (0, false),
    };
    match (op, args) {
        (Op::Binary(b), &[x, y]) => {
            let only_int = matches!(
                b,
                Binary::UDiv
                    | Binary::URem
                    | Binary::Shl
                    | Binary::LShr
                    | Binary::AShr
                    | Binary::And
                    | Binary::Or
                    | Binary::Xor
            );
            let (n, is_float) = bits(m.ty(ty));
            is(x, ty) && is(y, ty) && n > 0 && !(only_int && is_float)
        }
        (Op::Cast(c), &[x]) => {
            let Some(from_ty) = shape(x) else {
                return false;
            };
            let ((a, from), (b, to)) = (bits(from_ty), bits(m.ty(ty)));
            match c {
                Cast::Trunc => !from && !to && a > b && b > 0,
                Cast::ZExt | Cast::SExt => !from && !to && a > 0 && a < b,
                Cast::FpToUi | Cast::FpToSi => from && !to && b > 0,
                Cast::UiToFp | Cast::SiToFp => !from && to && a > 0,
                Cast::FpTrunc => from && to && a > b,
                Cast::FpExt => from && to && a < b,
                Cast::Bitcast => match (from_ty, m.ty(ty)) {
                    // The space is a part of the address.
                    (Ty::Ptr(_, a), Ty::Ptr(_, b)) => a == b,
                    _ => a == b && a > 0,
                },
                // No code for DXIL has these.
                Cast::PtrToInt | Cast::IntToPtr | Cast::AddrSpaceCast => false,
            }
        }
        (Op::Cmp(p), &[x, y]) => {
            let is_float = shape(x).is_some_and(|t| bits(t).1);
            of(x).is_some() && of(x) == of(y) && is_float == ((p as u32) < 32)
        }
        (Op::Select, &[c, x, y]) => is_bit(c) && is(x, ty) && is(y, ty),
        (Op::Phi, args) => {
            let is_pair = |p: &[Value]| matches!(*p, [v, b] if is(v, ty) && is_block(b));
            !args.is_empty() && args.chunks(2).all(is_pair)
        }
        (Op::Alloca, _) => match (m.ty(ty), inner) {
            (Ty::Ptr(t, 0), Some(i)) => *t == i,
            _ => false,
        },
        (Op::Load, &[p]) => to(p) == Some(ty),
        (Op::Store, &[p, v]) => to(p).is_some() && to(p) == of(v),
        (Op::Gep, &[p, first, ..]) => {
            let mut at = to(p);
            for &step in &args[2..] {
                at = match at.map(|t| m.ty(t)) {
                    Some(Ty::Array(_, t) | Ty::Vector(_, t)) => Some(*t),
                    Some(Ty::Struct { fields, .. }) => {
                        let field = m.as_int(step).and_then(|n| fields.get(n as usize));
                        field.copied()
                    }
                    _ => None,
                };
            }
            let result = match m.ty(ty) {
                Ty::Ptr(t, _) => Some(*t),
                _ => None,
            };
            is_int(first) && args[2..].iter().all(|&i| is_int(i)) && at.is_some() && at == result
        }
        (Op::ExtractValue(n), &[x]) => match shape(x) {
            Some(Ty::Struct { fields, .. }) => fields.get(n as usize) == Some(&ty),
            _ => false,
        },
        (Op::ExtractElement, &[x, i]) => {
            matches!(shape(x), Some(Ty::Vector(_, t)) if *t == ty) && is_int(i)
        }
        (Op::InsertElement, &[x, e, i]) => {
            let elem = match m.ty(ty) {
                Ty::Vector(_, t) => Some(*t),
                _ => None,
            };
            is(x, ty) && elem.is_some() && of(e) == elem && is_int(i)
        }
        (Op::ShuffleVector, &[x, y, _]) => of(x).is_some() && of(x) == of(y),
        (Op::Call(callee), args) => match m.ty(m.funcs[callee].ty) {
            Ty::Func { ret, params, .. } => {
                let mut pairs = params.iter().zip(args);
                let is_told = |v: Value| matches!(v, Value::Md(_) | Value::Local(_));
                let mut fits = |(&t, &v): (&TyId, &Value)| match m.ty(t) {
                    Ty::Metadata => is_told(v),
                    _ => is(v, t),
                };
                *ret == ty && params.len() == args.len() && pairs.all(&mut fits)
            }
            _ => false,
        },
        (Op::Rmw(_), &[p, v]) => is(v, ty) && to(p) == Some(ty) && is_int(v),
        (Op::CmpXchg, &[p, x, y]) => to(p).is_some() && to(p) == of(x) && of(x) == of(y),
        (Op::Br, &[b]) => is_block(b),
        (Op::Br, &[a, b, c]) => is_block(a) && is_block(b) && is_bit(c),
        (Op::Switch, &[v, b, ref rest @ ..]) => {
            let is_case = |p: &[Value]| matches!(*p, [c, b] if of(c) == of(v) && is_block(b));
            is_int(v) && is_block(b) && rest.chunks(2).all(is_case)
        }
        (Op::Ret, args) => match (m.ty(f.ty), args) {
            (Ty::Func { ret, .. }, []) => *m.ty(*ret) == Ty::Void,
            (Ty::Func { ret, .. }, &[v]) => is(v, *ret),
            _ => false,
        },
        (Op::Unreachable, _) => true,
        _ => false,
    }
}
