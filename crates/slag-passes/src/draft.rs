//! A body that can be changed in place, for passes that move code around.

use crate::facts::Facts;
use slag_base::{List, Loc, Map, Name, Table};
use slag_ir::*;

#[derive(Clone, Debug)]
pub struct DraftInst {
    pub op: Op,
    pub flags: u16,
    /// As in [`Inst`], except that the cases of a `switch` are in `cases`.
    pub data: u32,
    pub args: List<Val>,
    pub results: List<ValueId>,
    pub regions: List<RegionId>,
    pub cases: List<(List<Val>, bool)>,
    pub loc: Loc,
    /// The region that contains the instruction.
    pub home: RegionId,
}

#[derive(Clone, Default, Debug)]
pub struct DraftRegion {
    pub params: List<ValueId>,
    pub insts: List<InstId>,
    pub owner: Option<InstId>,
}

pub struct Draft<P: Phase> {
    pub values: Table<ValueId, P::Ty>,
    pub insts: Table<InstId, DraftInst>,
    pub regions: Table<RegionId, DraftRegion>,
    pub root: RegionId,
    names: Map<ValueId, Name>,
    replaced: Table<ValueId, Option<Val>>,
}

impl<P: Phase> Draft<P> {
    pub fn new(b: &Body<P>) -> Self {
        let mut regions: Table<RegionId, DraftRegion> = b
            .regions
            .iter()
            .map(|(r, region)| DraftRegion {
                params: region.params.iter().collect(),
                insts: List::from(b.insts_of(r)),
                owner: None,
            })
            .collect();
        let mut home: Table<InstId, RegionId> = Table::new();
        home.resize(b.insts.len(), b.root);
        for (r, region) in b.regions.iter() {
            for i in region.insts.iter() {
                home[b.order[i]] = r;
            }
        }
        for (id, i) in b.insts.iter() {
            for r in i.regions.iter() {
                regions[r].owner = Some(id);
            }
        }
        let insts = b
            .insts
            .iter()
            .map(|(id, i)| DraftInst {
                op: i.op,
                flags: i.flags,
                data: i.data,
                args: List::from(b.args(id)),
                results: i.results.iter().collect(),
                regions: i.regions.iter().collect(),
                cases: match i.op {
                    Op::Switch => b
                        .cases_of(id)
                        .iter()
                        .map(|c| (List::from(b.args.slice(c.values)), c.default))
                        .collect(),
                    _ => List::new(),
                },
                loc: i.loc,
                home: home[id],
            })
            .collect();
        let mut replaced = Table::new();
        replaced.resize(b.values.len(), None);
        Draft {
            values: b.values.clone(),
            insts,
            regions,
            root: b.root,
            names: b.names.clone(),
            replaced,
        }
    }
    /// The construct around a region, a jump or another instruction.
    pub fn parent(&self, i: InstId) -> Option<InstId> {
        self.regions[self.insts[i].home].owner
    }
    pub fn value(&mut self, ty: P::Ty) -> ValueId {
        self.replaced.push(None);
        self.values.push(ty)
    }
    /// Uses `new` wherever `old` is used.
    pub fn replace(&mut self, old: ValueId, new: Val) {
        self.replaced[old] = Some(new);
    }
    /// The operand that stands for `v` now.
    pub fn now(&self, mut v: Val) -> Val {
        while let Some(new) = v.as_value().and_then(|v| self.replaced[v]) {
            v = new;
        }
        v
    }
    pub fn region(&mut self, owner: Option<InstId>) -> RegionId {
        self.regions.push(DraftRegion {
            owner,
            ..DraftRegion::default()
        })
    }
    /// Makes an instruction that is in no region yet.
    pub fn inst(&mut self, op: Op, data: u32, args: &[Val], loc: Loc) -> InstId {
        self.insts.push(DraftInst {
            op,
            flags: 0,
            data,
            args: List::from(args),
            results: List::new(),
            regions: List::new(),
            cases: List::new(),
            loc,
            home: self.root,
        })
    }
    pub fn insert(&mut self, r: RegionId, at: usize, i: InstId) {
        self.insts[i].home = r;
        self.regions[r].insts.insert(at, i);
    }
    pub fn append(&mut self, r: RegionId, i: InstId) {
        let at = self.regions[r].insts.len();
        self.insert(r, at, i);
    }
    /// Takes the instructions from position `at` on out of a region.
    pub fn cut(&mut self, r: RegionId, at: usize) -> List<InstId> {
        self.regions[r].insts.split_off(at)
    }
    pub fn append_all(&mut self, r: RegionId, insts: List<InstId>) {
        for &i in &insts {
            self.insts[i].home = r;
        }
        self.regions[r].insts.extend(insts);
    }
    pub fn position(&self, i: InstId) -> usize {
        self.regions[self.insts[i].home]
            .insts
            .iter()
            .position(|x| *x == i)
            .expect("an instruction is in its region")
    }
    pub fn finish<F: Facts<P>>(self, _: &F) -> Body<P> {
        let params: List<P::Ty> = self.regions[self.root]
            .params
            .iter()
            .map(|v| self.values[*v])
            .collect();
        let mut w = Writer {
            out: Builder::new(&params),
            values: Table::new(),
            insts: Table::new(),
            d: &self,
        };
        w.values.resize(self.values.len(), None);
        w.insts.resize(self.insts.len(), None);
        for (k, &v) in self.regions[self.root].params.iter().enumerate() {
            let new = w.out.param(k);
            w.map(v, new);
        }
        w.region(self.root);
        w.out.finish()
    }
}

