//! Removes what nobody uses from a function that is finished.

use super::ir::{
    Attribute, Binary, BlockId, Cast, Const, FnId, Function, InstId, Module, Op, Ty, TyId, Value,
    VarId, attribute,
};
use super::source::{is_left, is_note, settle_notes};
use slag_base::{List, Map, Set, Table};
use slag_ir::Scalar;

/// Replaces what always gives one value, and drops instructions whose results are not used.
///
/// The container names what the hardware has to be able to do, so code without an effect would exclude some of it.
pub fn tidy(f: &mut Function, m: &mut Module) {
    join_phis(f);
    fill_undefined(f, m);
    settle_divisions(f, m);
    settle_infinities(f, m);
    forward_stores(f);
    drop_unused(f, m);
    join_blocks(f);
    settle_notes(f, m);
}

/// Drops the declarations and the variables that none of the finished functions uses, which the validator refuses.
///
/// Gives the new numbers of the variables that are left.
pub fn drop_globals(all: &mut [Function], m: &mut Module) -> Map<VarId, VarId> {
    drop_functions(all, m);
    drop_variables(all, m)
}

/// Puts values in the place of others, and takes the instructions that gave these out of their blocks.
fn replace(f: &mut Function, same: &Map<Value, Value>) {
    for a in f.args.iter_mut() {
        *a = last(same, *a);
    }
    for (_, v) in f.local.iter_mut() {
        *v = last(same, *v);
    }
    for block in f.blocks.iter_mut() {
        block.1.retain(|&i| !same.contains_key(&Value::Inst(i)));
    }
}

/// What a value is after all replacements, of which one can lead to the next.
fn last(same: &Map<Value, Value>, mut v: Value) -> Value {
    while let Some(&to) = same.get(&v) {
        v = to;
    }
    v
}

/// Computes divisions of integers by a constant zero, which the validator refuses.
///
/// The quotient is zero and the remainder is the dividend, as in the interpreter.
fn settle_divisions(f: &mut Function, m: &mut Module) {
    let mut same: Map<Value, Value> = Map::new();
    for (_, block) in f.blocks.iter() {
        for &i in block {
            let Op::Binary(op) = f.insts[i].op else {
                continue;
            };
            let (a, b) = (f.args(i)[0], f.args(i)[1]);
            if m.as_int(b) != Some(0) {
                continue;
            }
            let to = match op {
                Binary::Div | Binary::UDiv => m.add_const(Const::Null(f.insts[i].ty)),
                Binary::Rem | Binary::URem => a,
                _ => continue,
            };
            same.insert(Value::Inst(i), to);
        }
    }
    replace(f, &same);
}

/// Computes divisions of constant floats and what a conversion makes of their results.
///
/// Only those are left that are infinite or not a number, as in `1.0 / 0.0`.
/// The flags of the instructions say that such numbers do not occur, so a driver could put anything in their place.
fn settle_infinities(f: &mut Function, m: &mut Module) {
    let mut same: Map<Value, Value> = Map::new();
    for (_, block) in f.blocks.iter() {
        for &i in block {
            let op = f.insts[i].op;
            let Some(to) = scalar_of(m, f.insts[i].ty) else {
                continue;
            };
            let mut args = f.args(i).iter().map(|&a| as_float(m, last(&same, a)));
            let x = match (op, args.next().flatten(), args.next().flatten()) {
                (Op::Binary(Binary::Div), Some(a), Some(b)) => a / b,
                (Op::Cast(Cast::FpExt | Cast::FpTrunc), Some(a), None) => a,
                _ => continue,
            };
            let bits = match x.is_nan() {
                false => to.float_bits(x),
                // The bits of what is not a number depend on the machine that divides, so they are written down.
                true => match to {
                    Scalar::F16 => 0x7e00,
                    Scalar::F32 => 0x7fc0_0000,
                    _ => 0x7ff8_0000_0000_0000,
                },
            };
            let new = m.add_const(Const::Float(f.insts[i].ty, bits));
            same.insert(Value::Inst(i), new);
        }
    }
    replace(f, &same);
}

fn scalar_of(m: &Module, t: TyId) -> Option<Scalar> {
    Some(match m.ty(t) {
        Ty::Half => Scalar::F16,
        Ty::Float => Scalar::F32,
        Ty::Double => Scalar::F64,
        _ => return None,
    })
}

pub fn as_float(m: &Module, v: Value) -> Option<f64> {
    let Value::Const(c) = v else { return None };
    match *m.constant(c) {
        Const::Float(t, bits) => Some(scalar_of(m, t)?.float_value(bits)),
        Const::Null(t) => scalar_of(m, t).map(|_| 0.0),
        _ => None,
    }
}

