//! Turns nested regions into blocks and jumps.

use super::emit::Emitter;
use super::ir::{self as ll, BlockId, Cast, InstId as LlInst, Md, MdId, TyId, Value};
use slag_base::{List, Name, Range, Text, list, text};
use slag_ir::*;

/// Deeper code than this would need more stack than every machine has.
const MAX_DEPTH: u32 = 200;

/// What the metadata of a jump says about an `if` or `switch`.
const BRANCH: u32 = 1;
const FLATTEN: u32 = 2;

/// One of the ways to the end of a construct.
struct Exit {
    from: BlockId,
    values: List<Value>,
}

impl Exit {
    fn value(&self, n: usize) -> Value {
        nth(&self.values, n)
    }
}

/// Values are missing only after an error, and then nobody sees the result.
fn nth(values: &[Value], n: usize) -> Value {
    values.get(n).copied().unwrap_or(Value::Arg(0))
}

/// A construct that is being written and that a jump can leave.
pub struct Frame {
    inst: Option<InstId>,
    /// Where `break` goes.
    end: BlockId,
    exits: List<Exit>,
    /// Where `continue` goes, for a loop.
    step: Option<BlockId>,
    steps: List<Exit>,
    /// What the second region of a loop gave to `next`.
    next: Option<Exit>,
    /// Some jump goes from the inside to a construct further out.
    is_left: bool,
}