struct Writer<'a, P: Phase> {
    d: &'a Draft<P>,
    out: Builder<P>,
    values: Table<ValueId, Option<Val>>,
    insts: Table<InstId, Option<InstId>>,
}

impl<P: Phase> Writer<'_, P> {
    fn map(&mut self, old: ValueId, new: Val) {
        self.values[old] = Some(new);
        if let Some(&n) = self.d.names.get(&old) {
            self.out.name(new, n);
        }
    }
    fn vals(&self, vs: &[Val]) -> List<Val> {
        vs.iter()
            .map(|&v| match self.d.now(v).as_value() {
                Some(v) => self.values[v].expect("a value is defined before it is used"),
                None => self.d.now(v),
            })
            .collect()
    }
    fn tys(&self, vs: &[ValueId]) -> List<P::Ty> {
        vs.iter().map(|v| self.d.values[*v]).collect()
    }
    fn region(&mut self, r: RegionId) {
        let d = self.d;
        for &id in &d.regions[r].insts {
            let i = &d.insts[id];
            let args = self.vals(&i.args);
            let results = self.tys(&i.results);
            self.out.loc = i.loc;
            let new = match i.op {
                Op::Switch => {
                    let cases: List<(List<Val>, bool)> =
                        i.cases.iter().map(|(v, d)| (self.vals(v), *d)).collect();
                    let refs: List<(&[Val], bool)> =
                        cases.iter().map(|(v, d)| (&v[..], *d)).collect();
                    self.out.begin_switch(args[0], &refs, &results)
                }
                op if op.has_regions() => {
                    self.out.begin(op, i.data, &args, i.regions.len(), &results)
                }
                op => {
                    let data = match op {
                        Op::Break | Op::Continue | Op::Next => {
                            self.insts[InstId(i.data)]
                                .expect("the target of a jump encloses the jump")
                                .0
                        }
                        _ => i.data,
                    };
                    self.out.emit(op, data, &args, &results)
                }
            };
            self.out.set_flags(new, i.flags);
            self.insts[id] = Some(new);
            for (k, &r) in i.regions.iter().enumerate() {
                let params = self.tys(&d.regions[r].params);
                let opened = self.out.open(new, k, &params);
                for (&o, n) in d.regions[r].params.iter().zip(opened.iter()) {
                    self.map(o, Val::value(n));
                }
                self.region(r);
                self.out.close();
            }
            for (&o, n) in i.results.iter().zip(self.out.results(new).iter()) {
                self.map(o, Val::value(n));
            }
        }
    }
}
