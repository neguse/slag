//! What differs between the threads of a shader, or between the rounds of a loop.
//!
//! A value differs when it comes from something that the hardware gives each thread.
//! Whatever is only possible counts as the same for all, such as what a thread finds in memory at a place where the others look, too.
//! So a compiler that looks for the same finds at least what is found here.
//! Only [`Between::Doubtful`] turns this around.

use crate::facts::Tables;
use crate::resources::writes;
use slag_base::{Id, List, Range, Table};
use slag_ir::*;

/// How often a function is looked at. Numbers that a loop hands on from round to round need another look, and what is not found by then counts as the same for all.
const LOOKS: usize = 8;

/// How often the functions are looked at. What one gives counts for its callers only the next time.
const ROUNDS: usize = 4;

/// Which components of a vector differ. Every other value has one bit, which is set when all of its parts differ.
pub type Parts = u8;

/// How the constructs of a function contain each other, and where its jumps lead.
pub struct Nest {
    /// All instructions as they are written.
    pub walk: List<InstId>,
    /// The place of each instruction in this list, counted from one, and that of the last one in it.
    first: Table<InstId, u32>,
    last: Table<InstId, u32>,
    pub parent: Table<InstId, Option<InstId>>,
    /// The jumps that name each construct.
    pub jumps: Table<InstId, List<InstId>>,
    pub returns: List<InstId>,
    /// Twice the place of the instruction that gives each value, and one more for what only its regions see.
    made: Table<ValueId, u32>,
}

impl Nest {
    pub fn new(b: &Body<Mono>) -> Nest {
        let mut n = Nest {
            walk: b.walk(),
            first: filled(b.insts.len(), 0),
            last: filled(b.insts.len(), 0),
            parent: filled(b.insts.len(), None),
            jumps: filled(b.insts.len(), List::new()),
            returns: List::new(),
            made: filled(b.values.len(), 0),
        };
        for (k, &id) in n.walk.iter().enumerate() {
            let (place, i) = (k as u32 + 1, &b.insts[id]);
            (n.first[id], n.last[id]) = (place, place);
            for v in i.results.iter() {
                n.made[v] = 2 * place;
            }
            for r in i.regions.iter() {
                for v in b.regions[r].params.iter() {
                    n.made[v] = 2 * place + 1;
                }
                for &inner in b.insts_of(r) {
                    n.parent[inner] = Some(id);
                }
            }
            match i.op {
                Op::Break | Op::Continue | Op::Next => n.jumps[InstId(i.data)].push(id),
                Op::Return => n.returns.push(id),
                _ => {}
            }
        }
        for &id in n.walk.iter().rev() {
            if let Some(p) = n.parent[id] {
                n.last[p] = n.last[p].max(n.last[id]);
            }
        }
        n
    }
    /// The constructs around an instruction, and the innermost first.
    pub fn around(&self, id: InstId) -> impl Iterator<Item = InstId> + '_ {
        core::iter::successors(self.parent[id], |&id| self.parent[id])
    }
    /// Whether an instruction starts before another one as they are written.
    pub fn is_before(&self, id: InstId, other: InstId) -> bool {
        self.first[id] < self.first[other]
    }
    /// Which region of a construct an instruction in it belongs to.
    pub fn region(&self, b: &Body<Mono>, id: InstId, inner: InstId) -> usize {
        let starts = b.insts[id].regions.iter().skip(1);
        let mut starts = starts.filter_map(|r| b.insts_of(r).first());
        let place = self.first[inner];
        let after = starts.position(|&next| place < self.first[next]);
        after.unwrap_or(b.insts[id].regions.len() - 1)
    }
    /// The instructions in a construct.
    pub fn within(&self, id: InstId) -> &[InstId] {
        &self.walk[self.first[id] as usize..self.last[id] as usize]
    }
    pub fn contains(&self, id: InstId, inner: InstId) -> bool {
        (self.first[id] + 1..=self.last[id]).contains(&self.first[inner])
    }
    /// Whether an operand is made in a construct, so that it can be another one in each round.
    pub fn makes(&self, id: InstId, v: Val) -> bool {
        let inside = 2 * self.first[id] + 1..=2 * self.last[id] + 1;
        v.as_value().is_some_and(|v| inside.contains(&self.made[v]))
    }
    /// What decides whether a jump out of a construct is taken, or one out of the function if there is no construct.
    pub fn conditions<'a>(
        &'a self,
        b: &'a Body<Mono>,
        jump: InstId,
        from: Option<InstId>,
    ) -> impl Iterator<Item = Val> + 'a {
        let inside = self.around(jump).take_while(move |&id| from != Some(id));
        let decides = |id: &InstId| matches!(b.insts[*id].op, Op::If | Op::Switch);
        inside.filter(decides).map(|id| b.args(id)[0])
    }
    /// The jumps of one kind that name a construct.
    pub fn jumps_of(&self, b: &Body<Mono>, id: InstId, op: Op) -> List<InstId> {
        let all = self.jumps[id].iter().copied();
        all.filter(|&j| b.insts[j].op == op).collect()
    }
}

