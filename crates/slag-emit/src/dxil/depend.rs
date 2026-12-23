//! Which inputs of a shader each of its outputs depends on.
//!
//! The runtime needs it to know what it has to compute again when only one input differs between views.
//! It is right to name too many inputs and wrong to leave one out.

use super::emit::Emitter;
use super::ir::{BlockId, Function, InstId, Op, Value};
use super::signature::Element;
use super::table::op;
use slag_base::{Id, List, Map, Set, Table, list};

/// Inputs and outputs are counted by component: four for each register.
#[derive(Default, Debug)]
pub struct Dependencies {
    pub inputs: u32,
    pub outputs: u32,
    /// The outputs that depend on the number of the view.
    pub on_view: List<u32>,
    /// For each input the outputs that depend on it.
    pub on_inputs: List<List<u32>>,
}

impl Dependencies {
    /// The numbers as metadata has them.
    pub fn words(&self, uses_view: bool) -> List<u32> {
        let mut out = list![self.inputs, self.outputs];
        if uses_view {
            out.extend_from_slice(&self.on_view);
        }
        for i in &self.on_inputs {
            out.extend_from_slice(i);
        }
        out
    }
}

/// The components up to the last one that has a place.
fn count(elements: &[Element]) -> u32 {
    let ends = elements
        .iter()
        .filter_map(|e| Some((e.row? + e.rows - 1) * 4 + e.col as u32 + e.cols as u32));
    ends.max().unwrap_or(0)
}

/// The variable behind an address.
fn root(e: &Emitter, f: &Function, mut v: Value) -> Value {
    loop {
        v = match v {
            Value::Inst(i) if matches!(f.insts[i].op, Op::Gep | Op::Cast(_)) => f.args(i)[0],
            Value::Const(c) => match e.out.constant(c) {
                super::ir::Const::Gep { args, .. } => args[0],
                _ => return v,
            },
            _ => return v,
        };
    }
}

/// For each block the blocks whose last instruction decides whether it runs.
fn deciders(f: &Function) -> Table<BlockId, List<BlockId>> {
    let n = f.blocks.len();
    let mut out: Table<BlockId, List<BlockId>> = Table::new();
    out.resize(n, List::new());
    // The end of the function is a block of its own behind all others.
    let end = n;
    let mut after: List<List<usize>> = List::new();
    let mut before: List<List<usize>> = List::new();
    before.resize(n + 1, List::new());
    for b in f.blocks.ids() {
        let mut next: List<usize> = f.successors(b).iter().map(|s| s.index()).collect();
        if next.is_empty() {
            next.push(end);
        }
        for &s in &next {
            before[s].push(b.index());
        }
        after.push(next);
    }
    // The order in which a walk back from the end leaves the blocks.
    let mut rank: List<usize> = List::new();
    rank.resize(n + 1, usize::MAX);
    let mut order: List<usize> = List::new();
    let mut seen: List<bool> = List::new();
    seen.resize(n + 1, false);
    let walk = |from: usize,
                seen: &mut List<bool>,
                rank: &mut List<usize>,
                order: &mut List<usize>,
                before: &List<List<usize>>| {
        let mut todo = list![(from, 0)];
        seen[from] = true;
        while let Some((b, at)) = todo.pop() {
            match before[b].get(at) {
                Some(&p) => {
                    todo.push((b, at + 1));
                    if !seen[p] {
                        seen[p] = true;
                        todo.push((p, 0));
                    }
                }
                None => {
                    rank[b] = order.len();
                    order.push(b);
                }
            }
        }
    };
    // Blocks of a loop without an end reach nothing. One of them counts as if it left the function.
    loop {
        rank.iter_mut().for_each(|r| *r = usize::MAX);
        seen.iter_mut().for_each(|s| *s = false);
        order.clear();
        walk(end, &mut seen, &mut rank, &mut order, &before);
        let Some(lost) = (0..n).rev().find(|&b| !seen[b]) else {
            break;
        };
        after[lost].push(end);
        before[end].push(lost);
    }
    // The nearest block through which every way from a block to the end leads.
    let mut nearest: List<usize> = List::new();
    nearest.resize(n + 1, usize::MAX);
    nearest[end] = end;
    let mut changed = true;
    while changed {
        changed = false;
        for &b in order.iter().rev() {
            if b == end {
                continue;
            }
            let mut new = usize::MAX;
            for &s in &after[b] {
                if nearest[s] == usize::MAX {
                    continue;
                }
                new = if new == usize::MAX {
                    s
                } else {
                    meet(&nearest, &rank, new, s)
                };
            }
            if new != nearest[b] {
                nearest[b] = new;
                changed = true;
            }
        }
    }
    for b in f.blocks.ids() {
        let a = b.index();
        if after[a].len() < 2 {
            continue;
        }
        for &s in &after[a] {
            let mut at = s;
            while at != nearest[a] && at != end && at != usize::MAX {
                let list = &mut out[BlockId::new(at)];
                if !list.contains(&b) {
                    list.push(b);
                }
                at = nearest[at];
            }
        }
    }
    out
}

