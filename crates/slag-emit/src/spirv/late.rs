//! Values that are used after the memory that they come from may have changed.
//!
//! A module says where each load happens.
//! SPIRV-Cross, with which Apple's devices run shaders for Vulkan, reads the memory where the value is used instead.
//! It moves a load back in front of what changes the memory, but it does not see every change.
//! It forgets the memory behind addresses and the texels of images altogether, and `static` and `groupshared` variables when a call, a barrier or an atomic instruction changes them.
//! In a loop, it forgets all kinds of memory that the loop itself changes for its next round.
//! A shader would read the newer value there without a word, so such a value gets a copy at its place.
//!
//! The analysis goes through the code of a function once, in the order in which it is written.
//! It may take a value for a late one that is none, which costs one instruction. The other way round, the shader would be wrong.

use slag_base::*;
use slag_ir::*;

/// Kinds of memory, as bits. A change of one kind leaves the others as they are.
type Kinds = u8;

/// Variables of one thread that lie outside of functions.
const OWN: Kinds = 1;
/// `groupshared` memory.
const SHARED: Kinds = 2;
/// Memory behind an address. A buffer that is bound may be the same memory.
const DEVICE: Kinds = 4;
/// Texels of images that a shader may write.
const TEXELS: Kinds = 8;
/// What a ray query has found so far.
const QUERY: Kinds = 16;
/// Whether the pixel only helps its neighbours.
const HELPER: Kinds = 32;
/// Buffers that are bound.
const BOUND: Kinds = 64;
/// Variables of functions.
const LOCAL: Kinds = 128;
/// What other threads can change.
const OUTSIDE: Kinds = SHARED | DEVICE | TEXELS | BOUND;
const ALL: Kinds = !0;

/// What a function does to memory, with everything that it calls.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Touch {
    reads: Kinds,
    changes: Kinds,
    /// SPIRV-Cross sees that the function does more than computing its result, and writes a call of it where it stands.
    is_seen: bool,
    /// The function does more, but SPIRV-Cross does not see this. A call of it whose result nobody uses would vanish.
    is_overlooked: bool,
}

impl Touch {
    /// Adds what another function does. Says whether that was new.
    pub fn add(&mut self, other: Touch) -> bool {
        let before = *self;
        self.reads |= other.reads;
        self.changes |= other.changes;
        self.is_seen |= other.is_seen;
        self.is_overlooked |= other.is_overlooked;
        *self != before
    }
    /// What the instructions of a function do, without the functions that it calls.
    pub fn of(m: &Module<Target>, b: &Body<Target>) -> Touch {
        let mut all = Touch::default();
        for &i in b.order.as_slice() {
            if !b.insts[i].op.names_function() {
                all.add(Touch::of_inst(m, b, i));
            }
        }
        all
    }
    /// What an instruction does that calls no function.
    fn of_inst(m: &Module<Target>, b: &Body<Target>, id: InstId) -> Touch {
        let i = &b.insts[id];
        let first = b.args(id).first().and_then(|&a| type_of(m, b, a));
        let space = match first {
            Some(Type::Ptr { space, .. }) => Some(space),
            _ => None,
        };
        let (reads, changes) = match i.op {
            Op::Load => match space {
                // Nothing changes constants and inputs.
                Some(Space::Uniform | Space::Push | Space::Input | Space::Handle) | None => (0, 0),
                Some(space) => (kind_of(space), 0),
            },
            Op::Store | Op::StoreSwizzle => match space.map(kind_of) {
                Some(DEVICE | BOUND) => (0, DEVICE | BOUND),
                Some(kind) => (0, kind),
                None => (0, 0),
            },
            Op::ByteLoad => (BOUND, 0),
            Op::ByteStore => (0, DEVICE | BOUND),
            Op::TexLoad => match first {
                Some(Type::Texture(t)) if t.access.writes() => (TEXELS, 0),
                _ => (0, 0),
            },
            Op::TexStore => (0, TEXELS),
            // Others may wait for an atomic instruction, so it can stand between what they do and what this thread does.
            Op::Atomic
            | Op::TexAtomic
            | Op::BufAppend
            | Op::BufConsume
            | Op::BufCount
            | Op::Barrier
            | Op::MemoryBarrier
            | Op::Interlock => (0, OUTSIDE),
            Op::CoopLoad | Op::CoopMul | Op::CoopMatLoad | Op::TensorLoad | Op::TensorDecode => {
                (SHARED | DEVICE | BOUND, 0)
            }
            Op::CoopStore | Op::CoopOuter | Op::CoopSum | Op::CoopMatStore | Op::TensorStore => {
                (0, SHARED | DEVICE | BOUND)
            }
            Op::RayQueryGet => (QUERY, 0),
            Op::RayQuery => (0, QUERY),
            Op::IsHelper => (HELPER, 0),
            Op::Discard => (0, HELPER),
            // Other shaders run in between, and answer in variables.
            Op::TraceRay
            | Op::CallShader
            | Op::ReportHit
            | Op::EndHit
            | Op::HitObject
            | Op::ReorderThread => (0, OWN | OUTSIDE),
            Op::HitObjectGet | Op::RayGet => (OWN, 0),
            // Nobody knows what stands there.
            Op::Asm => (ALL, ALL),
            _ => (0, 0),
        };
        let is_atomic = matches!(i.op, Op::Atomic | Op::TexAtomic);
        let has_floats = i.results.first().map(|v| m.ty(b.values[v]).scalar());
        let is_overlooked = is_atomic && has_floats.flatten().is_some_and(Scalar::is_float);
        Touch {
            reads,
            changes,
            is_seen: changes & !LOCAL != 0
                && !is_overlooked
                && !matches!(i.op, Op::Asm | Op::Interlock),
            is_overlooked,
        }
    }
}