fn filled<I: Id, T: Clone>(n: usize, with: T) -> Table<I, T> {
    let mut t = Table::new();
    t.resize(n, with);
    t
}

/// Which threads are compared.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Between {
    /// All that one command of the host starts.
    All,
    /// Those of a group.
    Group,
    /// Those of a group, by the rules of WGSL.
    /// There, whatever may differ counts as different, such as what comes from memory that threads can write to.
    /// What a variable of a function holds is not followed, so browsers can know of a few more.
    Doubtful,
}

/// What is known about one function.
pub struct Known {
    pub nest: Nest,
    /// Empty for a function that nothing starts.
    parts: Table<ValueId, Parts>,
}

impl Known {
    pub fn differs(&self, v: Val) -> bool {
        v.as_value().is_some_and(|v| self.parts[v] != 0)
    }
}

/// For which components of its number in the group a thread of some shader is the only one.
type Alone = [bool; 3];

/// The components of which the hardware gives each thread its own. What the program itself hands from stage to stage is different as a whole.
fn each(io: &Io, alone: Alone, between: Between) -> Parts {
    let in_group = between != Between::All;
    // Where a group has one thread these are always zero, and drivers tell the compiler so.
    let many = alone.iter().enumerate();
    let many = many.fold(0, |p, (k, one)| p | Parts::from(!one) << k);
    let differs = match io.system {
        Some(System::GroupThreadId) => return many,
        Some(System::DispatchThreadId) if in_group => return many,
        Some(System::GroupId | System::PrimitiveId) if in_group => false,
        Some(System::GroupIndex | System::WaveLaneIndex) => many != 0,
        Some(System::WaveIndex) => between == Between::Doubtful,
        Some(s) => matches!(
            s,
            System::DispatchThreadId
                | System::GroupId
                | System::VertexId
                | System::VulkanVertexId
                | System::InstanceId
                | System::VulkanInstanceId
                | System::Position
                | System::Barycentrics
                | System::PointCoord
                | System::SampleIndex
                | System::Coverage
                | System::IsFrontFace
                | System::PrimitiveId
                | System::GsInstanceId
                | System::OutputControlPointId
                | System::DomainLocation
        ),
        None => true,
    };
    if differs { Parts::MAX } else { 0 }
}

