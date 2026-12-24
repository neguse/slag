//! Finds the reads that only bring a number to a variable of the compiler, or back from there.
//!
//! A function that may change a part of a variable gets a variable without a name, and the part gets its content after the call.
//! The program has not looked at a number that such a copy reads.
//! So one that was never written stays undefined in the new place, and only a later look at it is an event.

use slag_base::{List, Map, Name, Table};
use slag_ir::*;

/// Every read that is part of a copy, and the store that ends the copy.
///
/// Nothing but reads and calculations lies between the reads and their store.
pub(crate) fn find<P: Expanded>(b: &Body<P>) -> Table<InstId, bool> {
    let mut found = Table::new();
    found.resize(b.insts.len(), false);
    let nameless = |i: &Inst| i.op == Op::Var && i.data == Name::NONE.0;
    if !b.insts.iter().any(|(_, i)| nameless(i)) {
        return found;
    }
    let mut search = Search {
        b,
        defs: b.definitions(),
        counts: b.use_counts(),
        since: Table::new(),
        now: 0,
    };
    search.since.resize(b.insts.len(), 0);
    for (r, _) in b.regions.iter() {
        search.now += 1;
        for &id in b.insts_of(r) {
            search.since[id] = search.now;
            let i = &b.insts[id];
            if matches!(i.op, Op::Store | Op::StoreSwizzle)
                && let Some(reads) = search.copy_to(id)
            {
                found[id] = true;
                reads.iter().for_each(|&r| found[r] = true);
            }
            if !matches!(i.op.effect(), Effect::Pure | Effect::Reads) {
                search.now += 1;
            }
        }
    }
    found
}

struct Search<'a, P: Phase> {
    b: &'a Body<P>,
    defs: Table<ValueId, Option<InstId>>,
    counts: Table<ValueId, u32>,
    /// The number of the stretch without writes that an instruction belongs to.
    since: Table<InstId, u32>,
    now: u32,
}

impl<P: Expanded> Search<'_, P> {
    fn is_nameless(&self, address: Val) -> bool {
        address
            .as_value()
            .and_then(|v| self.defs[v])
            .is_some_and(|d| self.b.insts[d].op == Op::Var && self.b.insts[d].data == Name::NONE.0)
    }
    /// The reads that a store gets its numbers from, when it is the end of a copy.
    fn copy_to(&self, store: InstId) -> Option<List<InstId>> {
        let args = self.b.args(store);
        let mut is_copy = self.is_nameless(args[0]);
        let mut reads = List::new();
        let mut seen: Map<ValueId, u32> = Map::new();
        let mut open: List<ValueId> = args[1].as_value().into_iter().collect();
        while let Some(v) = open.pop() {
            let times = seen.get_or_insert_with(v, || 0);
            *times += 1;
            if *times > 1 {
                continue;
            }
            let id = self.defs[v].filter(|&d| self.since[d] == self.now)?;
            let from = self.b.args(id);
            // What only chooses a part, such as an index, is looked at.
            let content = match self.b.insts[id].op {
                Op::Load => {
                    is_copy |= self.is_nameless(from[0]);
                    reads.push(id);
                    &[]
                }
                Op::Field | Op::Elem | Op::Swizzle => &from[..1],
                Op::Make | Op::WithField | Op::WithSwizzle => from,
                Op::WithElem => {
                    open.extend(from[2].as_value());
                    &from[..1]
                }
                // The bits of a field that shares its number with others.
                Op::Cast | Op::Shl | Op::Shr => &from[..1],
                Op::BitAnd | Op::BitOr => from,
                _ => return None,
            };
            open.extend(content.iter().filter_map(|a| a.as_value()));
        }
        let all_here = seen.iter().all(|(&v, &times)| self.counts[v] == times);
        (is_copy && all_here && !reads.is_empty()).then_some(reads)
    }
}
