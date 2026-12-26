//! Functions without a body that call another function for every element of an array.
//!
//! Upstream has instructions for them, because an array of objects has no value that a variable could start with.
//! Here a variable can stay without a value until each element has got one, so an ordinary loop does the same.

use crate::{GenericFunc, GenericParam};
use slag_base::{List, Name};
use slag_ir::*;
use slag_sema::{Param, Res, World};

/// The body of such a function, or nothing when its parameters do not fit what the instruction does.
///
/// It takes the array to read, if there is one, the function to call, and perhaps a value that this function gets first.
pub(crate) fn body(w: &mut World, s: Sym) -> Res<Option<GenericFunc>> {
    let Some(reads) = w.reads_elements(s) else {
        return Ok(None);
    };
    let (generics, sig) = (w.generics(s)?, w.sig(s)?);
    let sig = w.sig_table[sig].clone();
    let is_plain = sig.this.is_none()
        && sig.throws == TermId::VOID
        && sig.params.iter().all(|p| p.pass == Pass::In);
    let is_function = |p: &&Param| w.is_function(p.ty);
    let (Some(call), Some((elem, len)), true) = (
        sig.params.iter().find(is_function),
        w.as_array(sig.result),
        is_plain,
    ) else {
        return Ok(None);
    };
    let Some(callee) = w.function_of_param(generics, call) else {
        return Ok(None);
    };
    let int = TermId::scalar(Scalar::I32);
    let values: List<&Param> = sig.params.iter().filter(|p| !w.is_function(p.ty)).collect();
    let types: List<TermId> = values.iter().map(|p| p.ty).collect();
    let (from, first) = match (reads, types.split_first()) {
        (true, Some((&source, rest))) => match w.as_array(source) {
            Some((t, n)) if n == len => (t, rest),
            _ => return Ok(None),
        },
        (true, None) => return Ok(None),
        (false, _) => (int, &types[..]),
    };
    let mut takes = List::from(first);
    takes.push(from);
    let takes = w.terms.add_list(&takes);
    let fits = Term::Func {
        params: takes,
        result: elem,
        throws: TermId::VOID,
    };
    if w.terms.get(call.ty) != fits {
        return Ok(None);
    }

    let callee = w.terms.add(Term::Param(callee));
    let mut address = |ty| {
        w.terms.add(Term::Mode {
            pass: Pass::Ref,
            ty,
        })
    };
    let (whole, part, number) = (address(sig.result), address(elem), address(int));
    let [zero, one] = [0, 1].map(|n| Val::constant(w.terms.int(n)));
    let mut b = Builder::<Generic>::new(&types);
    let all = b.val(Op::Var, Name::NONE.0, &[], whole);
    // As in every other loop, what changes from round to round is a variable. Derivatives depend on that.
    let count = b.val(Op::Var, Name::NONE.0, &[], number);
    b.emit(Op::Store, 0, &[count, zero], &[]);
    let around = b.begin(Op::Loop, len.0, &[], 2, &[]);
    b.open(around, 0, &[]);
    let k = b.val(Op::Load, 0, &[count], int);
    let more = b.val(Op::Lt, 0, &[k, Val::constant(len)], TermId::BOOL);
    let test = b.begin(Op::If, 0, &[more], 2, &[]);
    b.open(test, 0, &[]);
    b.jump(Op::Break, test, &[]);
    b.close();
    b.open(test, 1, &[]);
    b.jump(Op::Break, around, &[]);
    b.close();
    let own = reads as usize..types.len();
    let mut args: List<Val> = own.map(|n| b.param(n)).collect();
    args.push(match reads {
        true => {
            let source = b.param(0);
            b.val(Op::Elem, 0, &[source, k], from)
        }
        false => k,
    });
    let made = b.val(Op::Call, callee.0, &args, elem);
    let to = b.val(Op::ElemPtr, 0, &[all, k], part);
    b.emit(Op::Store, 0, &[to, made], &[]);
    b.jump(Op::Continue, around, &[]);
    b.close();
    b.open(around, 1, &[]);
    let k = b.val(Op::Load, 0, &[count], int);
    let next = b.val(Op::Add, 0, &[k, one], int);
    b.emit(Op::Store, 0, &[count, next], &[]);
    b.jump(Op::Next, around, &[]);
    b.close();
    let made = b.val(Op::Load, 0, &[all], sig.result);
    b.emit(Op::Return, 0, &[made], &[]);
    let mut body = b.finish();
    // The elements can be textures, which no target chooses with a number that a loop counts.
    body.insts[around].flags |= flags::UNROLL | flags::FORCE_UNROLL;
    let params = values.iter().map(|p| GenericParam {
        name: p.name,
        loc: p.span.start,
        pass: p.pass,
        ty: p.ty,
    });
    Ok(Some(GenericFunc {
        params: params.collect(),
        result: sig.result,
        body,
        span: w.syms[s].span,
    }))
}