/// Looks through all functions. `order` has callees first.
pub fn find(
    m: &mut Module<Mono>,
    order: &[FuncId],
    between: Between,
) -> Table<FuncId, Option<Known>> {
    let is_doubtful = between == Between::Doubtful;
    // One shader is enough, because the compiler sees a function together with each shader that runs it.
    let mut alone: Table<FuncId, Alone> = filled(m.funcs.len(), [false; 3]);
    let in_groups = m.entries.iter().filter(|(_, e)| e.stage.has_groups());
    for (_, e) in in_groups.filter(|_| !is_doubtful) {
        for (one, n) in alone[e.func].iter_mut().zip(&e.threads) {
            *one |= matches!(n, Count::Known(1));
        }
    }
    let roots = m.roots();
    let entries: List<FuncId> = m
        .entries
        .iter()
        .flat_map(|(_, e)| [Some(e.func), e.setup.patch])
        .flatten()
        .collect();
    let (t, funcs) = fold::split(m);
    let mut found: Table<FuncId, Option<Known>> = Table::new();
    let mut given: Table<FuncId, Parts> = filled(funcs.len(), 0);
    for f in funcs.ids() {
        let is_used = order.contains(&f);
        found.push(is_used.then(|| Known {
            nest: Nest::new(&funcs[f].body),
            parts: Table::new(),
        }));
    }
    for _ in 0..ROUNDS {
        let before = given.clone();
        let mut taken: Table<FuncId, Option<List<Parts>>> = filled(funcs.len(), None);
        for &f in order.iter().rev() {
            let (func, b) = (&funcs[f], &funcs[f].body);
            let Some(known) = &mut found[f] else { continue };
            let mut s = Spread {
                b,
                t: &t,
                n: &known.nest,
                parts: filled(b.values.len(), 0),
                defs: match between {
                    Between::Doubtful => b.definitions(),
                    _ => Table::new(),
                },
                by: By::Threads {
                    given: &given,
                    is_entry: entries.contains(&f),
                    alone: alone[f],
                    between,
                },
                has_grown: true,
            };
            let is_entry = entries.contains(&f);
            for (k, v) in b.params().iter().enumerate() {
                let own = func.params[k].io.filter(|_| is_entry);
                let own = own.map_or(0, |io| each(&io, alone[f], between));
                let parts = match &taken[f] {
                    // Others may call it with whatever they have.
                    Some(all) if !roots.contains(&f) => all[k],
                    _ => 0,
                };
                s.grow(v, own & s.all(Val::value(v)) | parts);
            }
            s.run();
            for &i in b.order.as_slice() {
                if b.insts[i].op != Op::Call {
                    continue;
                }
                let callee = FuncId(b.insts[i].data);
                for k in 0..3 {
                    alone[callee][k] |= alone[f][k];
                }
                let parts = b.args(i).iter().map(|&a| s.parts(a));
                let to = &mut taken[callee];
                *to = Some(match to {
                    Some(all) if is_doubtful => all.iter().zip(parts).map(|(a, b)| a | b).collect(),
                    Some(all) => all.iter().zip(parts).map(|(a, b)| a & b).collect(),
                    None => parts.collect(),
                });
            }
            let result = s.given(&known.nest.returns);
            known.parts = s.parts;
            given[f] = result;
        }
        if given == before {
            break;
        }
    }
    found
}

/// Finds what changes from round to round of a loop, among the values that are made in it. The others in the table stay as they are.
///
/// `is_new` says which instructions can give something else although their operands are the same.
pub fn find_changing(
    b: &Body<Mono>,
    t: &Tables<'_>,
    n: &Nest,
    l: InstId,
    is_new: &dyn Fn(InstId) -> bool,
    parts: &mut Table<ValueId, Parts>,
) {
    for &id in n.within(l) {
        let of = b.insts[id].regions.iter().map(|r| b.regions[r].params);
        for v in of.chain([b.insts[id].results]).flat_map(|r| r.iter()) {
            parts[v] = 0;
        }
    }
    let [body, step] = [0, 1].map(|k| b.regions[b.insts[l].regions.at(k)].params);
    step.iter().for_each(|v| parts[v] = 0);
    body.iter().for_each(|v| parts[v] = 1);
    let mut s = Spread {
        b,
        t,
        n,
        parts: core::mem::take(parts),
        defs: Table::new(),
        by: By::Rounds { of: l, is_new },
        has_grown: true,
    };
    s.run();
    *parts = s.parts;
}

