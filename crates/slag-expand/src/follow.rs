//! What a function gives, as far as it is known before a program runs.
//!
//! The values of specialization constants and of `static` variables are found by following the functions that compute them.
//! Giving up is always right, because the program itself computes what stays open.

use crate::Expansion;
use slag_base::{List, Map, list};
use slag_ir::fold::{self, Tables, split};
use slag_ir::*;
use slag_sema::{Res, World};

/// The most instructions for one result. Each part of a value that is taken apart, put together or copied counts as one more.
const MAX_STEPS: u32 = 1 << 12;
/// The most instructions of which each needs the result of the next one.
const MAX_CHAIN: u32 = 64;
/// The most regions inside of each other, over all functions that call each other. Each of them takes some of the stack.
const MAX_DEPTH: u32 = 64;

/// How a region ends.
enum End {
    /// A jump, the instruction that it names, and the values that it brings there.
    Jump(Op, InstId, List<ConstId>),
    /// The next region of the same `switch` goes on.
    Fallthrough,
    Return(Option<ConstId>),
}

/// Where a region goes on: behind an instruction with its results, or nowhere, because it has ended.
/// Without an end, nobody knows what happens there.
type After<T> = Result<T, Option<End>>;

/// What a function gets for a parameter.
enum Given {
    Value(ConstId),
    /// What is in a variable that the function can change.
    Variable(Content),
}

/// What a function leaves behind.
struct Returned {
    value: Option<ConstId>,
    /// What is in the variables that it has got.
    variables: List<Content>,
}

/// What is in a variable or in a part of it. A part is undefined as long as nothing has been stored there.
#[derive(Clone, PartialEq)]
enum Content {
    Whole(ConstId),
    Parts(List<Content>),
}

impl Content {
    /// The part at the end of a way.
    fn at(&mut self, t: &mut Tables, way: &[u32], steps: &mut u32) -> Option<&mut Content> {
        let Some((&k, rest)) = way.split_first() else {
            return Some(self);
        };
        if let Content::Whole(c) = *self {
            let mut parts = List::new();
            while let Some(part) = fold::part(t, c, parts.len() as u32) {
                count(steps)?;
                parts.push(Content::Whole(part));
            }
            *self = Content::Parts(parts);
        }
        match self {
            Content::Parts(parts) => parts.get_mut(k as usize)?.at(t, rest, steps),
            Content::Whole(_) => None,
        }
    }
    /// All of it as one constant, if every part has a value.
    fn constant(&self, t: &mut Tables, ty: TypeId, steps: &mut u32) -> Option<ConstId> {
        let parts = match self {
            Content::Whole(c) => {
                let is_known = !matches!(t.consts.get(*c), Const::Undef(_));
                return is_known.then_some(*c);
            }
            Content::Parts(parts) => parts,
        };
        let mut all = List::new();
        for (k, part) in (0..).zip(parts) {
            count(steps)?;
            let ty = fold::part_type(t, ty, k)?;
            all.push(Val::constant(part.constant(t, ty, steps)?));
        }
        fold::instruction(t, Op::Make, 0, &all, ty)?.as_const()
    }
    fn copy(&self, steps: &mut u32) -> Option<Content> {
        count(steps)?;
        Some(match self {
            Content::Whole(c) => Content::Whole(*c),
            Content::Parts(parts) => {
                let parts: Option<_> = parts.iter().map(|p| p.copy(steps)).collect();
                Content::Parts(parts?)
            }
        })
    }
}

/// Takes one more step, if there is one left.
fn count(steps: &mut u32) -> Option<()> {
    *steps += 1;
    (*steps <= MAX_STEPS).then_some(())
}

/// A part of a variable of the function, or of a global one.
#[derive(Clone)]
struct Place {
    root: Val,
    /// The numbers of the parts that lead there.
    way: List<u32>,
}

/// The function that is being followed, and what is known about its values.
struct Frame {
    body: Body<Mono>,
    known: Map<ValueId, ConstId>,
    /// Where the addresses lead.
    places: Map<ValueId, Place>,
    variables: Map<ValueId, Content>,
    /// How many regions are open, also in the functions that wait for this one.
    depth: u32,
}