fn kind_of(space: Space) -> Kinds {
    match space {
        Space::Local => LOCAL,
        Space::Shared | Space::Payload => SHARED,
        Space::Storage => BOUND,
        Space::Device => DEVICE,
        _ => OWN,
    }
}

/// Whether an operand is a variable of the function, and not what it holds.
fn is_variable(m: &Module<Target>, b: &Body<Target>, a: Val) -> bool {
    matches!(type_of(m, b, a), Some(Type::Ptr { space, .. }) if space == Space::Local)
}

/// The type of an operand that leads to memory.
fn type_of(m: &Module<Target>, b: &Body<Target>, a: Val) -> Option<Type> {
    match a.as_value() {
        Some(v) => Some(m.ty(b.values[v])),
        None => match m.consts.get(a.as_const()?) {
            &Const::Global(g) => Some(Type::Ptr {
                to: m.globals[g].ty,
                space: m.globals[g].space,
            }),
            // An address that leads nowhere.
            &Const::Zero(t) | &Const::Undef(t) => Some(m.ty(t)),
            _ => None,
        },
    }
}

/// What a value still depends on.
#[derive(Clone, Copy, Default)]
struct Open {
    kinds: Kinds,
    /// How many changes the code had made where the value was computed.
    since: u32,
}

struct Search<'a> {
    m: &'a Module<Target>,
    b: &'a Body<Target>,
    /// The number of changes so far.
    now: u32,
    /// When each kind of memory changed last, in the order of the bits.
    last: [u32; 8],
    open: Table<ValueId, Open>,
    /// What a value is only another name for: the result of a construct that has it on all ways, or a part of an address.
    same: Map<ValueId, List<ValueId>>,
    late: Set<ValueId>,
}

/// Finds the values of a function that need a copy at their place. `touch` says what a call does.
pub fn find(m: &Module<Target>, b: &Body<Target>, touch: impl Fn(FuncId) -> Touch) -> Set<ValueId> {
    let of = |id: InstId| {
        let i = &b.insts[id];
        let mut does = Touch::of_inst(m, b, id);
        if i.op.names_function() {
            let mut inside = touch(FuncId(i.data));
            // The function has variables of its own. It reaches those of its caller only when it gets one.
            if !b.args(id).iter().any(|&a| is_variable(m, b, a)) {
                inside.reads &= !LOCAL;
                inside.changes &= !LOCAL;
            }
            does.add(inside);
        }
        does
    };
    let mut s = Search {
        m,
        b,
        now: 0,
        last: [0; 8],
        open: Table::new(),
        same: Map::new(),
        late: Set::new(),
    };
    let mut all = Touch::default();
    for &i in b.order.as_slice() {
        all.add(of(i));
    }
    // Most functions end here.
    if all.reads & all.changes == 0 && !all.is_overlooked {
        return s.late;
    }
    let order = b.walk();
    let within = changes_within(b, &order, |i| of(i).changes);
    s.open.resize(b.values.len(), Open::default());
    for &id in &order {
        s.visit(id, of(id), within.get(&id).copied().unwrap_or(0));
    }
    s.late
}