struct Spread<'a, 't> {
    b: &'a Body<Mono>,
    t: &'a Tables<'t>,
    n: &'a Nest,
    parts: Table<ValueId, Parts>,
    /// What makes each value. Only filled where memory counts.
    defs: Table<ValueId, Option<InstId>>,
    by: By<'a>,
    has_grown: bool,
}

/// Between what values differ.
#[derive(Clone, Copy)]
enum By<'a> {
    Threads {
        /// What the results of all functions are.
        given: &'a Table<FuncId, Parts>,
        /// Whether the parameters come from the hardware and from other stages.
        is_entry: bool,
        alone: Alone,
        between: Between,
    },
    Rounds {
        of: InstId,
        is_new: &'a dyn Fn(InstId) -> bool,
    },
}

/// The bits for a value of which everything differs.
fn all_of(t: Type) -> Parts {
    match t {
        Type::Vector(_, n) => (1 << n) - 1,
        _ => 1,
    }
}

impl Spread<'_, '_> {
    fn ty(&self, v: Val) -> Option<Type> {
        Some(match v.operand() {
            Operand::Value(v) => self.t.types.get(self.b.values[v]),
            Operand::Const(c) => match self.t.consts.get(c) {
                Const::Scalar(s, _) => Type::Scalar(*s),
                Const::Composite(t, _) | Const::Zero(t) | Const::Undef(t) => self.t.types.get(*t),
                Const::Calc { ty, .. } => self.t.types.get(*ty),
                _ => return None,
            },
        })
    }
    /// How many numbers a value has. What is no vector counts as one.
    fn len(&self, v: Val) -> u32 {
        match self.ty(v) {
            Some(Type::Vector(_, n)) => n as u32,
            _ => 1,
        }
    }
    fn all(&self, v: Val) -> Parts {
        self.ty(v).map_or(1, all_of)
    }
    fn parts(&self, v: Val) -> Parts {
        match v.operand() {
            Operand::Value(v) => self.parts[v],
            Operand::Const(c) => match self.t.consts.get(c) {
                // The address does not differ, but what everybody finds there does.
                Const::Global(g) => {
                    let g = &self.t.globals[*g];
                    let is_input = g.kind == GlobalKind::Input;
                    match (self.by, &g.io) {
                        (By::Threads { alone, between, .. }, Some(io)) if is_input => {
                            each(io, alone, between)
                        }
                        _ => 0,
                    }
                }
                _ => 0,
            },
        }
    }
    fn grow(&mut self, v: ValueId, parts: Parts) {
        self.has_grown |= parts & !self.parts[v] != 0;
        self.parts[v] |= parts;
    }

