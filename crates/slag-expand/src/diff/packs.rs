//! Packs in functions that are differentiated.
//!
//! Every pack is known once a function is closed. What `expand` repeats is written out there, and the value of a pack becomes a tuple.
//! So the rules for derivatives only meet tuples, whose elements they already know how to follow.

use super::close::{Close, Copying};
use crate::packs::{MAX_COPIES, not_one, too_many, too_short};
use slag_base::List;
use slag_ir::*;

/// An `expand` that is being copied for one of its elements.
#[derive(Clone, Copy)]
pub(super) struct Element {
    /// Its instruction in the generic function.
    inst: InstId,
    index: usize,
    /// What the region gave.
    value: Option<Val>,
}

impl Close<'_> {
    /// Puts the elements for which the code is copied in the place of those that belong to an `expand` around it.
    pub(super) fn at_element(&mut self, t: TermId) -> TermId {
        if !self.w.terms.has_each(t) {
            return t;
        }
        let mut t = t;
        for e in self.elements.iter().rev() {
            t = self.w.terms.pick(t, e.index);
        }
        let r = self.w.norm(t);
        self.caught(r).unwrap_or(TermId::ERROR)
    }
    /// The types of the elements of a value that is a pack or tuple.
    fn items(&mut self, c: &Copying<'_>, v: Val) -> List<TermId> {
        let t = self.val_type(c, v);
        self.w.tuple_items(t)
    }
    fn item(&mut self, c: &mut Copying<'_>, v: Val, types: &[TermId], i: usize) -> Val {
        if let Some(d) = c.out.def(v)
            && c.out.body().insts[d].op == Op::Make
        {
            return c.out.body().args(d)[i];
        }
        if let Some(t) = v.as_const::<TermId>()
            && let Term::Pack(items) | Term::Composite { items, .. } = self.w.terms.get(t)
            && let Some(&item) = self.w.terms.list(items).get(i)
        {
            return Val::constant(item);
        }
        match types[i] {
            TermId::VOID => Val::constant(TermId::VOID),
            t => c.out.val(Op::Field, i as u32, &[v], t),
        }
    }
    /// The operands of an instruction, with the elements of each pack in the place of the pack.
    fn spread(&mut self, c: &mut Copying<'_>, args: &[Val], is_pack: &[bool]) -> List<Val> {
        let mut out = List::new();
        for (&a, &is_pack) in args.iter().zip(is_pack) {
            if !is_pack {
                out.push(a);
                continue;
            }
            let types = self.items(c, a);
            for i in 0..types.len() {
                out.push(self.item(c, a, &types, i));
            }
        }
        out
    }
    /// The arguments of a call of an instruction, which has no packs.
    pub(super) fn spread_args(&mut self, c: &mut Copying<'_>, sym: Sym, args: &[Val]) -> List<Val> {
        let r = self.w.passed_params(sym);
        let params = self.caught(r).unwrap_or_default();
        let is_pack = params.iter().map(|p| self.w.terms.is_pack_type(p.ty));
        let is_pack: List<bool> = is_pack.collect();
        self.spread(c, args, &is_pack)
    }
    fn give(&mut self, c: &mut Copying<'_>, id: InstId, v: Val) {
        if let Some(r) = c.src.insts[id].results.first() {
            c.map(r, v);
        }
    }
    fn give_tuple(&mut self, c: &mut Copying<'_>, id: InstId, parts: &[Val]) {
        let ty = self.result_type(c, id);
        let v = match parts {
            [] => Val::constant(self.w.terms.add(Term::Composite {
                ty,
                items: ListId::EMPTY,
            })),
            _ => c.out.val(Op::Make, 0, parts, ty),
        };
        self.give(c, id, v);
    }
    fn give_nothing(&mut self, c: &mut Copying<'_>, id: InstId) {
        self.give(c, id, Val::constant(TermId::ERROR));
    }
    fn result_type(&mut self, c: &Copying<'_>, id: InstId) -> TermId {
        match c.src.insts[id].results.first() {
            Some(r) => Edit::ty(self, c.src.values[r]),
            None => TermId::VOID,
        }
    }
    /// Copies an instruction that handles packs. `false` when it does not.
    pub(super) fn packs(&mut self, c: &mut Copying<'_>, id: InstId) -> bool {
        let src = c.src;
        let i = src.insts[id];
        // Whether something in the generic function is a pack, and not a tuple.
        let is_pack = |f: &Self, v: Val| {
            v.as_value()
                .is_some_and(|v| f.w.terms.is_pack_type(src.values[v]))
        };
        match i.op {
            Op::Expand => self.repeat(c, id),
            Op::Break => {
                if self.elements.last().is_none_or(|e| e.inst.0 != i.data) {
                    return false;
                }
                let value = src.args(id).first().map(|&v| c.val(v, self));
                if let Some(e) = self.elements.last_mut() {
                    e.value = Some(value.unwrap_or(Val::constant(TermId::VOID)));
                }
            }
            Op::Each => {
                let v = c.val(src.args(id)[0], self);
                let types = self.items(c, v);
                let is_only = i.data & 1 != 0;
                let (skipped, left_out) = (i.data as u16 as usize >> 1, i.data as usize >> 16);
                let index = match is_only {
                    false => self.elements.last().map_or(0, |e| e.index) + skipped,
                    true => 0,
                };
                if is_only && types.len() != 1 {
                    self.w.report_once(not_one(self.at, types.len()));
                    self.give_nothing(c, id);
                    return true;
                }
                if index + left_out >= types.len() {
                    self.w.report_once(too_short(self.at));
                    self.give_nothing(c, id);
                    return true;
                }
                let v = self.item(c, v, &types, index);
                self.give(c, id, v);
            }
            Op::Take => {
                let v = c.val(src.args(id)[0], self);
                let types = self.items(c, v);
                let n = types.len();
                let part = match i.data {
                    2 => 1.min(n)..n,
                    3 => 0..n.saturating_sub(1),
                    // The checker lets only packs through that have elements.
                    _ if n == 0 => {
                        self.give_nothing(c, id);
                        return true;
                    }
                    end => {
                        let v = self.item(c, v, &types, if end == 0 { 0 } else { n - 1 });
                        self.give(c, id, v);
                        return true;
                    }
                };
                let parts: List<Val> = part.map(|k| self.item(c, v, &types, k)).collect();
                self.give_tuple(c, id, &parts);
            }
            Op::Make | Op::Printf | Op::Abort => {
                let packs: List<bool> = src.args(id).iter().map(|&a| is_pack(self, a)).collect();
                let result = self.result_type(c, id);
                let is_list = self.w.is_tuple(result) || self.w.as_coop_vec(result).is_some();
                // A field of a declared struct has the pack as a whole.
                if i.op == Op::Make && !is_list || !packs.iter().any(|&p| p) {
                    return false;
                }
                let args = c.vals(src.args(id), self);
                let args = self.spread(c, &args, &packs);
                if i.op == Op::Make {
                    self.give_tuple(c, id, &args);
                    return true;
                }
                let types: List<TermId> = i
                    .results
                    .iter()
                    .map(|r| Edit::ty(self, src.values[r]))
                    .collect();
                let new = c.out.emit(i.op, i.data, &args, &types);
                for (o, n) in i.results.iter().zip(c.out.results(new).iter()) {
                    c.map(o, Val::value(n));
                }
            }
            Op::Field => {
                let from = src.args(id)[0];
                if !is_pack(self, from) {
                    return false;
                }
                // The entries before this one can stand for any number of elements.
                let generic = from.as_value().map_or(TermId::ERROR, |v| src.values[v]);
                let mut lens = List::new();
                for entry in self.w.terms.entries(generic) {
                    lens.push(match self.w.terms.is_pack_type(entry) {
                        true => {
                            let t = self.fill(entry);
                            self.w.terms.entries(t).len()
                        }
                        false => 1,
                    });
                }
                let entry = i.data as usize;
                let first: usize = lens[..entry].iter().sum();
                let v = c.val(from, self);
                let types = self.items(c, v);
                if is_pack(self, Val::value(i.results.at(0))) {
                    let all = first..first + lens[entry];
                    let parts: List<Val> = all.map(|k| self.item(c, v, &types, k)).collect();
                    self.give_tuple(c, id, &parts);
                } else {
                    let v = self.item(c, v, &types, first);
                    self.give(c, id, v);
                }
            }
            _ => return false,
        }
        true
    }
    /// Copies the region of an `expand` once for each element.
    fn repeat(&mut self, c: &mut Copying<'_>, id: InstId) {
        let i = c.src.insts[id];
        let ty = self.result_type(c, id);
        if !self.w.is_tuple(ty) {
            if !ty.is_error() {
                self.w.report_once(too_short(self.at));
            }
            self.give_nothing(c, id);
            return;
        }
        let mut parts = List::new();
        for index in 0..self.w.tuple_items(ty).len() {
            if self.copies >= MAX_COPIES {
                // All `expand` around this one stop as well, but only the first one says why.
                if self.copies == MAX_COPIES {
                    self.copies += 1;
                    self.env()
                        .unsupported(too_many(), "use an array and a loop");
                }
                self.give_nothing(c, id);
                return;
            }
            self.copies += 1;
            self.w.meter.work(1);
            self.elements.push(Element {
                inst: id,
                index,
                value: None,
            });
            c.region_insts(i.regions.at(0), self);
            let value = self.elements.pop().and_then(|e| e.value);
            // Without a value the code never comes to its end.
            let Some(value) = value else { return };
            parts.push(value);
        }
        self.give_tuple(c, id, &parts);
    }
}