fn meet(nearest: &List<usize>, rank: &List<usize>, mut a: usize, mut b: usize) -> usize {
    while a != b {
        if rank[a] < rank[b] {
            a = nearest[a];
        } else {
            b = nearest[b];
        }
    }
    a
}

impl Emitter<'_> {
    /// The number of an operation and its arguments, if the instruction is a call of one.
    pub fn operation<'f>(&self, f: &'f Function, i: InstId) -> Option<(u16, &'f [Value])> {
        if !matches!(f.insts[i].op, Op::Call(_)) {
            return None;
        }
        let (&number, args) = f.args(i).split_first()?;
        Some((self.out.as_int(number)? as u16, args))
    }
    /// The place of a component among all that go through a call of `loadInput` or `storeOutput`.
    fn component_of(&self, elements: &[Element], args: &[Value]) -> Option<u32> {
        let e = elements.get(self.out.as_int(args[0])? as usize)?;
        let [row, col] = [args[1], args[2]].map(|v| self.out.as_int(v));
        Some((e.row? + row? as u32) * 4 + e.col as u32 + col? as u32)
    }
    /// Finds out what the outputs of the finished function depend on.
    pub fn dependencies(&self, f: &Function) -> Dependencies {
        let mut out = Dependencies {
            inputs: count(&self.inputs.elements),
            outputs: count(&self.outputs.elements),
            ..Dependencies::default()
        };
        let words = out.outputs.div_ceil(32) as usize;
        out.on_view.resize(words, 0);
        let mut none = List::new();
        none.resize(words, 0);
        out.on_inputs.resize(out.inputs as usize, none);

        let deciders = deciders(f);
        let mut block_of: Map<InstId, BlockId> = Map::new();
        let mut stores: Map<Value, List<InstId>> = Map::new();
        let mut writes: List<(u32, InstId)> = List::new();
        for (b, block) in f.blocks.iter() {
            for &i in block {
                block_of.insert(i, b);
                match f.insts[i].op {
                    Op::Store | Op::Rmw(_) | Op::CmpXchg => {
                        let to = root(self, f, f.args(i)[0]);
                        match stores.get_mut(&to) {
                            Some(l) => l.push(i),
                            None => {
                                stores.insert(to, list![i]);
                            }
                        }
                    }
                    _ => {}
                }
                if let Some((op::STORE_OUTPUT, args)) = self.operation(f, i)
                    && let Some(n) = self.component_of(&self.outputs.elements, args)
                {
                    writes.push((n, i));
                }
            }
        }
        for (output, write) in writes {
            let (word, bit) = (output as usize / 32, 1 << (output % 32));
            let mut seen: Set<InstId> = Set::new();
            let mut todo = list![write];
            seen.insert(write);
            while let Some(i) = todo.pop() {
                let add = |i: InstId, seen: &mut Set<InstId>, todo: &mut List<InstId>| {
                    if seen.insert(i) {
                        todo.push(i);
                    }
                };
                let decide = |b: BlockId, seen: &mut Set<InstId>, todo: &mut List<InstId>| {
                    for &d in &deciders[b] {
                        if let Some(&last) = f.blocks[d].last() {
                            add(last, seen, todo);
                        }
                    }
                };
                match self.operation(f, i) {
                    Some((
                        op::LOAD_INPUT
                        | op::ATTRIBUTE_AT_VERTEX
                        | op::EVAL_CENTROID
                        | op::EVAL_SAMPLE_INDEX
                        | op::EVAL_SNAPPED,
                        args,
                    )) => {
                        if let Some(n) = self.component_of(&self.inputs.elements, args) {
                            out.on_inputs[n as usize][word] |= bit;
                        }
                    }
                    Some((op::VIEW_ID, _)) => out.on_view[word] |= bit,
                    _ => {}
                }
                for &a in f.args(i) {
                    match a {
                        Value::Inst(a) => add(a, &mut seen, &mut todo),
                        // Which value a phi gives depends on the way that led to it.
                        Value::Block(b) if f.insts[i].op == Op::Phi => {
                            decide(b, &mut seen, &mut todo);
                            if f.successors(b).len() > 1
                                && let Some(&last) = f.blocks[b].last()
                            {
                                add(last, &mut seen, &mut todo);
                            }
                        }
                        _ => {}
                    }
                }
                if matches!(f.insts[i].op, Op::Load | Op::Rmw(_) | Op::CmpXchg)
                    && let Some(l) = stores.get(&root(self, f, f.args(i)[0]))
                {
                    for &s in l {
                        add(s, &mut seen, &mut todo);
                    }
                }
                if let Some(&b) = block_of.get(&i) {
                    decide(b, &mut seen, &mut todo);
                }
            }
        }
        out
    }
}