    fn run(&mut self) {
        let n = self.n;
        let (before, all) = match self.by {
            By::Threads { .. } => (0, &n.walk[..]),
            By::Rounds { of, .. } => (n.first[of] as usize, n.within(of)),
        };
        for _ in 0..LOOKS {
            if !self.has_grown {
                break;
            }
            self.has_grown = false;
            let mut open: List<InstId> = List::new();
            for (k, &id) in (before..).zip(all) {
                let i = self.b.insts[id];
                match i.op {
                    Op::Loop => {
                        let to = self.b.regions[i.regions.at(0)].params;
                        self.hand_over(id, to);
                    }
                    Op::Continue => {
                        let of = InstId(i.data);
                        let step = self.b.insts[of].regions.at(1);
                        let from = self.n.jumps_of(self.b, of, Op::Continue);
                        self.join(&from, of, self.b.regions[step].params);
                    }
                    Op::Next => {
                        let body = self.b.insts[InstId(i.data)].regions.at(0);
                        self.hand_over(id, self.b.regions[body].params);
                    }
                    op if op.effect() == Effect::Control => {}
                    _ => {
                        for v in i.results.iter() {
                            let parts = self.made(id, self.t.types.get(self.b.values[v]));
                            self.grow(v, parts);
                        }
                    }
                }
                if i.op.has_regions() {
                    open.push(id);
                }
                while let Some(&last) = open.last()
                    && self.n.last[last] as usize == k + 1
                {
                    open.pop();
                    let from = self.n.jumps_of(self.b, last, Op::Break);
                    self.join(&from, last, self.b.insts[last].results);
                }
            }
        }
    }
    /// Gives the operands of an instruction to the parameters of a region.
    fn hand_over(&mut self, id: InstId, to: Range<ValueId>) {
        for (v, &a) in to.iter().zip(self.b.args(id)) {
            let parts = self.parts(a);
            self.grow(v, parts);
        }
    }
    /// Gives values what one of several jumps brings.
    fn join(&mut self, jumps: &[InstId], of: InstId, to: Range<ValueId>) {
        if to.is_empty() {
            return;
        }
        let is_split = (jumps.iter()).any(|&j| self.is_split(j, Some(of)));
        let leaves = self.b.insts[of].op == Op::Loop && to == self.b.insts[of].results;
        for (k, v) in to.iter().enumerate() {
            let mut from = jumps.iter().map(|&j| self.b.args(j)[k]);
            let mut parts = from.clone().fold(0, |p, a| p | self.parts(a));
            let first = from.clone().next();
            // Threads that leave a loop in different rounds bring what is different in these rounds.
            let differs = |a| Some(a) != first || leaves && self.n.makes(of, a);
            if is_split && from.any(differs) {
                parts = self.all(Val::value(v));
            }
            self.grow(v, parts);
        }
    }
    /// Whether something that decides about a jump differs.
    fn is_split(&self, jump: InstId, from: Option<InstId>) -> bool {
        let mut conditions = self.n.conditions(self.b, jump, from);
        conditions.any(|v| self.parts(v) != 0)
    }
    /// What a function gives.
    fn given(&self, returns: &[InstId]) -> Parts {
        let mut from = (returns.iter()).filter_map(|&r| self.b.args(r).first().copied());
        let Some(first) = from.clone().next() else {
            return 0;
        };
        let parts = from.clone().fold(0, |p, a| p | self.parts(a));
        let is_split = returns.iter().any(|&r| self.is_split(r, None));
        match is_split && from.any(|a| a != first) {
            true => self.all(first),
            false => parts,
        }
    }

    /// What differs of a field that a parameter brings from outside.
    fn each_field(&self, from: Val, field: u32) -> Parts {
        let By::Threads {
            is_entry: true,
            alone,
            between,
            ..
        } = self.by
        else {
            return 0;
        };
        let is_input = |v: &ValueId| self.b.params().contains(*v);
        let (Some(_), Some(Type::Struct(s))) = (from.as_value().filter(is_input), self.ty(from))
        else {
            return 0;
        };
        let io = self.t.structs[s].fields[field as usize].io;
        io.map_or(0, |io| each(&io, alone, between))
    }
    /// Whether an operand is memory that threads can write to while others read.
    fn is_changing(&self, mut v: Val) -> bool {
        let made = |v: Val| v.as_value().and_then(|v| *self.defs.get(v)?);
        while let Some(d) = made(v) {
            let from = self.b.args(d).first().copied();
            match (self.b.insts[d].op, from) {
                (Op::ElemPtr | Op::FieldPtr | Op::BufPtr | Op::BytePtr, Some(from)) => v = from,
                _ => break,
            }
        }
        let space = match (v.as_const().map(|c| self.t.consts.get(c)), self.ty(v)) {
            (Some(Const::Global(g)), _) => self.t.globals[*g].space,
            (_, Some(Type::Ptr { space, .. })) => space,
            (_, ty) => return ty.is_some_and(writes),
        };
        matches!(space, Space::Shared | Space::Storage | Space::Private)
    }

