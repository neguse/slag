//! Finds the values through which a derivative flows from an input to an output.
//!
//! Everything else is left out of the way back, so the values that it would need are not kept.

use super::make::Make;
use super::{Shape, Treatment, rules};
use slag_base::{List, Map, Table};
use slag_ir::*;
use slag_sema::Res;

/// What a call does to derivatives.
#[derive(Clone, Debug)]
pub(crate) struct CallInfo {
    pub func: TermId,
    pub shape: Shape,
    /// No derivative goes through it.
    pub is_constant: bool,
    /// The way back through it does more than to compute derivatives.
    pub acts: bool,
}

pub(crate) struct Activity {
    /// The value depends on an input, and an output depends on it. For the address of a variable this is about its content.
    pub values: Table<ValueId, bool>,
    pub calls: Map<InstId, CallInfo>,
    /// The variable or parameter that each address points into.
    pub roots: Table<ValueId, Option<ValueId>>,
}

impl Activity {
    /// `is_trivial` says that no derivative goes through the function at all.
    pub fn new(
        m: &mut Make<'_>,
        body: &Body<Generic>,
        shape: &Shape,
        is_trivial: bool,
    ) -> Res<Activity> {
        let walk = body.walk();
        let mut a = Activity {
            values: Table::new(),
            calls: Map::new(),
            roots: Table::new(),
        };
        a.roots.resize(body.values.len(), None);
        for (v, p) in body.params().iter().zip(&shape.params) {
            if p.pass != Pass::In {
                a.roots[v] = Some(v);
            }
        }
        for &id in &walk {
            let i = &body.insts[id];
            match i.op {
                Op::Var => a.roots[i.results.at(0)] = Some(i.results.at(0)),
                Op::FieldPtr | Op::ElemPtr => {
                    let base = body.args(id)[0].as_value();
                    a.roots[i.results.at(0)] = base.and_then(|b| a.roots[b]);
                }
                Op::Call => {
                    let func = m.w.through(TermId(i.data))?;
                    let shape = m.env().shape(func)?;
                    let gives_pointer = shape.gives_pointer();
                    let shape = shape.of_values();
                    let is_constant = i.flags & flags::NO_DIFF != 0
                        || m.env().treatment(func)? == Treatment::Constant
                        || shape.params.len() != i.args.len();
                    // Only the first half of such a call says where the derivative of the pointer is.
                    let acts = !is_constant && (gives_pointer || m.env().acts_back(func)?);
                    a.calls.insert(
                        id,
                        CallInfo {
                            func,
                            shape,
                            is_constant,
                            acts,
                        },
                    );
                }
                _ => {}
            }
        }
        // Whether a value can carry a derivative at all.
        let mut can: Table<ValueId, bool> = Table::new();
        for (_, &ty) in body.values.iter() {
            can.push(!is_trivial && m.differential(ty)?.is_some());
        }
        let varied = a.varied(body, &walk, shape, &can);
        let useful = a.useful(body, &walk, shape, &can);
        for (v, &x) in varied.iter() {
            a.values.push(x && useful[v]);
        }
        Ok(a)
    }
    pub fn root(&self, v: Val) -> Option<ValueId> {
        self.roots[v.as_value()?]
    }
    pub fn is_active(&self, v: Val) -> bool {
        v.as_value().is_some_and(|v| self.values[v])
    }
    /// The content of the place that an address points into is active.
    pub fn is_active_place(&self, v: Val) -> bool {
        self.root(v).is_some_and(|r| self.values[r])
    }
    fn varied(
        &self,
        body: &Body<Generic>,
        walk: &[InstId],
        shape: &Shape,
        can: &Table<ValueId, bool>,
    ) -> Table<ValueId, bool> {
        let mut on: Table<ValueId, bool> = Table::new();
        on.resize(body.values.len(), false);
        for (v, p) in body.params().iter().zip(&shape.params) {
            on[v] = p.dual.is_some() && p.pass != Pass::Out;
        }
        loop {
            let mut changed = false;
            let mut set = |on: &mut Table<ValueId, bool>, v: ValueId| {
                changed |= !on[v] && can[v];
                on[v] |= can[v];
            };
            for &id in walk {
                let i = &body.insts[id];
                let args = body.args(id);
                let is_on = |on: &Table<ValueId, bool>, v: Val| match v.as_value() {
                    Some(v) => on[v] || self.roots[v].is_some_and(|r| on[r]),
                    None => false,
                };
                match i.op {
                    Op::Load => {
                        if is_on(&on, args[0]) && i.flags & flags::NO_DIFF == 0 {
                            set(&mut on, i.results.at(0));
                        }
                    }
                    Op::Store | Op::StoreSwizzle => {
                        if let Some(r) = self.root(args[0])
                            && is_on(&on, args[1])
                        {
                            set(&mut on, r);
                        }
                    }
                    Op::Break => {
                        let by = &body.insts[InstId(i.data)];
                        for (&a, r) in args.iter().zip(by.results.iter()) {
                            if is_on(&on, a) && by.flags & flags::NO_DIFF == 0 {
                                set(&mut on, r);
                            }
                        }
                    }
                    Op::Call => {
                        let c = &self.calls[&id];
                        if c.is_constant {
                            continue;
                        }
                        let mut pairs = c.shape.params.iter().zip(args);
                        let any = pairs.any(|(p, &a)| {
                            p.dual.is_some() && p.pass != Pass::Out && is_on(&on, a)
                        });
                        // What the program gives for the way back may use the derivative of a result that depends on no input.
                        if !any && !c.acts {
                            continue;
                        }
                        for (p, &a) in c.shape.params.iter().zip(args) {
                            if p.dual.is_some()
                                && matches!(p.pass, Pass::Out | Pass::InOut)
                                && let Some(r) = self.root(a)
                            {
                                set(&mut on, r);
                            }
                        }
                        if let (Some(r), Some(_)) = (i.results.first(), c.shape.result.dual) {
                            set(&mut on, r);
                        }
                    }
                    op if rules::has_rule(op)
                        && i.flags & flags::NO_DIFF == 0
                        && args.iter().any(|&a| is_on(&on, a)) =>
                    {
                        set(&mut on, i.results.at(0));
                    }
                    _ => {}
                }
            }
            if !changed {
                return on;
            }
        }
    }
    fn useful(
        &self,
        body: &Body<Generic>,
        walk: &[InstId],
        shape: &Shape,
        can: &Table<ValueId, bool>,
    ) -> Table<ValueId, bool> {
        let mut on: Table<ValueId, bool> = Table::new();
        on.resize(body.values.len(), false);
        for (v, p) in body.params().iter().zip(&shape.params) {
            on[v] = p.dual.is_some() && matches!(p.pass, Pass::Out | Pass::InOut);
        }
        loop {
            let mut changed = false;
            let mut set = |on: &mut Table<ValueId, bool>, v: Val| {
                if let Some(v) = v.as_value() {
                    changed |= !on[v] && can[v];
                    on[v] |= can[v];
                }
            };
            for &id in walk.iter().rev() {
                let i = &body.insts[id];
                let args = body.args(id);
                let result = i.results.first().is_some_and(|r| on[r]);
                match i.op {
                    Op::Return => {
                        if let (Some(&a), Some(_)) = (args.first(), shape.result.dual) {
                            set(&mut on, a);
                        }
                    }
                    Op::Load => {
                        if result && let Some(r) = self.root(args[0]) {
                            set(&mut on, Val::value(r));
                        }
                    }
                    Op::Store | Op::StoreSwizzle => {
                        if self.root(args[0]).is_some_and(|r| on[r]) {
                            set(&mut on, args[1]);
                        }
                    }
                    Op::Break => {
                        let to = body.insts[InstId(i.data)].results;
                        for (&a, r) in args.iter().zip(to.iter()) {
                            if on[r] {
                                set(&mut on, a);
                            }
                        }
                    }
                    Op::Call => {
                        let c = &self.calls[&id];
                        if c.is_constant {
                            continue;
                        }
                        let mut any = result && c.shape.result.dual.is_some();
                        for (p, &a) in c.shape.params.iter().zip(args) {
                            any |= p.dual.is_some()
                                && matches!(p.pass, Pass::Out | Pass::InOut)
                                && self.root(a).is_some_and(|r| on[r]);
                        }
                        // It may also give an input a derivative that comes from no output.
                        if !any && !c.acts {
                            continue;
                        }
                        for (p, &a) in c.shape.params.iter().zip(args) {
                            if p.dual.is_none() || p.pass == Pass::Out {
                                continue;
                            }
                            match self.root(a) {
                                Some(r) => set(&mut on, Val::value(r)),
                                None => set(&mut on, a),
                            }
                        }
                    }
                    op if rules::has_rule(op) && result && i.flags & flags::NO_DIFF == 0 => {
                        for &a in args {
                            set(&mut on, a);
                        }
                    }
                    _ => {}
                }
            }
            if !changed {
                return on;
            }
        }
    }
    /// The instruction or something in it takes part in the way back.
    pub fn is_involved(&self, body: &Body<Generic>, id: InstId) -> bool {
        let mut open: List<InstId> = List::from([id]);
        while let Some(id) = open.pop() {
            let i = &body.insts[id];
            let args = body.args(id);
            let is_here = match i.op {
                Op::Store | Op::StoreSwizzle => self.is_active_place(args[0]),
                Op::Call => {
                    self.calls[&id].acts
                        || i.results.iter().any(|r| self.values[r])
                        || args.iter().any(|&a| self.is_active_place(a))
                }
                Op::Var => false,
                _ => i.results.iter().any(|r| self.values[r]),
            };
            if is_here {
                return true;
            }
            for r in i.regions.iter() {
                open.extend_from_slice(body.insts_of(r));
            }
        }
        false
    }
}
