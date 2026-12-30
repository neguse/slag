//! Terms with packs.
//!
//! A pack has two forms.
//! As an argument for a pack parameter it is one term: the pack parameter `T` of the declaration around, a [`Term::Pack`], or a [`Term::Expand`] that does more than repeat the elements of one pack.
//! In the parameters of a function type, in a [`Term::Pack`], and as the type of a value, `T` is written as the expansion of its elements.
//! There an expansion can be told from the type of a single value without asking what kind of parameter `T` is.
//! [`Terms::pack`] and [`Terms::entries`] go from one form to the other.

use super::*;
use slag_base::Set;

impl Terms {
    /// Builds a term again from other parts. `f` gives what replaces each part, and is told whether the part is the pattern of an expansion.
    ///
    /// It is asked for the parts in the order of [`Terms::parts`].
    pub fn rebuild(
        &mut self,
        t: TermId,
        f: &mut dyn FnMut(&mut Terms, TermId, bool) -> TermId,
    ) -> TermId {
        match self.get(t) {
            Term::Ref { sym, args } => {
                let args = self.rebuild_args(args, f);
                self.add(Term::Ref { sym, args })
            }
            Term::Proj { witness, req, args } => {
                let args = self.rebuild_args(args, f);
                let witness = f(self, witness, false);
                self.add(Term::Proj { witness, req, args })
            }
            Term::Func {
                params,
                result,
                throws,
            } => {
                let params = self.rebuild_entries(params, f);
                let params = self.add_list(&params);
                let result = f(self, result, false);
                let throws = f(self, throws, false);
                self.add(Term::Func {
                    params,
                    result,
                    throws,
                })
            }
            Term::Mode { pass, ty } => {
                let ty = f(self, ty, false);
                self.add(Term::Mode { pass, ty })
            }
            Term::Norm { signed, ty } => {
                let ty = f(self, ty, false);
                self.add(Term::Norm { signed, ty })
            }
            Term::Dyn(x) => {
                let x = f(self, x, false);
                self.add(Term::Dyn(x))
            }
            Term::Value { ty, bits } => {
                let ty = f(self, ty, false);
                self.value(ty, bits)
            }
            Term::Composite { ty, items } => {
                let items = self.rebuild_entries(items, f);
                let items = self.add_list(&items);
                let ty = f(self, ty, false);
                self.add(Term::Composite { ty, items })
            }
            Term::Calc { op, ty, args } => {
                let args = self.rebuild_args(args, f);
                let args = List::from(self.list(args));
                let ty = f(self, ty, false);
                self.calc(op, ty, &args)
            }
            Term::Pack(items) => {
                let items = self.rebuild_entries(items, f);
                self.pack_type(&items)
            }
            Term::Each { pack, out } => {
                let pack = f(self, pack, false);
                self.each(pack, out)
            }
            Term::Expand { pattern, over } => {
                let pattern = f(self, pattern, true);
                let over = f(self, over, false);
                self.expand(pattern, over)
            }
            Term::End { pack, last } => {
                let pack = f(self, pack, false);
                self.end(pack, last)
            }
            Term::Trim { pack, last } => {
                let pack = f(self, pack, false);
                self.trim(pack, last)
            }
            Term::Branch {
                pack,
                empty,
                filled,
            } => {
                let empty = f(self, empty, false);
                let filled = f(self, filled, false);
                let pack = f(self, pack, false);
                self.branch(pack, empty, filled)
            }
            Term::Shape { op, args } => {
                let args = self.rebuild_args(args, f);
                let args = List::from(self.list(args));
                self.shape(op, &args)
            }
            Term::Opened {
                id,
                interface,
                proof,
            } => {
                let interface = f(self, interface, false);
                self.add(Term::Opened {
                    id,
                    interface,
                    proof,
                })
            }
            _ => t,
        }
    }
    /// Replaces the parameters in the arguments of a declaration.
    pub fn subst_args(&mut self, l: ListId, args: ListId) -> ListId {
        match self.list_has_params(l) {
            true => self.rebuild_args(l, &mut |s, x, _| s.subst(x, args)),
            false => l,
        }
    }
    fn rebuild_args(
        &mut self,
        l: ListId,
        f: &mut dyn FnMut(&mut Terms, TermId, bool) -> TermId,
    ) -> ListId {
        let mut out = List::new();
        for x in List::from(self.list(l)) {
            let x = f(self, x, false);
            out.push(self.as_argument(x));
        }
        self.add_list(&out)
    }
    /// An expansion in a list becomes several entries of it when its pack is known.
    fn rebuild_entries(
        &mut self,
        l: ListId,
        f: &mut dyn FnMut(&mut Terms, TermId, bool) -> TermId,
    ) -> List<TermId> {
        let mut out = List::new();
        for x in List::from(self.list(l)) {
            let y = f(self, x, false);
            match self.get(x) {
                Term::Expand { .. } => out.extend(self.entries(y)),
                _ => out.push(y),
            }
        }
        out
    }

