//! Reading one body while another one is written.

use super::make::Make;
use slag_base::{List, Map, Table};
use slag_ir::*;

/// A body that is read, and what stands for its values in the body that is written.
pub(crate) struct Old<'b> {
    pub body: &'b Body<Generic>,
    vals: Table<ValueId, Option<Val>>,
    targets: Map<InstId, InstId>,
}

impl<'b> Old<'b> {
    pub fn new(body: &'b Body<Generic>) -> Old<'b> {
        let mut vals = Table::new();
        vals.resize(body.values.len(), None);
        Old {
            body,
            vals,
            targets: Map::new(),
        }
    }
    pub fn map(&mut self, m: &mut Make<'_>, old: ValueId, new: Val) {
        self.vals[old] = Some(new);
        if let Some(&n) = self.body.names.get(&old) {
            m.b.name(new, n);
        }
    }
    pub fn map_target(&mut self, old: InstId, new: InstId) {
        self.targets.insert(old, new);
    }
    /// The new operand for an old one. Constants are the same in both.
    pub fn val(&self, v: Val) -> Val {
        match v.as_value() {
            Some(v) => self.vals[v].expect("a value is defined before it is used"),
            None => v,
        }
    }
    pub fn vals(&self, vs: &[Val]) -> List<Val> {
        vs.iter().map(|&v| self.val(v)).collect()
    }
    pub fn target(&self, old: u32) -> InstId {
        *self
            .targets
            .get(&InstId(old))
            .expect("the target of a jump encloses the jump")
    }
    pub fn args(&self, id: InstId) -> List<Val> {
        self.vals(self.body.args(id))
    }
    pub fn result_types(&self, id: InstId) -> List<TermId> {
        let i = &self.body.insts[id];
        i.results.iter().map(|r| self.body.values[r]).collect()
    }
    /// Copies an instruction without regions that is no jump.
    pub fn copy(&mut self, m: &mut Make<'_>, id: InstId) -> InstId {
        let i = self.body.insts[id];
        let args = self.args(id);
        let types = self.result_types(id);
        let new = m.b.emit(i.op, i.data, &args, &types);
        m.b.set_flags(new, i.flags);
        self.map_results(m, id, new);
        new
    }
    /// Says that the first results of a new instruction are those of an old one.
    pub fn map_results(&mut self, m: &mut Make<'_>, old: InstId, new: InstId) {
        for (i, r) in self.body.insts[old].results.iter().enumerate() {
            let v = m.b.result(new, i);
            self.map(m, r, v);
        }
    }
    /// Starts an instruction with regions like an old one, with further results.
    pub fn begin(&mut self, m: &mut Make<'_>, id: InstId, more: &[TermId]) -> InstId {
        let i = self.body.insts[id];
        let args = self.args(id);
        let mut types = self.result_types(id);
        types.extend_from_slice(more);
        let new = if i.op == Op::Switch {
            let cases: List<(List<Val>, bool)> = self
                .body
                .cases_of(id)
                .iter()
                .map(|c| (self.vals(self.body.args.slice(c.values)), c.default))
                .collect();
            let refs: List<(&[Val], bool)> = cases.iter().map(|(v, d)| (&v[..], *d)).collect();
            m.b.begin_switch(args[0], &refs, &types)
        } else {
            m.b.begin(i.op, i.data, &args, i.regions.len(), &types)
        };
        m.b.set_flags(new, i.flags);
        self.map_target(id, new);
        new
    }
}