/// The kinds of memory for which SPIRV-Cross itself moves earlier loads in front of an instruction that changes them.
fn seen_changes(op: Op, touch: Touch) -> Kinds {
    match op {
        Op::Store | Op::StoreSwizzle | Op::ByteStore => !DEVICE,
        Op::Call if touch.is_seen => BOUND | LOCAL,
        Op::Call => LOCAL,
        Op::Atomic
        | Op::TexAtomic
        | Op::BufAppend
        | Op::BufConsume
        | Op::BufCount
        | Op::Barrier
        | Op::MemoryBarrier => BOUND,
        _ => 0,
    }
}

/// What each loop changes.
fn changes_within(
    b: &Body<Target>,
    order: &List<InstId>,
    changes: impl Fn(InstId) -> Kinds,
) -> Map<InstId, Kinds> {
    let mut parents: Map<InstId, InstId> = Map::new();
    let mut sums: Map<InstId, Kinds> = Map::new();
    for &id in order {
        for r in b.insts[id].regions.iter() {
            for &inner in b.insts_of(r) {
                parents.insert(inner, id);
            }
        }
    }
    // What is inside of an instruction comes behind it.
    for &id in order.iter().rev() {
        let sum = sums.get(&id).copied().unwrap_or(0) | changes(id);
        if let Some(&p) = parents.get(&id)
            && sum != 0
        {
            *sums.get_or_insert_with(p, || 0) |= sum;
        }
    }
    sums
}

impl Search<'_> {
    fn visit(&mut self, id: InstId, touch: Touch, within: Kinds) {
        let (m, b) = (self.m, self.b);
        let i = &b.insts[id];
        // What a debugger shows must not change the code.
        if matches!(i.op, Op::Tell | Op::Shown) {
            return;
        }
        let args = b.args(id);
        for v in args.iter().filter_map(|a| a.as_value()) {
            self.note_use(v);
        }
        match i.op {
            Op::Loop => {
                // The next round comes after the changes of this one.
                self.change(within);
                return;
            }
            Op::Break => return self.give(b.insts[InstId(i.data)].results, args),
            Op::Continue => {
                let step = b.insts[InstId(i.data)].regions.at(1);
                return self.give(b.regions[step].params, args);
            }
            Op::Block | Op::If | Op::Switch => return,
            _ => {}
        }
        self.change(touch.changes & !seen_changes(i.op, touch));
        let is_there = match i.op {
            Op::Atomic | Op::TexAtomic => true,
            Op::Call if touch.is_seen => true,
            // Such a call could vanish.
            Op::Call if touch.is_overlooked => {
                for v in i.results.iter() {
                    self.late.insert(v);
                }
                true
            }
            _ => false,
        };
        // The converter has written the result already.
        if is_there {
            return;
        }
        let from = args.iter().filter_map(|a| a.as_value());
        let kinds = from
            .clone()
            .fold(touch.reads, |k, v| k | self.open[v].kinds);
        if kinds == 0 {
            return;
        }
        for v in i.results.iter() {
            self.open[v] = Open {
                kinds,
                since: self.now,
            };
            // What only leads to memory is made anew at each use.
            let t = m.ty(b.values[v]);
            if touch.reads == 0 && (matches!(t, Type::Ptr { .. }) || t.is_resource()) {
                self.same.insert(v, from.clone().collect());
            }
        }
    }
    fn change(&mut self, kinds: Kinds) {
        if kinds != 0 {
            self.now += 1;
            for (k, last) in self.last.iter_mut().enumerate() {
                if kinds & 1 << k != 0 {
                    *last = self.now;
                }
            }
        }
    }
    /// Whether some of this memory has changed since then.
    fn has_changed(&self, o: Open) -> bool {
        let mut last = self.last.iter().enumerate();
        last.any(|(k, &at)| o.kinds & 1 << k != 0 && at > o.since)
    }
    /// Notes that the code here needs a value.
    fn note_use(&mut self, v: ValueId) {
        let mut open = List::from([v]);
        while let Some(v) = open.pop() {
            if !self.has_changed(self.open[v]) {
                continue;
            }
            self.open[v].kinds = 0;
            match self.same.get(&v) {
                Some(from) => open.extend_from_slice(from),
                None => _ = self.late.insert(v),
            }
        }
    }
    /// Notes what a jump gives to the values behind it. Where the ways bring different ones, the converter has a variable.
    fn give(&mut self, to: Range<ValueId>, args: &[Val]) {
        for (v, a) in to.iter().zip(args) {
            let from = a.as_value();
            let is_first = !self.same.contains_key(&v);
            let before = self.same.get_or_insert_with(v, List::new);
            if is_first {
                before.extend(from);
                self.open[v] = from.map_or(Open::default(), |f| self.open[f]);
            } else if before.first().copied() != from {
                before.clear();
                self.open[v] = Open::default();
            }
        }
    }
}