    fn as_argument(&self, t: TermId) -> TermId {
        if let Term::Expand { pattern, .. } = self.get(t)
            && let Term::Each { pack, out: 0 } = self.get(pattern)
            && self.info(pack).each == 0
        {
            return pack;
        }
        t
    }
    /// The type of a value that is a pack with these entries.
    pub fn pack_type(&mut self, entries: &[TermId]) -> TermId {
        if let &[one] = entries
            && let Term::Expand { .. } = self.get(one)
        {
            return one;
        }
        if entries.len() > Terms::MAX_PACK {
            self.was_too_long = true;
            return TermId::ERROR;
        }
        let items = self.add_list(entries);
        self.add(Term::Pack(items))
    }
    /// The argument for a pack parameter that consists of these entries.
    pub fn pack(&mut self, entries: &[TermId]) -> TermId {
        let t = self.pack_type(entries);
        self.as_argument(t)
    }
    /// The entries of a pack in either form.
    pub fn entries(&mut self, pack: TermId) -> List<TermId> {
        match self.get(pack) {
            Term::Pack(items) => List::from(self.list(items)),
            Term::Expand { .. } | Term::Error => List::from([pack]),
            _ => {
                let pattern = self.each(pack, 0);
                List::from([self.add(Term::Expand {
                    pattern,
                    over: pack,
                })])
            }
        }
    }
    /// What an entry of a pack repeats, and for which packs. The second part is `None` for a single element.
    pub fn repeated(&self, entry: TermId) -> (TermId, Option<TermId>) {
        match self.get(entry) {
            Term::Expand { pattern, over } => (pattern, Some(over)),
            _ => (entry, None),
        }
    }
    /// Whether the type is that of a pack of values.
    pub fn is_pack_type(&self, t: TermId) -> bool {
        matches!(self.get(t), Term::Pack(_) | Term::Expand { .. })
    }
    /// How many elements a pack has, as a number of the type `ty`. `None` when only the pack itself says it.
    pub(super) fn count(&mut self, pack: TermId, ty: TermId) -> Option<TermId> {
        let packs: List<TermId> = match self.get(pack) {
            Term::Pack(items) => List::from(self.list(items)),
            Term::Expand { over, .. } => return Some(self.calc(Calc::Count, ty, &[over])),
            _ => return None,
        };
        let known = packs.iter().filter(|&&p| !self.is_pack_type(p)).count();
        let mut n = self.value(ty, known as u64);
        for p in packs {
            if let Term::Expand { over, .. } = self.get(p) {
                let more = self.calc(Calc::Count, ty, &[over]);
                n = self.calc(Calc::Add, ty, &[n, more]);
            }
        }
        Some(n)
    }

    /// One element of a pack, for the expansion that lies `out` levels further out than the closest one.
    pub fn each(&mut self, pack: TermId, out: u8) -> TermId {
        // What a pack of proofs leads to is found for each proof by itself.
        // With a second way to write it, a type that is reached through both would not be equal to itself.
        let (mut pack, mut path) = (pack, List::new());
        while let Term::Proj {
            witness,
            req,
            args: ListId::EMPTY,
        } = self.get(pack)
        {
            path.push(req);
            pack = witness;
        }
        let first = self.each_of(pack, out);
        path.iter().rev().fold(first, |witness, &req| {
            let args = ListId::EMPTY;
            self.add(Term::Proj { witness, req, args })
        })
    }
    fn each_of(&mut self, pack: TermId, out: u8) -> TermId {
        let Term::Expand { pattern, .. } = self.get(pack) else {
            return self.add(Term::Each { pack, out });
        };
        // One element of a repeated pattern is the pattern itself. It loses the expansion around it.
        self.map_each(pattern, 0, &mut |s, pack, o, level| {
            s.each(
                pack,
                match o == level {
                    true => o.saturating_add(out),
                    false => o - 1,
                },
            )
        })
    }
    /// Whether the term means something only inside of an expansion.
    pub fn has_each(&self, t: TermId) -> bool {
        self.info(t).each > 0
    }
    /// Arguments as they are written one expansion further in.
    pub(super) fn deeper(&mut self, args: ListId) -> ListId {
        if !self.list(args).iter().any(|&t| self.has_each(t)) {
            return args;
        }
        let mut out = List::new();
        for t in List::from(self.list(args)) {
            out.push(self.map_each(t, 0, &mut |s, pack, o, _| s.each(pack, o.saturating_add(1))));
        }
        self.add_list(&out)
    }
    /// Replaces each [`Term::Each`] that belongs to an expansion around the term.
    ///
    /// `f` gets the pack, the distance to its expansion, and how many expansions inside of the term lie around the place.
    pub(super) fn map_each(
        &mut self,
        t: TermId,
        level: u8,
        f: &mut dyn FnMut(&mut Terms, TermId, u8, u8) -> TermId,
    ) -> TermId {
        self.map_seen(t, level, f, &mut Map::new())
    }
    /// The same type often occurs many times in another one, so each place is only visited once.
    fn map_seen(
        &mut self,
        t: TermId,
        level: u8,
        f: &mut dyn FnMut(&mut Terms, TermId, u8, u8) -> TermId,
        seen: &mut Map<(TermId, u32), TermId>,
    ) -> TermId {
        if self.info(t).each <= level {
            return t;
        }
        if let Some(&r) = seen.get(&(t, level as u32)) {
            return r;
        }
        let r = match self.get(t) {
            Term::Each { pack, out } if out >= level => {
                let pack = self.map_seen(pack, level, f, seen);
                f(self, pack, out, level)
            }
            _ => self.rebuild(t, &mut |s, x, in_pattern| {
                s.map_seen(x, level + in_pattern as u8, f, seen)
            }),
        };
        seen.insert((t, level as u32), r);
        r
    }