impl Frame {
    fn get(&self, v: Val) -> Option<ConstId> {
        match v.operand() {
            Operand::Value(v) => self.known.get(&v).copied(),
            Operand::Const(c) => Some(c),
        }
    }
    fn args(&self, i: InstId) -> Option<List<ConstId>> {
        self.body.args(i).iter().map(|&a| self.get(a)).collect()
    }
    fn set(&mut self, i: InstId, values: &[ConstId]) {
        for (v, &c) in self.body.insts[i].results.iter().zip(values) {
            self.known.insert(v, c);
        }
    }
    /// Gives a region its parameters.
    fn begin(&mut self, r: RegionId, values: &[ConstId]) {
        for (v, &c) in self.body.regions[r].params.iter().zip(values) {
            self.known.insert(v, c);
        }
    }
    /// Makes a variable with this address.
    fn declare(&mut self, address: ValueId, content: Content) {
        let (root, way) = (Val::value(address), List::new());
        self.places.insert(address, Place { root, way });
        self.variables.insert(address, content);
    }
    fn place(&self, t: &Tables, address: Val) -> Option<Place> {
        let own = address.as_value().and_then(|v| self.places.get(&v));
        own.cloned().or_else(|| {
            let c = self.get(address)?;
            let (root, way) = (Val::constant(c), List::new());
            matches!(t.consts.get(c), Const::Global(_)).then_some(Place { root, way })
        })
    }
    /// What is at a place in a variable of the function.
    fn content(&mut self, t: &mut Tables, at: &Place, steps: &mut u32) -> Option<&mut Content> {
        let variable = self.variables.get_mut(&at.root.as_value()?)?;
        variable.at(t, &at.way, steps)
    }
    /// Notes what an instruction does to a variable. Gives `false` for one that has nothing to do with them, and nothing when it cannot be followed.
    fn uses_variable(&mut self, t: &mut Tables, i: InstId, steps: &mut u32) -> Option<bool> {
        let inst = self.body.insts[i];
        let result = inst.results.first();
        if inst.op == Op::Var {
            let v = result?;
            let Type::Ptr { to, .. } = t.types.get(self.body.values[v]) else {
                return None;
            };
            let nothing = t.consts.add(Const::Undef(to));
            self.declare(v, Content::Whole(nothing));
            return Some(true);
        }
        let args = List::from(self.body.args(i));
        let Some(mut place) = args.first().and_then(|&a| self.place(t, a)) else {
            return Some(false);
        };
        match inst.op {
            Op::FieldPtr => {
                place.way.push(inst.data);
                self.places.insert(result?, place);
            }
            Op::ElemPtr => {
                place.way.push(number(t, self.get(args[1])?)?);
                self.places.insert(result?, place);
            }
            Op::Store => {
                let new = Content::Whole(self.get(args[1])?);
                *self.content(t, &place, steps)? = new;
            }
            Op::StoreSwizzle => {
                let new = self.get(args[1])?;
                let vector = self.content(t, &place, steps)?;
                for (n, to) in (0..).zip(Swizzle(inst.data).iter()) {
                    // A single component is a number and not a vector.
                    let new = fold::part(t, new, n).unwrap_or(new);
                    *vector.at(t, &[to], steps)? = Content::Whole(new);
                }
            }
            Op::Load if place.root.as_value().is_some() => {
                let ty = self.body.values[result?];
                let c = self.content(t, &place, steps)?.constant(t, ty, steps)?;
                self.known.insert(result?, c);
            }
            _ => return Some(false),
        }
        Some(true)
    }
}

/// The value of an integer or a truth value.
fn number(t: &Tables, c: ConstId) -> Option<u32> {
    let n = fold::numbers(t, c)?;
    u32::try_from(*n.bits().first()?).ok()
}