/// Replaces what is read from a variable that gets its only value before everything else happens.
///
/// These hold the handle of a ray query, or a part of a result that an exported function gives through a pointer.
fn forward_stores(f: &mut Function) {
    let entry = BlockId(0);
    // The only store, and whether nothing reads the variable before.
    let mut stores: Map<InstId, Option<Value>> = Map::new();
    for (b, block) in f.blocks.iter() {
        for &i in block {
            let args = f.args(i);
            match f.insts[i].op {
                Op::Store => {
                    let Some(v) = variable(f, args[0]) else {
                        continue;
                    };
                    let is_whole = args[0] == Value::Inst(v);
                    let is_first = b == entry && is_whole && !stores.contains_key(&v);
                    stores.insert(v, is_first.then_some(args[1]));
                }
                Op::Load if b == entry => {
                    if let Some(v) = variable(f, args[0])
                        && !stores.contains_key(&v)
                    {
                        stores.insert(v, None);
                    }
                }
                _ => {}
            }
        }
    }
    let mut same: Map<Value, Value> = Map::new();
    for (_, block) in f.blocks.iter() {
        for &i in block {
            if f.insts[i].op == Op::Load
                && let Value::Inst(v) = f.args(i)[0]
                && let Some(&Some(to)) = stores.get(&v)
            {
                same.insert(Value::Inst(i), to);
            }
        }
    }
    replace(f, &same);
}

/// Appends a block to the one before it if there is no other way to it.
fn join_blocks(f: &mut Function) {
    let mut ways: Table<BlockId, u32> = Table::new();
    ways.resize(f.blocks.len(), 0);
    let ids: List<BlockId> = f.blocks.ids().collect();
    for &b in &ids {
        for next in f.successors(b) {
            ways[next] += 1;
        }
    }
    // Where the instructions of a block went, for the phis that name it.
    let mut place: Map<BlockId, BlockId> = Map::new();
    for &b in &ids {
        if place.contains_key(&b) {
            continue;
        }
        while let Some(&end) = f.blocks[b].last()
            && f.insts[end].op == Op::Br
            && let [Value::Block(next)] = *f.args(end)
            && ways[next] == 1
            && next != b
            && !f.blocks[next].iter().any(|&i| f.insts[i].op == Op::Phi)
        {
            f.blocks[b].pop();
            f.attached.retain(|a| a.0 != end);
            let mut more = core::mem::take(&mut f.blocks[next]);
            f.blocks[b].append(&mut more);
            place.insert(next, b);
        }
    }
    let mut kept = Table::new();
    let mut new: Map<BlockId, BlockId> = Map::new();
    for &b in &ids {
        if !place.contains_key(&b) {
            new.insert(b, kept.push(core::mem::take(&mut f.blocks[b])));
        }
    }
    f.blocks = kept;
    for a in f.args.iter_mut() {
        if let Value::Block(b) = a {
            while let Some(&to) = place.get(b) {
                *b = to;
            }
            if let Some(&to) = new.get(b) {
                *b = to;
            }
        }
    }
}

/// The variable of the thread behind an address.
fn variable(f: &Function, mut v: Value) -> Option<InstId> {
    loop {
        let Value::Inst(i) = v else { return None };
        match f.insts[i].op {
            Op::Alloca => return Some(i),
            Op::Gep | Op::Cast(_) => v = f.args(i)[0],
            _ => return None,
        }
    }
}

/// The variables of which somebody reads something.
fn read_variables(f: &Function) -> Set<InstId> {
    let mut out: Set<InstId> = Set::new();
    for (_, block) in f.blocks.iter() {
        for &i in block {
            // The first operand of these only says where something is.
            let skipped = matches!(f.insts[i].op, Op::Store | Op::Gep | Op::Cast(_)) as usize;
            for &a in f.args(i).iter().skip(skipped) {
                if let Some(v) = variable(f, a) {
                    out.insert(v);
                }
            }
        }
    }
    out
}

/// What an operand is made of: the parts of a constant address, or the operand itself.
fn inner<'a>(m: &'a Module, v: &'a Value) -> &'a [Value] {
    match v {
        Value::Const(c) => match m.constant(*c) {
            Const::Gep { args, .. } => args,
            _ => &[],
        },
        v => core::slice::from_ref(v),
    }
}

/// The variables of the module that a function uses.
pub fn used_variables(f: &Function, m: &Module) -> Set<VarId> {
    let mut used: Set<VarId> = Set::new();
    for (_, block) in f.blocks.iter() {
        for a in block.iter().flat_map(|&i| f.args(i)) {
            for v in inner(m, a) {
                if let Value::Var(v) = *v {
                    used.insert(v);
                }
            }
        }
    }
    used
}

fn drop_variables(all: &mut [Function], m: &mut Module) -> Map<VarId, VarId> {
    let mut used: Set<VarId> = Set::new();
    for f in all.iter() {
        for &v in used_variables(f, m).iter() {
            used.insert(v);
        }
    }
    let mut place: Map<VarId, VarId> = Map::new();
    let mut kept = Table::new();
    for (id, v) in m.vars.iter() {
        if used.contains(&id) {
            place.insert(id, kept.push(v.clone()));
        }
    }
    m.vars = kept;
    let rename = |v: &mut Value| {
        if let Value::Var(v) = v
            && let Some(&new) = place.get(v)
        {
            *v = new;
        }
    };
    for a in all.iter_mut().flat_map(|f| f.args.iter_mut()) {
        rename(a);
        if let Value::Const(c) = *a
            && let Const::Gep { .. } = m.constant(c)
        {
            let mut address = m.constant(c).clone();
            if let Const::Gep { args, .. } = &mut address {
                args.iter_mut().for_each(rename);
            }
            *a = m.add_const(address);
        }
    }
    place
}

