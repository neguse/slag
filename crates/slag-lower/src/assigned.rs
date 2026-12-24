//! Finds the shader parameters that functions assign to.
//!
//! Only these need a copy for each run of a shader, and a copy of a large buffer costs time.

use crate::{BORROWED, GenericFunc, callee_of};
use slag_base::{Map, Set};
use slag_ir::{Op, Sym, Term, Val, ValueId};
use slag_sema::{Res, World};

/// What a value has to do with a parameter.
#[derive(Clone, Copy)]
enum From {
    /// The buffer with the content of the parameter.
    Buffer(Sym),
    Address(Sym),
}

/// Adds the parameters that the function changes or could change.
pub(crate) fn find(w: &mut World, f: &GenericFunc, found: &mut Set<Sym>) -> Res<()> {
    let body = &f.body;
    let mut known: Map<ValueId, From> = Map::new();
    for id in body.walk() {
        let i = body.insts[id];
        for (n, &v) in body.args(id).iter().enumerate() {
            let Some(from) = source(w, &known, v)? else {
                continue;
            };
            let result = i.results.first();
            match (from, i.op) {
                (From::Address(s), Op::Load) if n == 0 => {
                    if let (Some(r), None) = (result, v.as_value()) {
                        known.insert(r, From::Buffer(s));
                    }
                }
                (From::Buffer(s), Op::ConstPtr) => {
                    result.map(|r| known.insert(r, From::Address(s)));
                }
                (From::Buffer(_), _) => {}
                // The copy that comes back from the call is a store of its own.
                (From::Address(_), Op::PtrCast) if i.data == BORROWED => {}
                (From::Address(s), Op::FieldPtr | Op::ElemPtr) if n == 0 => {
                    result.map(|r| known.insert(r, From::Address(s)));
                }
                (From::Address(_), Op::ElemPtr) => {}
                (From::Address(s), _) => _ = found.insert(s),
            }
        }
    }
    Ok(())
}

fn source(w: &mut World, known: &Map<ValueId, From>, v: Val) -> Res<Option<From>> {
    if let Some(v) = v.as_value() {
        return Ok(known.get(&v).copied());
    }
    let Some(t) = v.as_const() else {
        return Ok(None);
    };
    if !matches!(w.terms.get(t), Term::Ref { .. }) {
        return Ok(None);
    }
    let s = callee_of(w, t);
    Ok(w.is_mutable_parameter(s)?.then_some(From::Address(s)))
}