    /// Repeats a pattern for the elements of its packs, as far as they are known.
    ///
    /// The first pack in the pattern says how often. `over` is only asked when the pattern has none.
    pub fn expand(&mut self, pattern: TermId, over: TermId) -> TermId {
        let mut packs = List::new();
        self.packs_of(pattern, 0, &mut packs, &mut Set::new());
        let over = packs.first().copied().unwrap_or(over);
        let over = match self.get(over) {
            Term::Expand { over, .. } => over,
            _ => over,
        };
        let Term::Pack(items) = self.get(over) else {
            return self.add(Term::Expand { pattern, over });
        };
        let items = List::from(self.list(items));
        if !packs.iter().all(|&p| self.is_aligned(p, &items)) {
            return self.add(Term::Expand { pattern, over });
        }
        let mut out = List::new();
        for (i, &item) in items.iter().enumerate() {
            let Term::Expand { over, .. } = self.get(item) else {
                out.push(self.pick(pattern, i));
                continue;
            };
            let part = self.map_each(pattern, 0, &mut |s, pack, o, level| {
                let pack = match o == level {
                    true => s.entry(pack, i),
                    false => pack,
                };
                s.each(pack, o)
            });
            let part = self.expand(part, over);
            out.extend(self.entries(part));
            // The rest would not change that the pack is too long.
            if out.len() > Terms::MAX_PACK {
                break;
            }
        }
        self.pack_type(&out)
    }
    /// The packs whose elements a pattern uses, as they are written outside of the expansion.
    pub(super) fn packs_of(
        &mut self,
        t: TermId,
        level: u8,
        out: &mut List<TermId>,
        seen: &mut Set<(TermId, u32)>,
    ) {
        if self.info(t).each <= level || !seen.insert((t, level as u32)) {
            return;
        }
        let term = self.get(t);
        if let Term::Each { pack, out: o } = term
            && o == level
        {
            let pack = self.map_each(pack, 0, &mut |s, p, o, l| {
                let inside = l + level + 1;
                s.each(p, if o >= inside { o - level - 1 } else { o })
            });
            if !out.contains(&pack) {
                out.push(pack);
            }
            return;
        }
        for x in self.parts(term).collect::<List<_>>() {
            let is_pattern = matches!(term, Term::Expand { pattern, .. } if pattern == x);
            self.packs_of(x, level + is_pattern as u8, out, seen);
        }
    }
    /// Whether a pack has an element of its own for each one of another pack, entry by entry. Elements after those are never used.
    fn is_aligned(&self, pack: TermId, with: &[TermId]) -> bool {
        let Term::Pack(items) = self.get(pack) else {
            return false;
        };
        let items = self.list(items);
        items.len() >= with.len()
            && items
                .iter()
                .zip(with)
                .all(|(&a, &b)| match (self.get(a), self.get(b)) {
                    (Term::Expand { over: a, .. }, Term::Expand { over: b, .. }) => a == b,
                    (Term::Expand { .. }, _) | (_, Term::Expand { .. }) => false,
                    _ => true,
                })
    }
    /// Entry `i` of a pack that is known.
    pub fn entry(&self, pack: TermId, i: usize) -> TermId {
        match self.get(pack) {
            Term::Pack(items) => self.list(items).get(i).copied().unwrap_or(TermId::ERROR),
            _ => TermId::ERROR,
        }
    }
    /// What a pattern is for element `i` of its packs, all of which have to be known.
    pub fn pick(&mut self, pattern: TermId, i: usize) -> TermId {
        self.with_elements(pattern, &mut |s, pack| s.entry(pack, i))
    }
    /// What a pattern is with something else in the place of its elements. `f` gets the pack for each of them.
    pub fn with_elements(
        &mut self,
        pattern: TermId,
        f: &mut dyn FnMut(&mut Terms, TermId) -> TermId,
    ) -> TermId {
        self.map_each(pattern, 0, &mut |s, pack, o, level| match o == level {
            true => f(s, pack),
            false => s.each(pack, o - 1),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const INT: TermId = TermId(TermId::SCALARS + Scalar::I32 as u32);

    fn args(t: &mut Terms, packs: &[&[TermId]]) -> ListId {
        let packs: List<TermId> = packs.iter().map(|p| t.pack(p)).collect();
        t.add_list(&packs)
    }

    #[test]
    fn expansions_become_entries_of_the_list_around_them() {
        let mut t = Terms::new();
        let p = t.param(0);
        let each = t.each(p, 0);
        let boxed = t.reference(Sym(3), &[each]);
        let all = t.expand(boxed, p);
        let pack = t.pack(&[TermId::VOID, all]);
        let f = t.reference(Sym(4), &[pack]);
        let known = args(&mut t, &[&[INT, TermId::BOOL]]);
        let r = t.subst(f, known);
        let (a, b) = (
            t.reference(Sym(3), &[INT]),
            t.reference(Sym(3), &[TermId::BOOL]),
        );
        let pack = t.pack(&[TermId::VOID, a, b]);
        assert_eq!(r, t.reference(Sym(4), &[pack]));
    }

    #[test]
    fn a_pack_and_the_expansion_of_its_elements_are_one_argument() {
        let mut t = Terms::new();
        let p = t.param(0);
        let entries = t.entries(p);
        assert_eq!(t.pack(&entries), p);
        assert!(t.is_pack_type(entries[0]));
        // Filling it with another parameter keeps both forms.
        let q = t.param(5);
        let to = t.add_list(&[q]);
        let entry = t.subst(entries[0], to);
        assert_eq!(t.entries(q), List::from([entry]));
    }

    #[test]
    fn a_pattern_without_packs_keeps_its_length() {
        let mut t = Terms::new();
        let p = t.param(0);
        let ints = t.expand(INT, p);
        let known = args(&mut t, &[&[TermId::BOOL, TermId::VOID]]);
        let r = t.subst(ints, known);
        assert_eq!(r, t.pack_type(&[INT, INT]));
        let n = t.calc(Calc::Count, INT, &[ints]);
        assert_eq!(n, t.calc(Calc::Count, INT, &[p]));
    }

    #[test]
    fn packs_that_are_known_in_part_expand_in_part() {
        let mut t = Terms::new();
        let (p, q) = (t.param(0), t.param(1));
        let each = t.each(p, 0);
        let boxed = t.reference(Sym(3), &[each]);
        let all = t.expand(boxed, p);
        let rest = t.entries(q);
        let some = args(&mut t, &[&[INT, rest[0]], &[]]);
        let r = t.subst(all, some);
        let each = t.each(q, 0);
        let (first, more) = (t.reference(Sym(3), &[INT]), t.reference(Sym(3), &[each]));
        let more = t.expand(more, q);
        // The second argument was given for `q` too, but arguments are not filled again.
        assert_eq!(r, t.pack_type(&[first, more]));
        let one = t.int(1);
        let count = t.calc(Calc::Count, INT, &[q]);
        assert_eq!(
            t.calc(Calc::Count, INT, &[r]),
            t.calc(Calc::Add, INT, &[count, one])
        );
    }

    #[test]
    fn elements_stay_with_their_own_expansion() {
        let mut t = Terms::new();
        // `expand Pair<each P0, P1>`, used inside of an expansion over `P2` with an element of it for `P1`.
        let (p, x, q) = (t.param(0), t.param(1), t.param(2));
        let each = t.each(p, 0);
        let pair = t.reference(Sym(3), &[each, x]);
        let inner = t.expand(pair, p);
        let outer = t.each(q, 0);
        let to = t.add_list(&[p, outer, q]);
        let mixed = t.subst(inner, to);
        let pack = t.pack(&[mixed]);
        let tuple = t.reference(Sym(4), &[pack]);
        let all = t.expand(tuple, q);
        let known = args(&mut t, &[&[INT], &[], &[TermId::BOOL, TermId::VOID]]);
        let r = t.subst(all, known);
        let mut expected = List::new();
        for e in [TermId::BOOL, TermId::VOID] {
            let pair = t.reference(Sym(3), &[INT, e]);
            let pack = t.pack(&[pair]);
            expected.push(t.reference(Sym(4), &[pack]));
        }
        assert_eq!(r, t.pack_type(&expected));
    }
}