    /// What an instruction gives that is no construct and no jump.
    fn made(&self, id: InstId, ty: Type) -> Parts {
        let (i, args) = (&self.b.insts[id], self.b.args(id));
        let when = |differs: bool| if differs { all_of(ty) } else { 0 };
        let any = |v: Val| self.parts(v) != 0;
        let (given, between) = match self.by {
            By::Threads { given, between, .. } => (given, between),
            // What is only possible counts here.
            By::Rounds { is_new, .. } => {
                return when(is_new(id) || args.iter().any(|&a| any(a)));
            }
        };
        if between == Between::Doubtful {
            return when(match (i.op, args) {
                (Op::Call, _) => given[FuncId(i.data)] != 0,
                // The first is there to give every thread the same.
                (Op::UniformLoad | Op::BufCount | Op::Var | Op::Alloc, _) => false,
                // How large a wave is does not depend on the threads that ask.
                (Op::Wave, _) => Wave::from_bits(i.data) != Wave::LaneCount,
                (Op::Field, &[from]) => any(from) || self.each_field(from, i.data) != 0,
                (op, _) if op.effect() == Effect::Writes => true,
                (op, &[from, ..]) if op.effect() == Effect::Reads && self.is_changing(from) => true,
                _ => args.iter().any(|&a| any(a)),
            });
        }
        let whole = |v: Val| self.parts(v) == self.all(v);
        // The component that a constant names.
        let one = |v: Val| match v.operand() {
            Operand::Const(c) => match self.t.consts.get(c) {
                Const::Scalar(_, n) => Some(*n as u32 & 3),
                _ => None,
            },
            _ => None,
        };
        let is_vector = |t: Option<Type>| matches!(t, Some(Type::Vector(..)));
        let is_global = |v: Val| {
            let c = v.as_const().map(|c| self.t.consts.get(c));
            matches!(c, Some(Const::Global(_)))
        };
        match (i.op, args) {
            // These bits are the components of what stands there.
            (Op::Load, &[from]) if is_global(from) => self.parts(from) & all_of(ty),
            (Op::ElemPtr, &[from, index]) if is_global(from) && one(index).is_some() => {
                self.parts(from) >> one(index).unwrap_or(0) & 1
            }
            (Op::Make, _) if is_vector(Some(ty)) => {
                let mut out = (0, 0);
                for &a in args {
                    out = (out.0 | self.parts(a) << out.1, out.1 + self.len(a));
                }
                out.0
            }
            (Op::Make | Op::Splat | Op::WithField, _) => when(args.iter().all(|&a| whole(a))),
            (Op::Swizzle, &[from]) => {
                let from = self.parts(from);
                let bits = Swizzle(i.data).iter().map(|c| from >> c & 1);
                bits.enumerate().fold(0, |p, (k, bit)| p | bit << k)
            }
            (Op::WithSwizzle, &[to, from]) => {
                let (to, from) = (self.parts(to), self.parts(from));
                let bits = Swizzle(i.data).iter().enumerate();
                bits.fold(to, |p, (k, c)| p & !(1 << c) | (from >> k & 1) << c)
            }
            (Op::Elem, &[from, index]) => match one(index).filter(|_| is_vector(self.ty(from))) {
                Some(k) => self.parts(from) >> k & 1,
                None => when(any(index) || whole(from)),
            },
            (Op::WithElem, &[to, index, from]) => {
                match one(index).filter(|_| is_vector(Some(ty))) {
                    Some(k) => self.parts(to) & !(1 << k) | self.parts(from) << k,
                    None => when(whole(to) && whole(from)),
                }
            }
            (Op::Field, &[from]) if !whole(from) => self.each_field(from, i.data) & all_of(ty),
            (Op::Field, _) => all_of(ty),
            (Op::Select, &[c, yes, no]) => {
                let c = if self.len(c) == 1 {
                    when(any(c))
                } else {
                    self.parts(c)
                };
                c | self.parts(yes) | self.parts(no)
            }
            (Op::Call, _) => given[FuncId(i.data)],
            // Neighbours can get the same from these.
            (Op::Wave, _) => 0,
            (op, _) if op.effect() == Effect::Writes => 0,
            _ => args.iter().fold(0, |p, &a| {
                p | match self.len(a) as u8 {
                    n if matches!(ty, Type::Vector(_, m) if m == n) => self.parts(a),
                    _ => when(any(a)),
                }
            }),
        }
    }
}