impl<'a> Emitter<'a> {
    fn open_frame(&mut self, inst: Option<InstId>) {
        let end = self.build.label();
        self.frames.push(Frame {
            inst,
            end,
            exits: List::new(),
            step: None,
            steps: List::new(),
            next: None,
            is_left: false,
        });
    }
    /// Writes the body of the entry point and gives what it returns. Afterwards the current block is the end of the function.
    ///
    /// Without a current block the function never ends.
    pub fn whole_body(&mut self) -> List<Value> {
        self.open_frame(None);
        self.region(self.b.root);
        let types = self.leaf_types(self.func.result);
        self.close_frame(&types)
    }
    fn close_frame(&mut self, types: &[TyId]) -> List<Value> {
        let Some(f) = self.frames.pop() else {
            return List::new();
        };
        self.meet(f.end, &f.exits, types)
    }
    /// Starts the block where several ways meet, and gives the values that depend on the way.
    fn meet(&mut self, at: BlockId, exits: &[Exit], types: &[TyId]) -> List<Value> {
        if exits.is_empty() {
            return types.iter().map(|&t| self.undef(t)).collect();
        }
        self.build.begin(at);
        let mut out = List::with_capacity(types.len());
        for (n, &t) in types.iter().enumerate() {
            let first = exits[0].value(n);
            if exits.iter().all(|e| e.value(n) == first) {
                out.push(first);
                continue;
            }
            let pairs: List<(Value, BlockId)> =
                exits.iter().map(|e| (e.value(n), e.from)).collect();
            out.push(Value::Inst(self.phi(t, &pairs)));
        }
        out
    }
    /// The LLVM types of the scalars of several values.
    fn types_of(&mut self, values: Range<ValueId>) -> List<TyId> {
        let mut out = List::new();
        for v in values.iter() {
            out.append(&mut self.leaf_types(self.b.values[v]));
        }
        out
    }
    /// Gives several values their scalars.
    fn set_all(&mut self, values: Range<ValueId>, leaves: &[Value]) {
        let mut at = 0;
        for v in values.iter() {
            let n = self.leaf_count(self.b.values[v]) as usize;
            self.set_leaves(v, leaves.get(at..at + n).unwrap_or(&[]));
            at += n;
        }
    }
    pub fn region(&mut self, r: RegionId) {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            self.unsupported("code that is nested so deeply in DXIL");
        } else {
            self.build.open_scope();
            let spills = self.spills.len();
            for &i in self.b.insts_of(r) {
                // What comes after a jump never runs.
                if self.has_failed() || self.build.block.is_none() {
                    break;
                }
                self.loc = self.b.insts[i].loc;
                self.describe_waiting();
                self.instruction(i);
                self.introduce(self.b.insts[i].results);
            }
            self.spills.truncate(spills);
            self.build.close_scope();
        }
        self.depth -= 1;
    }
    /// Handles the instructions with regions and the jumps. Tells whether it was one.
    pub fn control(&mut self, id: InstId) -> bool {
        let i = &self.b.insts[id];
        match i.op {
            Op::Block => {
                self.open_frame(Some(id));
                self.region(i.regions.at(0));
                let types = self.types_of(i.results);
                let v = self.close_frame(&types);
                self.set_all(i.results, &v);
            }
            Op::If => self.branches(id),
            Op::Switch => self.switch(id),
            Op::Loop => self.repeat(id),
            Op::Break | Op::Continue | Op::Next | Op::Return => self.leave(i),
            Op::Unreachable => {
                // LLVM's own instruction for this is not allowed in DXIL, so the way ends where the function does.
                let types = self.leaf_types(self.func.result);
                let values = types.iter().map(|&t| self.undef(t)).collect();
                if let Some(from) = self.build.block {
                    self.frames.iter_mut().for_each(|f| f.is_left = true);
                    let end = self.frames[0].end;
                    self.frames[0].exits.push(Exit { from, values });
                    self.jump(end);
                }
            }
            Op::Fallthrough => {
                self.internal(text!("`fallthrough` is not removed for DXIL"));
            }
            _ => return false,
        }
        true
    }
    fn leave(&mut self, i: &Inst) {
        let at = match i.op {
            Op::Return => Some(0),
            _ => self
                .frames
                .iter()
                .rposition(|f| f.inst == Some(InstId(i.data))),
        };
        let Some(at) = at else {
            self.internal(text!("a `{}` leaves nothing", i.op.name()));
            return;
        };
        let mut values = List::new();
        for &v in self.b.args.slice(i.args) {
            values.append(&mut self.leaves(v));
        }
        let Some(from) = self.build.block else { return };
        let exit = Exit { from, values };
        for f in self.frames.iter_mut().skip(at + 1) {
            f.is_left = true;
        }
        let f = &mut self.frames[at];
        let to = match i.op {
            Op::Continue => {
                f.steps.push(exit);
                f.step
            }
            Op::Next => {
                // The loop itself makes the jump, because it knows its first block.
                f.next = Some(exit);
                return;
            }
            _ => {
                f.exits.push(exit);
                Some(f.end)
            }
        };
        match to {
            Some(to) => self.jump(to),
            None => {
                self.internal(text!("`continue` outside of a loop"));
            }
        }
    }
    /// Whether a region does nothing but leave the instruction that it belongs to.
    fn is_empty(&self, id: InstId, r: RegionId) -> bool {
        match self.b.insts_of(r) {
            [only] => {
                let i = &self.b.insts[*only];
                i.op == Op::Break && i.data == id.0
            }
            _ => false,
        }
    }
    fn branches(&mut self, id: InstId) {
        let i = &self.b.insts[id];
        let cond = self.first_leaf(id);
        self.open_frame(Some(id));
        let end = self.frames.last().map_or(BlockId(0), |f| f.end);
        let regions = [i.regions.at(0), i.regions.at(1)];
        // An empty side needs no block. With two of them, the values could not be told apart by where they come from.
        let empty = regions.map(|r| self.is_empty(id, r));
        let direct = [empty[0] && !empty[1], empty[1]];
        let mut targets = [end; 2];
        for (n, t) in targets.iter_mut().enumerate() {
            if !direct[n] {
                *t = self.build.label();
            }
        }
        for n in 0..2 {
            if direct[n]
                && let [only] = self.b.insts_of(regions[n])
                && let Some(from) = self.build.block
            {
                let mut values = List::new();
                for &v in self.b.args(*only) {
                    values.append(&mut self.leaves(v));
                }
                if let Some(f) = self.frames.last_mut() {
                    f.exits.push(Exit { from, values });
                }
            }
        }
        let jump = self.branch(cond, targets[0], targets[1]);
        self.hint(jump, i.flags);
        for n in 0..2 {
            if !direct[n] {
                self.build.begin(targets[n]);
                self.region(regions[n]);
            }
        }
        let types = self.types_of(i.results);
        let v = self.close_frame(&types);
        self.set_all(i.results, &v);
    }
    fn switch(&mut self, id: InstId) {
        let i = &self.b.insts[id];
        let value = self.first_leaf(id);
        self.open_frame(Some(id));
        let end = self.frames.last().map_or(BlockId(0), |f| f.end);
        let cases = self.b.cases_of(id);
        let mut starts = List::new();
        let mut args = list![value, Value::Block(end)];
        for c in cases {
            let start = self.build.label();
            starts.push(start);
            if c.default {
                args[1] = Value::Block(start);
            }
            for &v in self.b.args.slice(c.values) {
                let v = self.leaf(v);
                // A second case with the same value could never run, and LLVM does not take it.
                if !args[2..].iter().step_by(2).any(|&other| other == v) {
                    args.push(v);
                    args.push(Value::Block(start));
                }
            }
        }
        let types = self.types_of(i.results);
        if args[1] == Value::Block(end)
            && let Some(from) = self.build.block
        {
            let values = types.iter().map(|&t| self.undef(t)).collect();
            if let Some(f) = self.frames.last_mut() {
                f.exits.push(Exit { from, values });
            }
        }
        let jump = self.inst(ll::Op::Switch, self.t.void, &args, 0);
        self.hint(jump, i.flags);
        for (r, &start) in i.regions.iter().zip(&starts) {
            let is_used = args[1..].contains(&Value::Block(start));
            if is_used {
                self.build.begin(start);
                self.region(r);
            }
        }
        let v = self.close_frame(&types);
        self.set_all(i.results, &v);
    }
    fn repeat(&mut self, id: InstId) {
        let i = &self.b.insts[id];
        let (body, step) = (i.regions.at(0), i.regions.at(1));
        let mut first = List::new();
        for &v in self.b.args(id) {
            first.append(&mut self.leaves(v));
        }
        let Some(before) = self.build.block else {
            return;
        };
        let header = self.build.label();
        self.jump(header);
        self.build.begin(header);
        // The values of the next round are not known yet, so the pairs are given at the end.
        let params = self.b.regions[body].params;
        let types = self.types_of(params);
        let phis: List<LlInst> = types.iter().map(|&t| self.phi(t, &[])).collect();
        let values: List<Value> = phis.iter().map(|&p| Value::Inst(p)).collect();
        self.set_all(params, &values);
        self.introduce(params);

        self.open_frame(Some(id));
        let at = self.frames.len() - 1;
        let next = self.build.label();
        self.frames[at].step = Some(next);
        self.region(body);
        let steps = core::mem::take(&mut self.frames[at].steps);
        let mut last = None;
        if !steps.is_empty() {
            let params = self.b.regions[step].params;
            let types = self.types_of(params);
            let v = self.meet(next, &steps, &types);
            self.set_all(params, &v);
            self.introduce(params);
            self.region(step);
            last = self.frames[at].next.take();
            if let Some(l) = &last {
                // The code of the region may have changed the block since `next` was found.
                self.build.block = Some(l.from);
                let args = [Value::Block(header)];
                let jump = self.inst(ll::Op::Br, self.t.void, &args, 0);
                self.build.block = None;
                self.repetition_hint(jump, i.flags);
                let f = &self.frames[at];
                if f.exits.is_empty() && !f.is_left {
                    self.loc = i.loc;
                    self.exceeds(
                        text!("this loop never ends, which Direct3D does not allow"),
                        "give the loop a condition or a `break`",
                    );
                }
            }
        }
        for (n, &phi) in phis.iter().enumerate() {
            let mut pairs = list![(nth(&first, n), before)];
            if let Some(l) = &last {
                pairs.push((l.value(n), l.from));
            }
            self.set_phi(phi, &pairs);
        }
        let types = self.types_of(i.results);
        let v = self.close_frame(&types);
        self.set_all(i.results, &v);
    }

    // What the source says about jumps.

    fn attach(&mut self, to: Value, kind: &str, node: MdId) {
        if let Value::Inst(i) = to {
            let kind = self.out.kind(kind);
            self.build.f.attached.push((i, kind, node));
        }
    }
    fn hint(&mut self, jump: Value, flags: u16) {
        let hint = if flags & flags::BRANCH != 0 {
            BRANCH
        } else if flags & flags::FLATTEN != 0 {
            FLATTEN
        } else {
            return;
        };
        let name = self.out.md_text("dx.controlflow.hints");
        let hint = self.out.md_int(32, hint);
        let node = self.out.add_md(Md::Node {
            distinct: true,
            items: list![Some(name), Some(hint)],
        });
        self.attach(jump, "dx.controlflow.hints", node);
    }
    fn repetition_hint(&mut self, jump: Value, flags: u16) {
        let text = if flags & (flags::UNROLL | flags::FORCE_UNROLL) != 0 {
            "llvm.loop.unroll.full"
        } else if flags & flags::KEEP_LOOP != 0 {
            "llvm.loop.unroll.disable"
        } else {
            return;
        };
        let text = self.out.md_text(text);
        let hint = self.out.md_node(list![Some(text)]);
        // The first item is the node itself, so that no two loops share one.
        let node = self.out.add_md(Md::Node {
            distinct: true,
            items: list![None, Some(hint)],
        });
        if let Md::Node { items, .. } = &mut self.out.metadata[node] {
            items[0] = Some(node);
        }
        self.attach(jump, "llvm.loop", node);
    }

    /// The index of an element as the 32 bits that D3D has for it.
    pub fn index(&mut self, v: Val) -> Value {
        let s = self.scalar_of(v).unwrap_or(Scalar::U32);
        let i = self.leaf(v);
        let int = self.t.int;
        match s.bits() {
            32 => i,
            64 => self.cast(Cast::Trunc, i, int),
            _ if s.is_signed() => self.cast(Cast::SExt, i, int),
            _ => self.cast(Cast::ZExt, i, int),
        }
    }
    pub fn name_of(&self, n: Name) -> Text {
        self.names.get(n).into()
    }
}
