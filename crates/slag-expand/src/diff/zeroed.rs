//! Which memory of a function holds zeros in its derivatives before the program stores something there.
//!
//! In the function itself such memory is undefined, and the program gets a warning when it may read it.
//! Upstream begins with zeros in derivatives, so a shader that was written for it can depend on them without anybody knowing.
//! It does so for everything that is still memory at that point, which a variable is not when the program only sets it as a whole.
//! Reading such a variable too early gives any value in both compilers, mostly the one that some branch sets.

use super::make::Make;
use slag_base::{Set, Table};
use slag_ir::*;
use slag_lower::GenericFunc;
use slag_sema::Res;

/// The variables whose parts get values, or whose address goes elsewhere.
fn stay_memory(body: &Body<Generic>) -> Set<ValueId> {
    // The variable that an address leads into.
    let mut within: Table<ValueId, Option<ValueId>> = Table::new();
    within.resize(body.values.len(), None);
    let mut found = Set::new();
    for id in body.walk() {
        let i = &body.insts[id];
        if i.op == Op::Var {
            let v = i.results.at(0);
            within[v] = Some(v);
        }
        for (n, a) in body.args(id).iter().enumerate() {
            let Some((a, v)) = a.as_value().and_then(|a| Some((a, within[a]?))) else {
                continue;
            };
            match i.op {
                Op::FieldPtr | Op::ElemPtr => within[i.results.at(0)] = Some(v),
                Op::Load => {}
                Op::Store if n == 0 && a == v => {}
                _ => {
                    found.insert(v);
                }
            }
        }
    }
    found
}

/// The variables, and the parameters for results, that may be read before they have got a whole value.
pub(crate) fn find(f: &GenericFunc) -> Set<ValueId> {
    let body = &f.body;
    let mut home: Table<InstId, RegionId> = Table::new();
    home.resize(body.insts.len(), body.root);
    for r in body.regions.ids() {
        for &id in body.insts_of(r) {
            home[id] = r;
        }
    }
    // Where each of them began, as long as nothing has used it.
    let mut fresh: Table<ValueId, Option<RegionId>> = Table::new();
    fresh.resize(body.values.len(), None);
    let results = || {
        let all = body.params().iter().zip(&f.params);
        all.filter(|(_, p)| p.pass == Pass::Out).map(|(v, _)| v)
    };
    for v in results() {
        fresh[v] = Some(body.root);
    }
    let mut found = Set::new();
    for id in body.walk() {
        let i = &body.insts[id];
        for (n, a) in body.args(id).iter().enumerate() {
            let Some((v, began)) = a.as_value().and_then(|v| Some((v, fresh[v].take()?))) else {
                continue;
            };
            // A store in a region inside may not happen.
            if i.op != Op::Store || n != 0 || home[id] != began {
                found.insert(v);
            }
        }
        match i.op {
            Op::Var => fresh[i.results.at(0)] = Some(home[id]),
            // The caller sees the parameters after every one of them.
            Op::Return => {
                for v in results().filter(|&v| fresh[v].is_some()) {
                    found.insert(v);
                }
            }
            _ => {}
        }
    }
    found
}

/// Marks the variables among them.
pub(crate) fn mark(f: &mut GenericFunc) {
    let found = find(f);
    let memory = stay_memory(&f.body);
    for (_, i) in f.body.insts.iter_mut().filter(|(_, i)| i.op == Op::Var) {
        let v = i.results.at(0);
        if found.contains(&v) && memory.contains(&v) {
            i.flags |= flags::ZEROED;
        }
    }
}

impl Make<'_> {
    /// Stores zeros into a parameter for a result.
    pub fn start_with_zeros(&mut self, a: Val) -> Res<()> {
        let ty = self.ty(a)?;
        let ty = self.pointee(ty);
        // No value of a resource stands for zeros.
        if !self.w.holds_resources(ty)? {
            let zero = self.zero(ty);
            self.store(a, zero);
        }
        Ok(())
    }
}
