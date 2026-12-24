//! The ways through a body, as a graph.
//!
//! Regions say what belongs together. Whoever asks whether one instruction can run after another needs the jumps instead.

use slag_base::{Id, List, Map, Range, Set, Table, id, list};
use slag_ir::{Body, InstId, Op, OrderId, Phase, Val};

id!(
    /// Instructions that run one after the other, all or none of them. Only the last one has regions or jumps.
    BlockId,
    WayId,
    EndId
);

/// A way from the end of one block to the start of another.
#[derive(Clone, Copy, Debug)]
pub struct Way {
    pub from: BlockId,
    pub to: BlockId,
    /// The jump, or the instruction whose region starts.
    pub by: InstId,
}

#[derive(Clone, Debug)]
pub struct Flow {
    /// The first block is where the function starts.
    pub blocks: Table<BlockId, Range<OrderId>>,
    pub ways: Table<WayId, Way>,
    /// The block of each instruction, and where it stands in the order of the body.
    at: Table<InstId, (BlockId, OrderId)>,
    /// What follows an instruction with regions, and the first block of its first region. Those of the others come right behind it.
    around: Map<InstId, (BlockId, BlockId)>,
    /// The region of each block: the instruction that it belongs to, and its number there.
    within: Table<BlockId, Option<(InstId, usize)>>,
    /// The cases of a `switch` that run on into the next one.
    pub falls: Set<(InstId, usize)>,
    out: Ends,
    into: Ends,
}

/// The ways that a block has at one of its ends.
#[derive(Clone, Default, Debug)]
struct Ends {
    ways: Table<EndId, WayId>,
    of: Table<BlockId, Range<EndId>>,
}

impl Ends {
    fn new(blocks: usize, ways: &Table<WayId, Way>, end: impl Fn(&Way) -> BlockId) -> Ends {
        let mut all: List<WayId> = ways.ids().collect();
        all.sort_by_key(|&w| (end(&ways[w]), w));
        let mut e = Ends::default();
        e.of.resize(blocks, Range::EMPTY);
        for w in all {
            let b = end(&ways[w]);
            let at = e.ways.push(w).0;
            let start = match e.of[b].is_empty() {
                true => at,
                false => e.of[b].start,
            };
            e.of[b] = Range::new(start, at + 1);
        }
        e
    }
    fn at(&self, b: BlockId) -> &[WayId] {
        self.ways.slice(self.of[b])
    }
}

