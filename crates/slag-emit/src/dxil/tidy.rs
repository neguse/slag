//! Removes what nobody uses from a function that is finished.

use super::ir::{
    Attribute, BlockId, Const, FnId, Function, InstId, Module, Op, Value, VarId, attribute,
};
use slag_base::{List, Map, Set, Table};

/// Replaces phis that always give one value, and drops instructions whose results are not used.
pub fn tidy(f: &mut Function, m: &mut Module) {
    join_phis(f);
    drop_unused(f, m);
    drop_functions(f, m);
    drop_variables(f, m);
    fill_undefined(f, m);
}

/// Drops variables of the module that no instruction uses any more, which the validator refuses.
fn drop_variables(f: &mut Function, m: &mut Module) {
    let mut used: Set<VarId> = Set::new();
    for (_, block) in f.blocks.iter() {
        for a in block.iter().flat_map(|&i| f.args(i)) {
            if let Value::Var(v) = *a {
                used.insert(v);
            }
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
    for a in f.args.iter_mut() {
        if let Value::Var(v) = a
            && let Some(&new) = place.get(v)
        {
            *v = new;
        }
    }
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

/// Drops declarations that nobody calls any more, which the validator refuses.
fn drop_functions(f: &mut Function, m: &mut Module) {
    let mut called: Set<FnId> = Set::new();
    for (_, block) in f.blocks.iter() {
        for &i in block {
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
    for i in f.insts.iter_mut() {
        if let Op::Call(callee) = &mut i.1.op
            && let Some(&new) = place.get(callee)
        {
            *callee = new;
        }
    }
}

fn join_phis(f: &mut Function) {
    let mut same: Map<Value, Value> = Map::new();
    let find = |same: &Map<Value, Value>, mut v: Value| {
        while let Some(&to) = same.get(&v) {
            v = to;
        }
        v
    };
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
                let a = find(&same, a);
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
    for a in f.args.iter_mut() {
        *a = find(&same, *a);
    }
    for block in f.blocks.iter_mut() {
        block.1.retain(|&i| !same.contains_key(&Value::Inst(i)));
    }
}

/// Whether the instruction does more than give a value.
fn acts(f: &Function, i: InstId, m: &Module) -> bool {
    match f.insts[i].op {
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
    let mut used: Table<InstId, bool> = Table::new();
    used.resize(f.insts.len(), false);
    let mut todo: List<InstId> = List::new();
    for (_, block) in f.blocks.iter() {
        for &i in block {
            if acts(f, i, m) {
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
    let ids: List<BlockId> = f.blocks.ids().collect();
    for b in ids {
        f.blocks[b].retain(|&i| used[i]);
    }
    f.attached.retain(|a| used[a.0]);
}
