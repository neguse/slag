//! Places that mean the same in every session.

use slag_base::source::SourceKind;
use slag_base::{Diag, List, Loc, Map, SourceId, Sources, Span};

/// The sources of one module in an order that only depends on the module.
///
/// In a session a source begins wherever the one before it ends, so the same text has other positions in another session.
/// Here only the sources of the module count, and a position can be kept.
#[derive(Clone, Default, Debug)]
pub struct Numbering {
    ids: List<SourceId>,
    /// Where each source begins here.
    starts: List<u32>,
    known: Map<SourceId, u32>,
    /// How many positions there are. The first one means nothing, as in a session.
    size: u32,
}

impl Numbering {
    /// Adds a source behind everything that it came out of.
    pub fn add(&mut self, sources: &Sources, id: SourceId) {
        let mut open = List::from([id]);
        while let Some(&id) = open.last() {
            let from = match sources.get(id).kind {
                SourceKind::File => [Loc::NONE; 4],
                SourceKind::Macro { call, body } => [call.start, call.end, body, Loc::NONE],
                SourceKind::Made { call, from } => [call.start, call.end, from.start, from.end],
            };
            let from = from.into_iter().filter_map(|l| sources.find(l));
            let missing: List<SourceId> = from.filter(|s| !self.known.contains_key(s)).collect();
            if missing.is_empty() {
                open.pop();
                self.push(sources, id);
            } else {
                // The first one goes first.
                open.extend(missing.iter().rev().copied());
            }
        }
    }
    /// Adds the next source, which has to be behind everything that it came out of.
    pub fn push(&mut self, sources: &Sources, id: SourceId) {
        if self.known.contains_key(&id) {
            return;
        }
        let start = self.size.max(1);
        self.known.insert(id, start);
        self.ids.push(id);
        self.starts.push(start);
        self.size = start.saturating_add(sources.get(id).size() + 1);
    }
    /// Adds the sources of many positions, of which neighbours are mostly in the same one.
    pub fn add_all(&mut self, sources: &Sources, all: impl Iterator<Item = Loc>) {
        let mut last = (Loc(1), Loc(0));
        for l in all {
            if (last.0..=last.1).contains(&l) {
                continue;
            }
            let Some(id) = sources.find(l) else {
                continue;
            };
            self.add(sources, id);
            let start = sources.start_of(id);
            last = (start, start.offset(sources.get(id).size() as usize));
        }
    }
    pub fn ids(&self) -> &[SourceId] {
        &self.ids
    }
    /// How many positions there are.
    pub fn size(&self) -> u32 {
        self.size.max(1)
    }
    /// The number of a source.
    pub fn number(&self, id: SourceId) -> Option<u32> {
        let start = self.known.get(&id)?;
        self.starts.binary_search(start).ok().map(|i| i as u32)
    }
    /// What a position of the session is here. `None` when its source belongs to somebody else.
    pub fn own(&self, sources: &Sources, l: Loc) -> Option<Loc> {
        if l.is_unknown() {
            return Some(l);
        }
        let id = sources.find(l)?;
        let start = self.known.get(&id)?;
        Some(Loc(start + (l.0 - sources.start_of(id).0)))
    }
    /// The position in the session for one that [`Numbering::own`] gives. `None` when there is no such position.
    pub fn back(&self, sources: &Sources, l: Loc) -> Option<Loc> {
        if l.is_unknown() {
            return Some(l);
        }
        let i = self.starts.partition_point(|&s| s <= l.0).checked_sub(1)?;
        let (id, offset) = (self.ids[i], l.0 - self.starts[i]);
        let is_there = offset <= sources.get(id).size();
        is_there.then(|| sources.start_of(id).offset(offset as usize))
    }
    /// A message with places that can be kept. `None` when it speaks about a source of somebody else.
    pub fn own_message(&self, sources: &Sources, d: &Diag) -> Option<Diag> {
        moved(d, |l| self.own(sources, l))
    }
    /// The message in the session for one that [`Numbering::own_message`] gives. `None` when one of its places does not exist.
    pub fn message_back(&self, sources: &Sources, d: &Diag) -> Option<Diag> {
        moved(d, |l| self.back(sources, l))
    }
}

fn moved(d: &Diag, to: impl Fn(Loc) -> Option<Loc>) -> Option<Diag> {
    let mut has_all = true;
    let mut to = |l: Loc| {
        to(l).unwrap_or_else(|| {
            has_all = false;
            Loc::NONE
        })
    };
    let d = d.moved(|s| Span::new(to(s.start), to(s.end)));
    has_all.then_some(d)
}

#[cfg(test)]
mod tests {
    use super::*;
    use slag_base::Text;

    /// Two sessions read other files before the module, and the module has the same places in both.
    #[test]
    fn places_do_not_depend_on_the_session() {
        let module = |before: &str| {
            let mut s = Sources::new();
            s.add_file("other.slang", Text::from(before));
            let header = s.add_file("a.h", Text::from("#define TWICE(x) x x"));
            let main = s.add_file("a.slang", Text::from("TWICE(b)"));
            let call = Span::at(s.start_of(main), 8);
            // Somebody else calls the same macro.
            s.add_macro(call, s.start_of(header).offset(17), 3);
            let body = s.add_macro(call, s.start_of(header).offset(17), 3);
            let made = s.add_made(Span::at(body, 1), Span::at(body, 1), Text::from("bb"));
            let mut n = Numbering::default();
            n.add_all(&s, [call.start, made, made.offset(1)].into_iter());
            (s, n, [call.start, body, made.offset(2)])
        };
        let (s, n, all) = module("");
        let (t, m, other) = module("int x;");
        assert_ne!(all, other);
        for (a, b) in all.into_iter().zip(other) {
            let own = n.own(&s, a).unwrap();
            assert_eq!(m.own(&t, b), Some(own));
            assert_eq!((n.back(&s, own), m.back(&t, own)), (Some(a), Some(b)));
        }
        // The file of the module, the one with the definition, and what came out of both.
        let kinds = n
            .ids()
            .iter()
            .map(|&id| matches!(s.get(id).kind, SourceKind::File));
        assert_eq!(kinds.collect::<List<_>>()[..], [true, true, false, false]);
        assert_eq!(n.own(&s, s.start_of(SourceId(0))), None);
        assert_eq!(n.own(&s, Loc::NONE), Some(Loc::NONE));
        assert_eq!(n.back(&s, Loc::NONE), Some(Loc::NONE));
        assert_eq!(n.back(&s, Loc(n.size())), None);
    }
}
