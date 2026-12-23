//! Which values are written where they are used, and which get a name.
//!
//! A value goes into the expression that uses it when it is used once, in the same region, and nothing in between has an effect.
//! Then the text computes the same thing in the same order as the instructions.
//! Addresses, resources and fields are always written in place, because a name for them would only hide what they are.

use super::Emitter;
use slag_base::{List, Map, Range, Table};
use slag_ir::*;

/// Decisions about the values of one function.
#[derive(Default)]
pub struct Plan {
    /// How many operands each value is.
    pub uses: Table<ValueId, u32>,
    /// Whether the value has no name of its own.
    pub inline: Table<ValueId, bool>,
    pub defs: Table<ValueId, Option<InstId>>,
    /// The values that are all that their statement has besides a place, so that a name would not make it shorter.
    pub whole: Table<ValueId, bool>,
    /// The `if` instructions that are written as `a || b` or `a && b`.
    pub logic: Map<InstId, Logic>,
    /// For the first store to a variable, the variable, when the store can be written as its declaration.
    pub init: Map<InstId, InstId>,
    /// The variables that `init` declares.
    pub late: Map<InstId, ()>,
}

/// An `if` that gives a `bool`, one of whose regions gives a constant and the other one computes without effects.
#[derive(Clone, Copy)]
pub struct Logic {
    pub or: bool,
    /// The region that is computed if the condition does not decide.
    pub rest: RegionId,
}

/// The most instructions in the second operand of a `||` or `&&` that was an `if`. It has no name even if its text is long.
const LONGEST_LOGIC: usize = 8;

/// Where the text of an instruction ends up.
#[derive(Clone, Copy, PartialEq)]
enum At {
    /// After this many effects in its region.
    Once(u32),
    /// In several places, or in another region.
    Many,
}

