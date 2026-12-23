//! Terms that take packs apart: one end of a pack, the rest, the choice by whether there is anything, and what tensors do to their shapes.
//!
//! As long as the pack is not known they stay as they are.

use super::*;
use slag_base::Set;

/// What an operation on tensors does to the pack of its dimensions.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Shape {
    /// `[pack, pack, axis]`
    Concat,
    /// `[pack, pack with an axis for each place]`
    Permute,
    /// `[pack, axis, axis]`
    Swap,
    /// `[pack, axis]`
    Reduce,
}

/// Why there is no shape for these arguments.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BadShape {
    Ranks(usize, usize),
    Axis(i64, usize),
    /// The dimension that differs although it is not the axis.
    Dimension {
        axis: i64,
        at: usize,
    },
    /// The axis is not known, and none would do.
    NoAxis(usize),
    OrderLength(usize, usize),
    OrderRange {
        axis: i64,
        at: usize,
        rank: usize,
    },
    /// Two places of the order name the same axis. Its number does not have to be known for that.
    OrderTwice(Option<i64>, usize, usize),
}

impl Terms {
    /// The first or the last element of a pack. Nothing is an element of an empty one.
    pub fn end(&mut self, pack: TermId, last: bool) -> TermId {
        match self.get(pack) {
            Term::Error => return TermId::ERROR,
            Term::Pack(items) => {
                let items = self.list(items);
                let end = if last { items.last() } else { items.first() };
                match end {
                    None => return TermId::ERROR,
                    Some(&t) if !self.is_pack_type(t) => return t,
                    _ => {}
                }
            }
            Term::Expand { pattern, .. } if self.has_one_pack(pattern) => {
                return self.map_each(pattern, 0, &mut |s, pack, o, level| match o == level {
                    true => s.end(pack, last),
                    false => s.each(pack, o - 1),
                });
            }
            _ => {}
        }
        self.add(Term::End { pack, last })
    }
    /// A pack without its first or last element. An empty one stays as it is.
    pub fn trim(&mut self, pack: TermId, last: bool) -> TermId {
        match self.get(pack) {
            Term::Error => return TermId::ERROR,
            Term::Pack(items) => {
                let items = List::from(self.list(items));
                let (end, rest) = match (last, &items[..]) {
                    (_, []) => return pack,
                    (true, [rest @ .., end]) | (false, [end, rest @ ..]) => (*end, rest),
                };
                if !self.is_pack_type(end) {
                    return self.pack(rest);
                }
            }
            Term::Expand { pattern, over } if self.has_one_pack(pattern) => {
                let pattern = self.map_each(pattern, 0, &mut |s, pack, o, level| {
                    let pack = match o == level {
                        true => s.trim(pack, last),
                        false => pack,
                    };
                    s.each(pack, o)
                });
                let over = self.trim(over, last);
                let all = self.expand(pattern, over);
                return self.pack(&[all]);
            }
            _ => {}
        }
        self.add(Term::Trim { pack, last })
    }
    /// With several packs, the last elements do not have to belong together.
    fn has_one_pack(&mut self, pattern: TermId) -> bool {
        let mut packs = List::new();
        self.packs_of(pattern, 0, &mut packs, &mut Set::new());
        packs.len() <= 1
    }
    /// One of two types, by whether a pack has elements.
    pub fn branch(&mut self, pack: TermId, empty: TermId, filled: TermId) -> TermId {
        match self.get(pack) {
            Term::Pack(items) if self.list(items).is_empty() => empty,
            Term::Pack(items) if self.list(items).iter().any(|&t| !self.is_pack_type(t)) => filled,
            _ => self.add(Term::Branch {
                pack,
                empty,
                filled,
            }),
        }
    }

