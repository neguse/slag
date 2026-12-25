//! Which inputs of a shader each of its outputs depends on.
//!
//! The runtime needs it to know what it has to compute again when only one input differs between views.
//! It is right to name too many inputs and wrong to leave one out.

use super::emit::Emitter;
use super::ir::{BlockId, Function, InstId, Op, Value};
use super::module::side_of;
use super::signature::{Element, STREAMS, Side};
use super::table::op;
use slag_base::{Id, List, Map, Set, Table, list};
use slag_ir::Stage;

/// Which of some outputs depend on which of some inputs. Both are counted by component: four for each register.
#[derive(Default, Debug)]
pub struct Reach {
    inputs: u32,
    outputs: u32,
    /// The outputs that depend on the number of the view.
    pub on_view: List<u32>,
    /// For each input the outputs that depend on it.
    pub on_inputs: List<List<u32>>,
}

impl Reach {
    fn new(inputs: u32, outputs: u32) -> Reach {
        let mut none = List::new();
        none.resize(outputs.div_ceil(32) as usize, 0);
        let mut on_inputs = List::new();
        on_inputs.resize(inputs as usize, none.clone());
        Reach {
            inputs,
            outputs,
            on_view: none,
            on_inputs,
        }
    }
    fn add_view(&mut self, output: u32) {
        if let Some(w) = self.on_view.get_mut(output as usize / 32) {
            *w |= 1 << (output % 32);
        }
    }
    fn add(&mut self, input: u32, output: u32) {
        if let Some(l) = self.on_inputs.get_mut(input as usize)
            && let Some(w) = l.get_mut(output as usize / 32)
        {
            *w |= 1 << (output % 32);
        }
    }
    fn has(words: &[u32], output: u32) -> bool {
        let word = words.get(output as usize / 32);
        word.is_some_and(|w| w & 1 << (output % 32) != 0)
    }
}

#[derive(Default, Debug)]
pub struct Dependencies {
    /// For each stream that the stage can have, how its outputs depend on the inputs.
    pub outputs: List<Reach>,
    /// How what a hull shader gives for the patch depends on the inputs, or the outputs of a domain shader on what it gets for the patch.
    pub patch: Option<Reach>,
    /// The values of the patch are inputs.
    takes_patch: bool,
}

impl Dependencies {
    /// The numbers as metadata has them.
    pub fn words(&self, uses_view: bool) -> List<u32> {
        let mut out = List::new();
        out.extend(self.outputs.first().map(|r| r.inputs));
        for r in &self.outputs {
            out.push(r.outputs);
            if uses_view {
                out.extend_from_slice(&r.on_view);
            }
            r.on_inputs.iter().for_each(|i| out.extend_from_slice(i));
        }
        if let Some(p) = &self.patch {
            out.push(if self.takes_patch {
                p.inputs
            } else {
                p.outputs
            });
            if uses_view && !self.takes_patch {
                out.extend_from_slice(&p.on_view);
            }
            p.on_inputs.iter().for_each(|i| out.extend_from_slice(i));
        }
        out
    }
}

/// The components up to the last one that has a place.
fn count(elements: &[Element], stream: u8) -> u32 {
    let ends = elements
        .iter()
        .filter(|e| e.stream == stream)
        .filter_map(|e| Some((e.row? + e.rows - 1) * 4 + e.col as u32 + e.cols as u32));
    ends.max().unwrap_or(0)
}