impl Flow {
    /// `known` gives the value of a condition that does not change. The side that never runs is not in the graph.
    pub fn new<P: Phase>(body: &Body<P>, known: impl Fn(InstId, Val) -> Option<i64>) -> Flow {
        let mut f = Flow {
            blocks: Table::new(),
            ways: Table::new(),
            at: Table::new(),
            around: Map::new(),
            within: Table::new(),
            falls: Set::new(),
            out: Ends::default(),
            into: Ends::default(),
        };
        f.at.resize(body.insts.len(), (BlockId(0), OrderId(u32::MAX)));
        let start = f.block(None);
        let mut open = list![(body.root, start, None)];
        while let Some((region, mut block, owner)) = open.pop() {
            let whole = body.regions[region].insts;
            f.blocks[block] = whole;
            for o in whole.iter() {
                let id = body.order[o];
                let i = &body.insts[id];
                f.at[id] = (block, o);
                if !i.op.has_regions() && !i.op.is_terminator() {
                    continue;
                }
                f.blocks[block].end = o.0 + 1;
                if i.op.is_terminator() {
                    let to = match i.op {
                        Op::Break => f.after(InstId(i.data)),
                        Op::Continue => f.entry(InstId(i.data), 1),
                        Op::Next => f.entry(InstId(i.data), 0),
                        Op::Fallthrough => owner.and_then(|(id, k)| {
                            f.falls.insert((id, k));
                            f.entry(id, k + 1)
                        }),
                        _ => None,
                    };
                    if let Some(to) = to {
                        f.way(block, to, id);
                    }
                    continue;
                }
                let after = f.block(owner);
                f.around.insert(id, (after, f.blocks.next_id()));
                for (k, r) in i.regions.iter().enumerate() {
                    let entry = f.block(Some((id, k)));
                    open.push((r, entry, Some((id, k))));
                }
                let cond = body.args(id).first().and_then(|&c| known(id, c));
                for k in 0..i.regions.len() {
                    let runs = match (i.op, cond) {
                        (Op::If, Some(c)) => (c != 0) == (k == 0),
                        (Op::Loop, _) => k == 0,
                        _ => true,
                    };
                    if let (true, Some(to)) = (runs, f.entry(id, k)) {
                        f.way(block, to, id);
                    }
                }
                block = after;
                f.blocks[block] = Range::new(o.0 + 1, whole.end);
            }
        }
        f.out = Ends::new(f.blocks.len(), &f.ways, |w| w.from);
        f.into = Ends::new(f.blocks.len(), &f.ways, |w| w.to);
        f
    }
    fn block(&mut self, within: Option<(InstId, usize)>) -> BlockId {
        self.within.push(within);
        self.blocks.push(Range::EMPTY)
    }
    fn way(&mut self, from: BlockId, to: BlockId, by: InstId) {
        self.ways.push(Way { from, to, by });
    }
    /// The block that runs after an instruction with regions.
    pub fn after(&self, id: InstId) -> Option<BlockId> {
        self.around.get(&id).map(|a| a.0)
    }
    /// The block with which region `index` of an instruction starts.
    pub fn entry(&self, id: InstId, index: usize) -> Option<BlockId> {
        let first = self.around.get(&id)?.1;
        Some(BlockId::new(first.index() + index))
    }
    /// The regions around a block, from the inside to the outside, each with the instruction that it belongs to.
    pub fn sides_of(&self, b: BlockId) -> impl Iterator<Item = (InstId, usize)> {
        let around = |&(id, _): &(InstId, usize)| self.within[self.block_of(id)];
        core::iter::successors(self.within[b], around)
    }
    pub fn block_of(&self, id: InstId) -> BlockId {
        self.at[id].0
    }
    pub fn place(&self, id: InstId) -> OrderId {
        self.at[id].1
    }
    pub fn ways_to(&self, b: BlockId) -> impl Iterator<Item = &Way> {
        self.into.at(b).iter().map(|&w| &self.ways[w])
    }
    pub fn ways_from(&self, b: BlockId) -> impl Iterator<Item = &Way> {
        self.out.at(b).iter().map(|&w| &self.ways[w])
    }
    /// The blocks that can run after a way through one of `from`, whether they are among them or not.
    pub fn behind(&self, from: impl IntoIterator<Item = BlockId>) -> Set<BlockId> {
        let mut found = Set::new();
        let mut open: List<BlockId> = from.into_iter().collect();
        while let Some(b) = open.pop() {
            for &w in self.out.at(b) {
                let to = self.ways[w].to;
                if found.insert(to) {
                    open.push(to);
                }
            }
        }
        found
    }
    /// The blocks that can be reached from `start` without going through one of `walls`, which are among the result themselves.
    ///
    /// `takes` says whether a block is left on a way after it was entered on another one.
    pub fn reached(
        &self,
        start: BlockId,
        walls: &Set<BlockId>,
        takes: impl Fn(Option<&Way>, &Way) -> bool,
    ) -> Set<BlockId> {
        let mut found = Set::from_iter([start]);
        let mut seen = Set::new();
        let mut open = list![(start, None)];
        while let Some((b, came)) = open.pop() {
            if walls.contains(&b) {
                continue;
            }
            for &w in self.out.at(b) {
                let came = came.map(|w: WayId| &self.ways[w]);
                if takes(came, &self.ways[w]) && seen.insert(w) {
                    let to = self.ways[w].to;
                    found.insert(to);
                    open.push((to, Some(w)));
                }
            }
        }
        found
    }
}

/// The blocks that some way reaches, each before those behind it, except where a loop leads back.
pub fn in_order(flow: &Flow) -> List<BlockId> {
    let start = BlockId(0);
    let mut out = List::new();
    let mut seen = Set::from_iter([start]);
    let behind = |b| flow.ways_from(b).map(|w| w.to).collect::<List<_>>();
    let mut open = List::from([(start, behind(start))]);
    while let Some((b, left)) = open.last_mut() {
        match left.pop() {
            Some(to) if seen.insert(to) => open.push((to, behind(to))),
            Some(_) => {}
            None => {
                out.push(*b);
                open.pop();
            }
        }
    }
    out.reverse();
    out
}