impl Expansion {
    /// The constant that a value of an unfinished function is, whatever calculates it. No branch is followed.
    pub(crate) fn constant_of(
        &mut self,
        w: &mut World,
        b: &Builder<Mono>,
        v: Val,
    ) -> Res<Option<ConstId>> {
        self.follows(w, |s| s.constant_within(b, v, 0))
    }
    /// What a function without parameters returns, if it only calculates.
    pub(crate) fn returned_by(&mut self, w: &mut World, f: FuncId) -> Res<Option<ConstId>> {
        let end = self.follows(w, |s| s.function(f, List::new(), 0))?;
        Ok(end.and_then(|r| r.value))
    }
    fn follows<T>(&mut self, w: &mut World, find: impl FnOnce(&mut Follower) -> T) -> T {
        let x = self;
        let mut s = Follower { x, w, steps: 0 };
        let found = find(&mut s);
        s.w.meter.work(s.steps as usize);
        found
    }
}

/// The search for one constant.
struct Follower<'a> {
    x: &'a mut Expansion,
    w: &'a mut World,
    steps: u32,
}

impl Follower<'_> {
    fn constant_within(&mut self, b: &Builder<Mono>, v: Val, depth: u32) -> Res<Option<ConstId>> {
        let value = match v.operand() {
            Operand::Const(c) => return Ok(Some(c)),
            Operand::Value(v) => v,
        };
        let Some(i) = b.def(v) else {
            return Ok(None);
        };
        let inst = b.body().insts[i];
        if count(&mut self.steps).is_none() || depth > MAX_CHAIN || !inst.regions.is_empty() {
            return Ok(None);
        }
        let mut args = List::new();
        for &a in b.body().args(i) {
            match self.constant_within(b, a, depth + 1)? {
                Some(c) => args.push(c),
                None => return Ok(None),
            }
        }
        if inst.op == Op::Call {
            let args = args.into_iter().map(Given::Value).collect();
            let end = self.function(FuncId(inst.data), args, 0)?;
            return Ok(end.and_then(|r| r.value));
        }
        self.result_of(inst, &args, b.body().values[value], 0)
    }
    /// What an instruction gives for these operands, if it only calculates.
    fn result_of(
        &mut self,
        inst: Inst,
        args: &[ConstId],
        ty: TypeId,
        depth: u32,
    ) -> Res<Option<ConstId>> {
        if inst.op == Op::Load {
            return self.stored(args[0], depth);
        }
        let (mut t, _) = split(&mut self.x.module);
        Ok(fold::calculation(&mut t, inst.op, inst.data, args, ty))
    }
    /// The value of a variable that never changes.
    fn stored(&mut self, address: ConstId, depth: u32) -> Res<Option<ConstId>> {
        let m = &mut self.x.module;
        let Const::Global(g) = *m.consts.get(address) else {
            return Ok(None);
        };
        Ok(match m.globals[g].kind {
            GlobalKind::Specialization(_) => Some(m.consts.add(Const::Calc {
                op: Op::Load,
                ty: m.globals[g].ty,
                args: List::from([address]),
            })),
            GlobalKind::Const => m.globals[g].init,
            GlobalKind::Static => {
                let start = self.x.starts.iter().find(|s| s.global == g).copied();
                let Some(s) = start.filter(|s| self.w.is_constant(s.sym)) else {
                    return Ok(None);
                };
                let f = match s.func {
                    Some(f) => f,
                    None => self.x.init_function(self.w, s.sym, s.args)?,
                };
                let end = self.function(f, List::new(), depth)?;
                end.and_then(|r| r.value)
            }
            _ => None,
        })
    }
    /// What a function gives for these arguments.
    fn function(&mut self, f: FuncId, args: List<Given>, depth: u32) -> Res<Option<Returned>> {
        self.x.complete(self.w, f)?;
        // Without its fields, nobody can say what the parts of a struct are. Whoever is looking them up right now goes first.
        if self.x.waiting_structs() == 0 {
            self.x.finish_structs(self.w)?;
        }
        let body = self.x.module.funcs[f].body.clone();
        let (root, params) = (body.root, body.params());
        let mut frame = Frame {
            body,
            known: Map::new(),
            places: Map::new(),
            variables: Map::new(),
            depth,
        };
        for (v, given) in params.iter().zip(args) {
            match given {
                Given::Value(c) => _ = frame.known.insert(v, c),
                Given::Variable(content) => frame.declare(v, content),
            }
        }
        let Some(End::Return(value)) = self.region(&mut frame, root)? else {
            return Ok(None);
        };
        let given = params.iter().filter_map(|v| frame.variables.get(&v));
        Ok(Some(Returned {
            value,
            variables: given.cloned().collect(),
        }))
    }
    /// Follows a region to its end.
    fn region(&mut self, frame: &mut Frame, r: RegionId) -> Res<Option<End>> {
        if frame.depth >= MAX_DEPTH {
            return Ok(None);
        }
        frame.depth += 1;
        for i in List::from(frame.body.insts_of(r)) {
            if count(&mut self.steps).is_none() {
                return Ok(None);
            }
            if let Err(end) = self.step(frame, i)? {
                frame.depth -= 1;
                return Ok(end);
            }
        }
        Ok(None)
    }
    fn step(&mut self, frame: &mut Frame, i: InstId) -> Res<After<()>> {
        let (mut t, _) = split(&mut self.x.module);
        match frame.uses_variable(&mut t, i, &mut self.steps) {
            Some(true) => return Ok(Ok(())),
            Some(false) => {}
            None => return Ok(Err(None)),
        }
        let inst = frame.body.insts[i];
        let first = frame.body.args(i).first();
        let place = first.and_then(|&a| frame.place(&t, a));
        let values = match (inst.op, place) {
            (Op::Call, _) => self.call(frame, i)?.ok_or(None),
            (Op::Load, Some(place)) => {
                let part = self.part_of_global(&place, frame.depth)?;
                part.map(|c| list![c]).ok_or(None)
            }
            _ => match frame.args(i) {
                Some(args) => self.results(frame, i, args)?,
                None => Err(None),
            },
        };
        Ok(values.map(|all| frame.set(i, &all)))
    }
    /// The results of an instruction whose operands are known.
    fn results(
        &mut self,
        frame: &mut Frame,
        i: InstId,
        args: List<ConstId>,
    ) -> Res<After<List<ConstId>>> {
        let inst = frame.body.insts[i];
        Ok(match inst.op {
            Op::Return => Err(Some(End::Return(args.first().copied()))),
            Op::Break | Op::Continue | Op::Next => {
                Err(Some(End::Jump(inst.op, InstId(inst.data), args)))
            }
            Op::Fallthrough => Err(Some(End::Fallthrough)),
            Op::Block => self.one_of(frame, i, 0)?,
            Op::If => {
                let (t, _) = split(&mut self.x.module);
                match number(&t, args[0]) {
                    Some(n) => self.one_of(frame, i, (n == 0) as usize)?,
                    None => self.both(frame, i, args[0])?.ok_or(None),
                }
            }
            Op::Switch => self.cases(frame, i, args[0])?,
            Op::Loop => self.repeat(frame, i, args)?,
            _ => {
                let Some(v) = inst.results.first() else {
                    return Ok(Err(None));
                };
                let ty = frame.body.values[v];
                let result = self.result_of(inst, &args, ty, frame.depth)?;
                result.map(|c| list![c]).ok_or(None)
            }
        })
    }
    /// The results of an instruction that runs only this one of its regions.
    fn one_of(&mut self, frame: &mut Frame, i: InstId, k: usize) -> Res<After<List<ConstId>>> {
        let r = frame.body.insts[i].regions.at(k);
        Ok(match self.region(frame, r)? {
            Some(End::Jump(Op::Break, to, values)) if to == i => Ok(values),
            end => Err(end),
        })
    }
    /// Follows a call, and writes back what it does to the variables of the caller.
    fn call(&mut self, frame: &mut Frame, i: InstId) -> Res<Option<List<ConstId>>> {
        let mut given = List::new();
        let mut lent: List<Place> = List::new();
        for &a in &List::from(frame.body.args(i)) {
            let (mut t, _) = split(&mut self.x.module);
            let place = frame.place(&t, a).filter(|p| p.root.as_value().is_some());
            let Some(place) = place else {
                match frame.get(a) {
                    Some(c) => given.push(Given::Value(c)),
                    None => return Ok(None),
                }
                continue;
            };
            // Under two names, the function would see through one what it does through the other.
            if lent.iter().any(|p| p.root == place.root) {
                return Ok(None);
            }
            let content = frame.content(&mut t, &place, &mut self.steps);
            let Some(content) = content.and_then(|c| c.copy(&mut self.steps)) else {
                return Ok(None);
            };
            given.push(Given::Variable(content));
            lent.push(place);
        }
        let f = FuncId(frame.body.insts[i].data);
        let Some(end) = self.function(f, given, frame.depth)? else {
            return Ok(None);
        };
        let (mut t, _) = split(&mut self.x.module);
        for (place, new) in lent.iter().zip(end.variables) {
            match frame.content(&mut t, place, &mut self.steps) {
                Some(content) => *content = new,
                None => return Ok(None),
            }
        }
        Ok(Some(end.value.into_iter().collect()))
    }
    /// A part of a variable that never changes.
    fn part_of_global(&mut self, place: &Place, depth: u32) -> Res<Option<ConstId>> {
        let Some(address) = place.root.as_const() else {
            return Ok(None);
        };
        let mut found = self.stored(address, depth)?;
        let (mut t, _) = split(&mut self.x.module);
        for &k in &place.way {
            found = found.and_then(|c| fold::part(&mut t, c, k));
        }
        Ok(found)
    }
    /// Follows both sides of a branch whose condition the host decides. Nothing here has an effect outside of the function.
    fn both(&mut self, frame: &mut Frame, i: InstId, cond: ConstId) -> Res<Option<List<ConstId>>> {
        let mut before = Map::new();
        for (&v, content) in frame.variables.iter() {
            match content.copy(&mut self.steps) {
                Some(c) => _ = before.insert(v, c),
                None => return Ok(None),
            }
        }
        let Ok(yes) = self.one_of(frame, i, 0)? else {
            return Ok(None);
        };
        let after = core::mem::replace(&mut frame.variables, before);
        let Ok(no) = self.one_of(frame, i, 1)? else {
            return Ok(None);
        };
        // A variable that the two sides leave with different values would have to be a calculation itself.
        let is_same = |(v, c): (&ValueId, &Content)| after.get(v).is_none_or(|a| a == c);
        if !frame.variables.iter().all(is_same) {
            return Ok(None);
        }
        let results = frame.body.insts[i].results;
        let mut values = List::new();
        for ((v, yes), no) in results.iter().zip(yes).zip(no) {
            let ty = frame.body.values[v];
            let (mut t, _) = split(&mut self.x.module);
            match fold::calculation(&mut t, Op::Select, 0, &[cond, yes, no], ty) {
                Some(c) => values.push(c),
                None => return Ok(None),
            }
        }
        Ok(Some(values))
    }
    /// The results of a `switch`.
    fn cases(&mut self, frame: &mut Frame, i: InstId, value: ConstId) -> Res<After<List<ConstId>>> {
        let (t, _) = split(&mut self.x.module);
        let bits = |c: ConstId| Some(*fold::numbers(&t, c)?.bits().first()?);
        let Some(value) = bits(value) else {
            return Ok(Err(None));
        };
        let cases = frame.body.cases_of(i);
        let has_value = |k: &Case| {
            let mut values = frame.body.args.slice(k.values).iter();
            values.any(|&a| frame.get(a).and_then(bits) == Some(value))
        };
        let hit = cases.iter().position(has_value);
        let Some(first) = hit.or_else(|| cases.iter().position(|k| k.default)) else {
            return Ok(Err(None));
        };
        for k in first..cases.len() {
            match self.one_of(frame, i, k)? {
                Err(Some(End::Fallthrough)) => {}
                end => return Ok(end),
            }
        }
        Ok(Err(None))
    }
    /// The results of a loop.
    fn repeat(
        &mut self,
        frame: &mut Frame,
        i: InstId,
        mut values: List<ConstId>,
    ) -> Res<After<List<ConstId>>> {
        let regions = frame.body.insts[i].regions;
        // The body and the part before the next round take turns, and each of them takes at least one step.
        let mut turn = 0;
        loop {
            let r = regions.at(turn);
            frame.begin(r, &values);
            values = match self.region(frame, r)? {
                Some(End::Jump(Op::Break, to, new)) if to == i => return Ok(Ok(new)),
                Some(End::Jump(Op::Continue | Op::Next, to, new)) if to == i => new,
                end => return Ok(Err(end)),
            };
            turn = 1 - turn;
        }
    }
}
