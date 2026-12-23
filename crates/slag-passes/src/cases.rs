//! Removes `fallthrough`.
//!
//! A case that falls into the next one becomes the first part of one common region.
//! Each part but the last runs only if the `switch` entered at it or before it, so no code is repeated.
//! This has to come before variables become values, because `fallthrough` passes no values.

use crate::facts::Facts;
use slag_base::List;
use slag_ir::*;

pub fn join_cases<P: Phase, F: Facts<P>>(body: &mut Body<P>, facts: &mut F) {
    let any = |b: &Body<P>| {
        let insts = b.insts.as_slice();
        insts.iter().any(|i| i.op == Op::Fallthrough)
    };
    if any(body) {
        *body = Copier::run(
            body,
            &mut Join {
                facts,
                ends: List::new(),
            },
        );
    }
}

struct Join<'a, F> {
    facts: &'a mut F,
    /// What a `fallthrough` at this place leaves. Empty when the next part simply follows.
    ends: List<Option<InstId>>,
}

impl<P: Phase, F: Facts<P>> Edit<P, P> for Join<'_, F> {
    fn ty(&mut self, ty: P::Ty) -> P::Ty {
        ty
    }
    fn constant(&mut self, c: P::Const) -> Val {
        Val::constant(c)
    }
    fn callee(&mut self, f: P::Callee) -> P::Callee {
        f
    }
    fn inst(&mut self, c: &mut Copier<'_, P, P>, id: InstId) -> bool {
        match c.src.insts[id].op {
            Op::Switch => self.switch(c, id),
            Op::Fallthrough => {
                if let Some(end) = self.ends.last().copied().flatten() {
                    c.out.jump(Op::Break, end, &[]);
                }
                true
            }
            _ => false,
        }
    }
}

impl<F> Join<'_, F> {
    fn switch<P: Phase>(&mut self, c: &mut Copier<'_, P, P>, id: InstId) -> bool
    where
        F: Facts<P>,
    {
        let src = c.src;
        let i = src.insts[id];
        let falls = |r: RegionId| {
            src.terminator(r)
                .is_some_and(|t| src.insts[t].op == Op::Fallthrough)
        };
        // Runs of regions of which each but the last falls into the next.
        let mut groups: List<List<usize>> = List::new();
        let mut open = false;
        for (k, r) in i.regions.iter().enumerate() {
            match groups.last_mut().filter(|_| open) {
                Some(g) => g.push(k),
                None => groups.push(List::from([k])),
            }
            open = falls(r);
        }
        if groups.len() == i.regions.len() {
            return false;
        }
        let value = c.val(src.args(id)[0], self);
        let cases: List<(List<Val>, bool)> = src
            .cases_of(id)
            .iter()
            .map(|k| (c.vals(src.args.slice(k.values), self), k.default))
            .collect();
        let union = |regions: &[usize]| {
            let values: List<Val> = regions
                .iter()
                .flat_map(|k| cases[*k].0.iter().copied())
                .collect();
            (values, regions.iter().any(|k| cases[*k].1))
        };
        let results: List<P::Ty> = i.results.iter().map(|v| src.values[v]).collect();
        let joined: List<(List<Val>, bool)> = groups.iter().map(|g| union(g)).collect();
        let refs: List<(&[Val], bool)> = joined.iter().map(|(v, d)| (&v[..], *d)).collect();
        let new = c.out.begin_switch(value, &refs, &results);
        c.out.set_flags(new, i.flags);
        c.map_target(id, new);
        for (n, group) in groups.iter().enumerate() {
            c.out.open(new, n, &[]);
            // A region that only falls through is one more way into the next.
            let mut parts: List<List<usize>> = List::new();
            let mut empty = true;
            for &k in group {
                if empty && let Some(p) = parts.last_mut() {
                    p.push(k);
                } else {
                    parts.push(List::from([k]));
                }
                empty = src.insts_of(i.regions.at(k)).len() == 1 && falls(i.regions.at(k));
            }
            let entry = (parts.len() > 1).then(|| {
                let uint = self.facts.uint_ty();
                let ways: List<(List<Val>, bool)> = parts.iter().map(|p| union(p)).collect();
                let some_default = ways.iter().any(|w| w.1);
                let refs: List<(&[Val], bool)> = ways
                    .iter()
                    .enumerate()
                    .map(|(k, (v, d))| (&v[..], *d || k == 0 && !some_default))
                    .collect();
                let entry = c.out.begin_switch(value, &refs, &[uint]);
                for k in 0..parts.len() {
                    c.out.open(entry, k, &[]);
                    let k = self.facts.uint(k as u32);
                    c.out.jump(Op::Break, entry, &[k]);
                    c.out.close();
                }
                c.out.result(entry, 0)
            });
            for (k, part) in parts.iter().enumerate() {
                let code = i.regions.at(*part.last().expect("a part has a region"));
                let Some(entry) = entry.filter(|_| k + 1 < parts.len()) else {
                    self.ends.push(None);
                    c.region_insts(code, self);
                    self.ends.pop();
                    continue;
                };
                let bool_ = self.facts.bool_ty();
                let k = self.facts.uint(k as u32);
                let runs = c.out.val(Op::Le, 0, &[entry, k], bool_);
                let guard = c.out.begin(Op::If, 0, &[runs], 2, &[]);
                c.out.open(guard, 0, &[]);
                self.ends.push(Some(guard));
                c.region_insts(code, self);
                self.ends.pop();
                c.out.close();
                c.out.open(guard, 1, &[]);
                c.out.jump(Op::Break, guard, &[]);
                c.out.close();
            }
            c.out.close();
        }
        for (o, n) in i.results.iter().zip(c.out.results(new).iter()) {
            c.map(o, Val::value(n));
        }
        true
    }
}