/// Something that comes into a shader.
enum Source {
    View,
    /// A component of a side.
    Of(Side, u32),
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
pub fn deciders(f: &Function) -> Table<BlockId, List<BlockId>> {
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

/// Whether an operation gives a number to the next stage.
fn is_write(op: u16) -> bool {
    matches!(
        op,
        op::STORE_OUTPUT
            | op::STORE_PATCH_CONSTANT
            | op::STORE_VERTEX_OUTPUT
            | op::STORE_PRIMITIVE_OUTPUT
    )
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
    /// The stream and the places of the components that an operation of [`side_of`] can read or write.
    fn components_of(&self, side: Side, args: &[Value]) -> Option<(u8, List<u32>)> {
        let e = self
            .side(side)
            .elements
            .get(self.out.as_int(args[0])? as usize)?;
        let [row, col] = [args[1], args[2]].map(|v| self.out.as_int(v));
        let (first, col) = (e.row?, e.col as u32 + col? as u32);
        let rows = match row {
            Some(n) => n as u32..n as u32 + 1,
            None => 0..e.rows,
        };
        Some((e.stream, rows.map(|n| (first + n) * 4 + col).collect()))
    }
    /// Finds out what the outputs of the finished shader depend on.
    pub fn dependencies(&self) -> Dependencies {
        let stage = self.stage();
        let streams = match stage {
            Some(Stage::Geometry) => STREAMS as u8,
            _ => 1,
        };
        let inputs = count(&self.inputs.elements, 0);
        let mut outputs: List<Reach> = (0..streams)
            .map(|n| Reach::new(inputs, count(&self.outputs.elements, n)))
            .collect();
        let values = count(&self.patch.elements, 0);
        let takes_patch = stage == Some(Stage::Domain);
        let mut patch = match stage {
            Some(Stage::Hull | Stage::Mesh) => Some(Reach::new(inputs, values)),
            Some(Stage::Domain) => Some(Reach::new(values, outputs[0].outputs)),
            _ => None,
        };
        let before = self.before.as_ref().map(|b| &b.code);
        for f in before.into_iter().chain([&self.build.f]) {
            self.follow(f, |to, from| match (to, from) {
                ((Side::Patch, _, to), from) => {
                    let Some(patch) = &mut patch else { return };
                    let points = &outputs[0];
                    match from {
                        Source::View => patch.add_view(to),
                        Source::Of(Side::Output, n) => {
                            // What the first function put into a point comes from the inputs too.
                            if Reach::has(&points.on_view, n) {
                                patch.add_view(to);
                            }
                            for (i, reached) in (0..).zip(&points.on_inputs) {
                                if Reach::has(reached, n) {
                                    patch.add(i, to);
                                }
                            }
                        }
                        Source::Of(_, n) => patch.add(n, to),
                    }
                }
                ((_, stream, to), Source::View) => outputs[stream as usize].add_view(to),
                ((_, _, to), Source::Of(Side::Patch, n)) => {
                    if let Some(patch) = &mut patch {
                        patch.add(n, to);
                    }
                }
                ((_, stream, to), Source::Of(_, n)) => outputs[stream as usize].add(n, to),
            });
        }
        Dependencies {
            outputs,
            patch,
            takes_patch,
        }
    }
    /// Tells for each output that a function writes, given by its side, its stream and its number, what it depends on.
    fn follow(&self, f: &Function, mut tell: impl FnMut((Side, u8, u32), Source)) {
        let deciders = deciders(f);
        let mut block_of: Map<InstId, BlockId> = Map::new();
        let mut stores: Map<Value, List<InstId>> = Map::new();
        let mut writes: List<((Side, u8, u32), InstId)> = List::new();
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
                if let Some((op, args)) = self.operation(f, i)
                    && is_write(op)
                    && let Some(side) = side_of(op)
                    && let Some((stream, all)) = self.components_of(side, args)
                {
                    writes.extend(all.iter().map(|&n| ((side, stream, n), i)));
                }
            }
        }
        for (output, write) in writes {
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
                if let Some((op, args)) = self.operation(f, i) {
                    if op == op::VIEW_ID {
                        tell(output, Source::View);
                    } else if !is_write(op)
                        && let Some(side) = side_of(op)
                        && let Some((_, all)) = self.components_of(side, args)
                    {
                        all.iter().for_each(|&n| tell(output, Source::Of(side, n)));
                    }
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
    }
}