    /// The dimensions that an operation makes of others. It stays an operation when they are not known, and when there is a mistake, which [`Terms::bad_shape`] finds.
    pub fn shape(&mut self, op: Shape, args: &[TermId]) -> TermId {
        if args.iter().any(|&t| self.has_error(t)) {
            return TermId::ERROR;
        }
        if let Some(Ok(items)) = self.new_shape(op, args) {
            return self.pack(&items);
        }
        let args = self.add_list(args);
        self.add(Term::Shape { op, args })
    }
    /// The mistake in the first operation on shapes inside of a term.
    pub fn bad_shape(&mut self, t: TermId) -> Option<(Shape, BadShape)> {
        self.bad_shape_in(t, &mut Set::new())
    }
    fn bad_shape_in(&mut self, t: TermId, seen: &mut Set<TermId>) -> Option<(Shape, BadShape)> {
        if !self.info(t).shape || !seen.insert(t) {
            return None;
        }
        let term = self.get(t);
        for x in self.parts(term).collect::<List<_>>() {
            if let Some(bad) = self.bad_shape_in(x, seen) {
                return Some(bad);
            }
        }
        let Term::Shape { op, args } = term else {
            return None;
        };
        let args = List::from(self.list(args));
        self.new_shape(op, &args)?.err().map(|bad| (op, bad))
    }
    /// The dimensions of a shape, when each of them is one entry.
    fn dimensions(&self, pack: TermId) -> Option<List<TermId>> {
        match self.get(pack) {
            Term::Pack(items) => {
                let items = List::from(self.list(items));
                items
                    .iter()
                    .all(|&t| !self.is_pack_type(t))
                    .then_some(items)
            }
            _ => None,
        }
    }
    /// `None` as long as something is missing that decides.
    fn new_shape(&mut self, op: Shape, args: &[TermId]) -> Option<Result<List<TermId>, BadShape>> {
        let mut dims = self.dimensions(args[0])?;
        let rank = dims.len();
        let axis = |s: &Terms, t: TermId| {
            let n = s.as_int(t)?;
            let at = usize::try_from(n).ok().filter(|&i| i < rank);
            Some(at.ok_or(BadShape::Axis(n, rank)))
        };
        // Whatever is known to be wrong is reported, even when the rest is missing.
        macro_rules! known {
            ($e:expr) => {
                match $e? {
                    Ok(x) => x,
                    Err(bad) => return Some(Err(bad)),
                }
            };
        }
        match (op, args) {
            (Shape::Concat, &[_, with, at]) => {
                let with = self.dimensions(with)?;
                if with.len() != rank {
                    return Some(Err(BadShape::Ranks(rank, with.len())));
                }
                let differs = |s: &Terms, i: usize| {
                    let (a, b) = (s.as_int(dims[i]), s.as_int(with[i]));
                    dims[i] != with[i] && a.is_some() && b.is_some()
                };
                if self.as_int(at).is_none() {
                    let wrong = (0..rank).filter(|&i| differs(self, i)).count();
                    return (wrong > 1 || rank == 0).then_some(Err(BadShape::NoAxis(rank)));
                }
                let at = known!(axis(self, at));
                if let Some(i) = (0..rank).find(|&i| i != at && differs(self, i)) {
                    let axis = at as i64;
                    return Some(Err(BadShape::Dimension { axis, at: i }));
                }
                if (0..rank).any(|i| i != at && dims[i] != with[i]) {
                    return None;
                }
                let ty = self.type_of_dimension(dims[at], with[at]);
                dims[at] = self.calc(Calc::Add, ty, &[dims[at], with[at]]);
            }
            (Shape::Permute, &[_, order]) => {
                let order = self.dimensions(order)?;
                if order.len() != rank {
                    return Some(Err(BadShape::OrderLength(order.len(), rank)));
                }
                for (at, &o) in order.iter().enumerate() {
                    if let Some(Err(BadShape::Axis(axis, _))) = axis(self, o) {
                        return Some(Err(BadShape::OrderRange { axis, at, rank }));
                    }
                    if let Some(first) = order[..at].iter().position(|&x| x == o) {
                        return Some(Err(BadShape::OrderTwice(self.as_int(o), first, at)));
                    }
                }
                let mut out = List::new();
                for &o in &order {
                    out.push(dims[known!(axis(self, o))]);
                }
                dims = out;
            }
            (Shape::Swap, &[_, a, b]) => {
                // The one that is known can be wrong already.
                if let Some(Err(bad)) = axis(self, b) {
                    return Some(Err(bad));
                }
                let (a, b) = (known!(axis(self, a)), known!(axis(self, b)));
                dims.swap(a, b);
            }
            (Shape::Reduce, &[_, at]) => {
                let at = known!(axis(self, at));
                let ty = self.type_of_dimension(dims[at], dims[at]);
                dims[at] = self.value(ty, 1);
            }
            _ => return None,
        }
        Some(Ok(dims))
    }
    fn type_of_dimension(&self, a: TermId, b: TermId) -> TermId {
        self.type_of_value(a)
            .or_else(|| self.type_of_value(b))
            .unwrap_or(TermId::scalar(Scalar::I32))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn numbers(t: &mut Terms, n: &[i64]) -> TermId {
        let items: List<TermId> = n.iter().map(|&n| t.int(n)).collect();
        t.pack(&items)
    }

    #[test]
    fn ends_of_a_repeated_pattern_are_the_pattern_for_the_ends() {
        let mut t = Terms::new();
        let p = t.param(0);
        let each = t.each(p, 0);
        let boxed = t.reference(Sym(3), &[each]);
        let all = t.expand(boxed, p);
        let first = t.end(p, false);
        let boxed = t.reference(Sym(3), &[first]);
        assert_eq!(t.end(all, false), boxed);
        // What is left of the elements of a pack is what is left of the pack.
        let entries = t.entries(p);
        let rest = t.trim(p, true);
        assert_eq!(t.trim(entries[0], true), rest);
        let known = numbers(&mut t, &[1, 2, 3]);
        let to = t.add_list(&[known]);
        assert_eq!(t.subst(rest, to), numbers(&mut t, &[1, 2]));
        let empty = numbers(&mut t, &[]);
        assert_eq!(t.trim(empty, false), empty);
    }

    #[test]
    fn a_branch_waits_for_its_pack() {
        let mut t = Terms::new();
        let p = t.param(0);
        let b = t.branch(p, TermId::VOID, TermId::BOOL);
        for (n, is) in [(&[][..], TermId::VOID), (&[7][..], TermId::BOOL)] {
            let known = numbers(&mut t, n);
            let to = t.add_list(&[known]);
            assert_eq!(t.subst(b, to), is);
        }
    }

    #[test]
    fn shapes_are_calculated_or_wrong() {
        let mut t = Terms::new();
        let (a, b) = (numbers(&mut t, &[4, 8, 16]), numbers(&mut t, &[4, 2, 16]));
        let (one, three) = (t.int(1), t.int(3));
        let joined = t.shape(Shape::Concat, &[a, b, one]);
        assert_eq!(joined, numbers(&mut t, &[4, 10, 16]));
        let order = numbers(&mut t, &[2, 0, 1]);
        let turned = t.shape(Shape::Permute, &[a, order]);
        assert_eq!(turned, numbers(&mut t, &[16, 4, 8]));
        let less = t.shape(Shape::Reduce, &[a, one]);
        assert_eq!(less, numbers(&mut t, &[4, 1, 16]));
        let wrong = t.shape(Shape::Swap, &[a, one, three]);
        let holder = t.reference(Sym(3), &[wrong]);
        assert_eq!(
            t.bad_shape(holder),
            Some((Shape::Swap, BadShape::Axis(3, 3)))
        );
        // An axis that is not known can still be impossible.
        let (n, other) = (t.param(0), numbers(&mut t, &[1, 2, 3]));
        let wrong = t.shape(Shape::Concat, &[a, other, n]);
        assert_eq!(
            t.bad_shape(wrong),
            Some((Shape::Concat, BadShape::NoAxis(3)))
        );
        let open = t.shape(Shape::Concat, &[a, b, n]);
        assert_eq!(t.bad_shape(open), None);
    }
}