/// Gives a value to what the source left open, because an instruction of DXIL must not read an undefined value.
///
/// Calls keep theirs, where they stand for arguments that an operation does not have.
fn fill_undefined(f: &mut Function, m: &mut Module) {
    let mut open: List<usize> = List::new();
    for (_, block) in f.blocks.iter() {
        for &i in block {
            let i = &f.insts[i];
            if matches!(i.op, Op::Phi | Op::Call(_)) {
                continue;
            }
            let (start, len) = i.args;
            open.extend((start..start + len).map(|a| a as usize));
        }
    }
    for at in open {
        if let Value::Const(c) = f.args[at]
            && let Const::Undef(t) = *m.constant(c)
        {
            f.args[at] = m.add_const(Const::Null(t));
        }
    }
}

fn drop_functions(all: &mut [Function], m: &mut Module) {
    let mut called: Set<FnId> = Set::new();
    for f in all.iter() {
        for &i in f.blocks.iter().flat_map(|b| b.1) {
            if let Op::Call(callee) = f.insts[i].op {
                called.insert(callee);
            }
        }
    }
    let mut place: Map<FnId, FnId> = Map::new();
    let mut kept = Table::new();
    for (id, function) in m.funcs.iter() {
        if called.contains(&id) {
            place.insert(id, kept.push(function.clone()));
        }
    }
    m.funcs = kept;
    for i in all.iter_mut().flat_map(|f| f.insts.iter_mut()) {
        if let Op::Call(callee) = &mut i.1.op
            && let Some(&new) = place.get(callee)
        {
            *callee = new;
        }
    }
}

fn join_phis(f: &mut Function) {
    let mut same: Map<Value, Value> = Map::new();
    // Each round can only remove more phis, so this ends.
    loop {
        let mut found = false;
        for (id, i) in f.insts.iter() {
            let v = Value::Inst(id);
            if i.op != Op::Phi || same.contains_key(&v) {
                continue;
            }
            let mut only = None;
            let mut differs = false;
            for &a in f.args_of(i).iter().step_by(2) {
                let a = last(&same, a);
                if a == v || only == Some(a) {
                    continue;
                }
                differs |= only.is_some();
                only = Some(a);
            }
            if let Some(to) = only.filter(|_| !differs) {
                same.insert(v, to);
                found = true;
            }
        }
        if !found {
            break;
        }
    }
    replace(f, &same);
}

/// Whether the instruction does more than give a value. `read` has the variables that matter.
fn acts(f: &Function, i: InstId, m: &Module, read: &Set<InstId>) -> bool {
    match f.insts[i].op {
        Op::Store if variable(f, f.args(i)[0]).is_some_and(|v| !read.contains(&v)) => false,
        Op::Store | Op::Rmw(_) | Op::CmpXchg | Op::Br | Op::Switch | Op::Ret | Op::Unreachable => {
            true
        }
        Op::Call(callee) => {
            let at = m.funcs[callee].attributes as usize;
            let own = at.checked_sub(1).and_then(|at| m.attributes.get(at));
            let only_reads = own.is_some_and(|a| {
                a.iter().flat_map(|a| &a.1).any(|a| {
                    matches!(
                        a,
                        Attribute::Kind(attribute::READ_NONE | attribute::READ_ONLY)
                    )
                })
            });
            !only_reads
        }
        _ => false,
    }
}

fn drop_unused(f: &mut Function, m: &Module) {
    // What only wrote to a variable that is gone may have been the only one to read another one.
    let mut before = usize::MAX;
    let count = |f: &Function| f.blocks.iter().map(|b| b.1.len()).sum::<usize>();
    while count(f) < before {
        before = count(f);
        drop_once(f, m);
    }
}

fn drop_once(f: &mut Function, m: &Module) {
    let read = read_variables(f);
    let mut used: Table<InstId, bool> = Table::new();
    used.resize(f.insts.len(), false);
    let mut todo: List<InstId> = List::new();
    for (_, block) in f.blocks.iter() {
        for &i in block {
            if acts(f, i, m, &read) {
                used[i] = true;
                todo.push(i);
            }
        }
    }
    while let Some(i) = todo.pop() {
        for &a in f.args(i) {
            if let Value::Inst(a) = a
                && !used[a]
            {
                used[a] = true;
                todo.push(a);
            }
        }
    }
    for block in f.blocks.iter() {
        for &i in block.1 {
            if is_note(f, i, m) {
                used[i] = is_left(f, f.args(i)[0], &used);
            }
        }
    }
    let ids: List<BlockId> = f.blocks.ids().collect();
    for b in ids {
        f.blocks[b].retain(|&i| used[i]);
    }
    f.attached.retain(|a| used[a.0]);
}