impl Emitter<'_> {
    pub fn plan(&mut self, f: FuncId) -> Plan {
        let m = self.m;
        let body = &m.funcs[f].body;
        let n = body.values.len();
        let mut p = Plan::default();
        p.uses.resize(n, 0);
        p.inline.resize(n, false);
        p.whole.resize(n, false);
        p.defs.resize(n, None);

        // Only regions that can be reached count. Others are left over from code after a jump.
        let mut regions: List<RegionId> = List::new();
        regions.push(body.root);
        let mut home: Table<InstId, (RegionId, u32)> = Table::new();
        home.resize(body.insts.len(), (body.root, 0));
        let mut parent: Table<RegionId, Option<InstId>> = Table::new();
        parent.resize(body.regions.len(), None);
        let mut effects: Table<InstId, u32> = Table::new();
        effects.resize(body.insts.len(), 0);
        let mut user: Table<ValueId, Option<InstId>> = Table::new();
        user.resize(n, None);
        let mut next = 0;
        while let Some(&r) = regions.get(next) {
            next += 1;
            for (k, &i) in body.insts_of(r).iter().enumerate() {
                home[i] = (r, k as u32);
                for v in body.args(i).iter().filter_map(|a| a.as_value()) {
                    p.uses[v] += 1;
                    user[v] = Some(i);
                }
                for v in body.insts[i].results.iter() {
                    p.defs[v] = Some(i);
                }
                for inner in body.insts[i].regions.iter() {
                    parent[inner] = Some(i);
                    regions.push(inner);
                }
            }
        }

        self.find_declarations(body, &regions, &home, &parent, &mut p);

        // Inner regions come after outer ones, and an outer `if` can be written as an operator only if those in it can.
        for &r in regions.iter().rev() {
            for &i in body.insts_of(r) {
                if let Some(l) = self.logic(body, &p, &home, &user, i) {
                    p.logic.insert(i, l);
                }
            }
        }
        for &r in &regions {
            let mut count = 0;
            for &i in body.insts_of(r) {
                effects[i] = count;
                count += (self.has_effect(body, i) && !p.logic.contains_key(&i)) as u32;
            }
        }

        // Whether a value depends on neighbouring threads, which has to stay outside of conditions.
        let mut cross: Table<ValueId, bool> = Table::new();
        cross.resize(n, false);
        for &r in &regions {
            for &i in body.insts_of(r) {
                let any = self.effect(body, i) == Effect::Cross
                    || body
                        .args(i)
                        .iter()
                        .any(|a| a.as_value().is_some_and(|v| cross[v]));
                for v in body.insts[i].results.iter() {
                    cross[v] = any;
                }
            }
        }

        let mut at: Table<InstId, At> = Table::new();
        at.resize(body.insts.len(), At::Many);
        for &r in &regions {
            // Users come after definitions, so going backwards the place of a user is already known.
            for &i in body.insts_of(r).iter().rev() {
                at[i] = At::Once(effects[i]);
                let results = body.insts[i].results;
                let (Some(v), 1) = (results.first(), results.len()) else {
                    continue;
                };
                let single = user[v].filter(|&u| p.uses[v] == 1 && home[u].0 == r);
                let place = single.map_or(At::Many, |u| at[u]);
                if self.is_from_heap(body, &p.defs, i) {
                    continue;
                }
                if self.is_address(body, i) {
                    p.inline[v] = true;
                    at[i] = place;
                    continue;
                }
                let Some(u) = single else { continue };
                let still = match place {
                    At::Many => false,
                    At::Once(e) => e == effects[i] || self.is_constant_load(body, i),
                };
                let k = body
                    .args(u)
                    .iter()
                    .position(|a| a.as_value() == Some(v))
                    .unwrap_or(0);
                let conditional = match body.insts[u].op {
                    Op::And | Op::Or => k == 1,
                    Op::Select => k > 0,
                    _ => false,
                };
                if still
                    && !self.needs_statement(body, i)
                    && !self.is_precise(&body.insts[i])
                    && !(conditional && cross[v])
                    && !self.repeats(body, &p.defs, u, k)
                    && self.can_nest(body, &p, i, u)
                {
                    p.inline[v] = true;
                    at[i] = place;
                    p.whole[v] = match body.insts[u].op {
                        Op::Break | Op::Next => true,
                        // A larger value may be taken apart there, and then its text would stand more than once.
                        Op::Store | Op::Return => {
                            matches!(
                                self.m.ty(body.values[v]),
                                Type::Scalar(_) | Type::Vector(..)
                            )
                        }
                        _ => false,
                    };
                }
            }
        }
        let rest = p.logic.iter().map(|(_, l)| l.rest);
        for i in rest.flat_map(|r| body.insts_of(r)) {
            for v in body.insts[*i].results.iter() {
                p.whole[v] = true;
            }
        }
        p
    }

    /// Finds out whether an `if` can be written as an operator.
    ///
    /// Nothing in it may need a statement, because that would run whatever the condition is.
    fn logic(
        &self,
        body: &Body<Target>,
        p: &Plan,
        home: &Table<InstId, (RegionId, u32)>,
        user: &Table<ValueId, Option<InstId>>,
        i: InstId,
    ) -> Option<Logic> {
        let inst = &body.insts[i];
        let hints = body::flags::BRANCH | body::flags::FLATTEN;
        if inst.op != Op::If || inst.flags & hints != 0 || inst.results.len() != 1 {
            return None;
        }
        let v = body.result(i)?;
        if self.m.ty(body.values[v]) != Type::Scalar(Scalar::Bool) || p.uses[v] == 0 {
            return None;
        }
        let gives = |r: RegionId, wanted: bool| {
            let &[only] = body.insts_of(r) else {
                return false;
            };
            let known = body.args(only).first().and_then(|a| a.as_const());
            body.insts[only].op == Op::Break
                && known.is_some_and(|c: ConstId| {
                    matches!(self.m.consts.get(c), Const::Scalar(_, b) if (*b != 0) == wanted)
                })
        };
        let [then, other] = [inst.regions.at(0), inst.regions.at(1)];
        let (or, rest) = if gives(then, true) {
            (true, other)
        } else if gives(other, false) {
            (false, then)
        } else {
            return None;
        };
        let (&last, before) = body.insts_of(rest).split_last()?;
        if body.insts[last].op != Op::Break
            || body.insts[last].data != i.0
            || before.len() > LONGEST_LOGIC
        {
            return None;
        }
        let nests = |&k: &InstId| {
            let Some(v) = body.result(k) else {
                return false;
            };
            if self.is_address(body, k) {
                return true;
            }
            let quiet = matches!(self.effect(body, k), Effect::Pure | Effect::Reads)
                && body.insts[k].op != Op::Var;
            let Some(u) = user[v].filter(|&u| p.uses[v] == 1 && home[u].0 == rest) else {
                return false;
            };
            let at = body.args(u).iter().position(|a| a.as_value() == Some(v));
            (quiet || p.logic.contains_key(&k))
                && !self.needs_statement(body, k)
                && !self.is_precise(&body.insts[k])
                && !self.repeats(body, &p.defs, u, at.unwrap_or(0))
                && self.can_nest(body, p, k, u)
        };
        before.iter().all(nests).then_some(Logic { or, rest })
    }

    /// Finds the variables whose first use is a store of the whole variable in the same region.
    fn find_declarations(
        &self,
        body: &Body<Target>,
        regions: &[RegionId],
        home: &Table<InstId, (RegionId, u32)>,
        parent: &Table<RegionId, Option<InstId>>,
        p: &mut Plan,
    ) {
        let mut first: Map<InstId, InstId> = Map::new();
        for &r in regions {
            for &i in body.insts_of(r) {
                for v in body.args(i).iter().filter_map(|a| a.as_value()) {
                    let Some(var) = p.defs[v].filter(|&d| body.insts[d].op == Op::Var) else {
                        continue;
                    };
                    let mut at = i;
                    while home[at].0 != home[var].0 {
                        let Some(outer) = parent[home[at].0] else {
                            break;
                        };
                        at = outer;
                    }
                    let old = first.get_or_insert_with(var, || at);
                    if home[at].1 < home[*old].1 {
                        *old = at;
                    }
                }
            }
        }
        for (&var, &i) in first.iter() {
            let args = body.args(i);
            if body.insts[i].op == Op::Store
                && args[0].as_value() == body.result(var)
                && args[1] != args[0]
            {
                p.init.insert(i, var);
                p.late.insert(var, ());
            }
        }
    }

    /// What an instruction does, seen from outside the function that a call names.
    pub fn effect(&self, body: &Body<Target>, i: InstId) -> Effect {
        let inst = &body.insts[i];
        match inst.op {
            Op::Call => self
                .effects
                .get(&FuncId(inst.data))
                .copied()
                .unwrap_or(Effect::Writes),
            Op::Atomic if Atomic::from_bits(inst.data) == Atomic::Load => Effect::Reads,
            op => op.effect(),
        }
    }
    fn has_effect(&self, body: &Body<Target>, i: InstId) -> bool {
        body.insts[i].op != Op::Var
            && matches!(self.effect(body, i), Effect::Writes | Effect::Control)
    }
    /// Whether an instruction only names a place, a resource or a part of a value.
    fn is_address(&self, body: &Body<Target>, i: InstId) -> bool {
        match body.insts[i].op {
            Op::FieldPtr
            | Op::ElemPtr
            | Op::OutletPtr
            | Op::ConstPtr
            | Op::BufPtr
            | Op::BytePtr
            | Op::Field
            | Op::SystemValue => true,
            Op::Load => {
                let result = body.result(i).map(|v| self.m.ty(body.values[v]));
                result.is_some_and(Type::is_resource)
                    || body.args(i)[0].as_const::<ConstId>().is_some_and(|c| {
                        match *self.m.consts.get(c) {
                            Const::Global(g) => matches!(
                                self.m.globals[g].kind,
                                GlobalKind::Const
                                    | GlobalKind::Specialization(_)
                                    | GlobalKind::Input
                            ),
                            _ => false,
                        }
                    })
            }
            _ => false,
        }
    }
    /// Whether an instruction takes a resource out of a heap of D3D. The result becomes a variable, which gives the resource its type.
    fn is_from_heap(
        &self,
        body: &Body<Target>,
        defs: &Table<ValueId, Option<InstId>>,
        i: InstId,
    ) -> bool {
        self.lang == Lang::Hlsl
            && body.insts[i].op == Op::Load
            && self
                .resource_of(body, defs, body.args(i)[0])
                .is_some_and(|g| self.m.globals[g].kind == GlobalKind::Heap)
    }
    /// Whether an instruction reads memory that nobody writes while the shader runs.
    fn is_constant_load(&self, body: &Body<Target>, i: InstId) -> bool {
        body.insts[i].op == Op::Load
            && matches!(
                self.val_type(body, body.args(i)[0]),
                Type::Ptr {
                    space: Space::Uniform | Space::Push | Space::Input,
                    ..
                }
            )
    }
    /// Whether the result must have a declaration that says that it is precise.
    pub fn is_precise(&self, inst: &Inst) -> bool {
        inst.flags & body::flags::PRECISE != 0
            && matches!(self.lang, Lang::Hlsl | Lang::Glsl)
            && matches!(
                inst.op,
                Op::Neg
                    | Op::Add
                    | Op::Sub
                    | Op::Mul
                    | Op::Div
                    | Op::Rem
                    | Op::Mad
                    | Op::Fma
                    | Op::Lerp
                    | Op::Dot
                    | Op::MatMul
            )
    }
    /// Whether the text of `i` is allowed inside the text of its user.
    fn can_nest(&self, body: &Body<Target>, p: &Plan, i: InstId, user: InstId) -> bool {
        if p.logic.contains_key(&i) {
            return true;
        }
        if matches!(self.effect(body, i), Effect::Writes | Effect::Control) {
            return false;
        }
        let ty = body.result(i).map(|v| self.m.ty(body.values[v]));
        let aggregate = matches!(ty, Some(Type::Array { .. } | Type::Struct(_)));
        if self.lang == Lang::Hlsl && aggregate && matches!(body.insts[i].op, Op::Make | Op::Splat)
        {
            // HLSL has no constructor for these. A list in braces stands only in a declaration.
            return body.insts[user].op == Op::Make || p.init.contains_key(&user);
        }
        true
    }
    pub fn val_type(&self, body: &Body<Target>, v: Val) -> Type {
        match v.operand::<ConstId>() {
            Operand::Value(v) => self.m.ty(body.values[v]),
            Operand::Const(c) => self.const_type(c),
        }
    }
    pub fn const_type(&self, c: ConstId) -> Type {
        match *self.m.consts.get(c) {
            Const::Scalar(s, _) => Type::Scalar(s),
            Const::Composite(t, _)
            | Const::Zero(t)
            | Const::Undef(t)
            | Const::Calc { ty: t, .. } => self.m.ty(t),
            Const::Global(g) => Type::Ptr {
                to: self.m.globals[g].ty,
                space: self.m.globals[g].space,
            },
            Const::String(_) => Type::String,
        }
    }
}

/// The instructions of a function in the order in which its regions are written.
pub fn all_insts(body: &Body<Target>) -> List<InstId> {
    let mut out = List::new();
    let mut open: List<Range<OrderId>> = List::new();
    open.push(body.regions[body.root].insts);
    while let Some(r) = open.pop() {
        for o in r.iter() {
            let i = body.order[o];
            out.push(i);
            for inner in body.insts[i].regions.iter() {
                open.push(body.regions[inner].insts);
            }
        }
    }
    out
}
