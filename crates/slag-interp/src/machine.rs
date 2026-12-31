//! Control flow: which threads run which instruction.
//!
//! The threads of a [`Strand`] go through a function together. Where they part, the regions run one after the other, each with the threads that take it.
//! All of them are together again when the construct ends, except those that left an outer one.
//! The stack of open constructs is data and not recursion, so deep nesting cannot overflow the stack of the host, and a strand can stop at a barrier and go on later.

use crate::host::Host;
use crate::layout::Leaf;
use crate::memory::{Pointer, Slots, Tag, slot_index};
use crate::program::{FuncInfo, Program, undefined};
use crate::regions::{Bytes, Regions, is_on_stack, on_stack};
use crate::{Event, Fault, Options, Report, internal, limit};
use slag_base::{Diag, List, Loc, Meter, Span, Text};
use slag_ir::*;

/// Calls inside calls. The language has no recursion, so real programs stay far below.
const MAX_CALLS: usize = 1000;

/// What all threads of a dispatch share.
pub struct World<'a, P: Expanded> {
    pub program: &'a Program<'a, P>,
    pub host: &'a mut Host,
    pub options: &'a Options,
    pub meter: &'a mut Meter,
    pub report: Report,
    /// `groupshared` memory of the group that is running.
    pub shared: Slots,
    pub tables: Slots,
    /// Variables whose addresses go elsewhere.
    pub regions: Regions,
    pub group: [u32; 3],
    /// The groups that the host runs in each direction.
    pub groups: [u32; 3],
    /// Threads in a group in each direction. Stages without groups have one row of threads.
    pub threads: [u32; 3],
    /// How the threads form fours, or what to say as soon as a derivative needs them.
    /// The threads run in this order and have their lanes in it, and without fours in the order of their numbers.
    pub fours: Result<Fours, List<Diag>>,
    /// The lanes that the shader asks for in a wave, or zero.
    pub lanes: u32,
    /// How many threads the group has.
    pub size: usize,
    /// First contents of the memory that each thread has for itself, with the specialization constants of the host.
    pub private: List<(u64, bool)>,
    /// Bytes that the strands hold.
    pub used: u64,
    /// Bytes of text so far.
    pub printed: u64,
    /// System values that the host gave. Not empty means that there are no groups.
    pub systems: &'a [(System, List<u64>)],
}

impl<P: Expanded> World<'_, P> {
    pub fn event(&mut self, event: Event, loc: Loc) {
        self.report.add(event, loc);
    }
    /// Whether an instruction compares threads.
    pub fn compares(&self, i: &Inst) -> bool {
        let has_groups = self.systems.is_empty();
        match has_groups {
            true => self.program.division.compares(i),
            false => i.has_slopes(),
        }
    }
    /// Ends the run at an instruction that compares threads when there are no fours.
    pub fn need_fours(&self, i: &Inst) -> Result<(), Fault> {
        let Err(found) = &self.fours else {
            return Ok(());
        };
        // Nobody wrote that the group is divided, so this shows what needs it.
        let place = |s: Span| s.or(i.loc.into());
        Err(Fault::Diag(found.iter().map(|d| d.moved(place)).collect()))
    }
    /// Counts memory before it is taken, because running out of it would end the host.
    pub fn reserve(&mut self, bytes: u64) -> Result<(), Fault> {
        self.used = self.used.saturating_add(bytes);
        if self.used <= self.options.max_memory {
            return Ok(());
        }
        let message = "the shader needs more memory than the host allows";
        Err(limit(slag_base::Span::NONE, message)
            .help("make arrays and thread groups smaller, or raise the limit of the host")
            .into())
    }
}

/// Where a thread goes after it left a region: an instruction and what it does there.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Jump(u32);

impl Jump {
    const RETURN: Jump = Jump(u32::MAX);
    const fn after(i: InstId) -> Jump {
        Jump(i.0 << 2)
    }
    const fn to_step(i: InstId) -> Jump {
        Jump(i.0 << 2 | 1)
    }
    const fn to_body(i: InstId) -> Jump {
        Jump(i.0 << 2 | 2)
    }
    /// The region of the innermost `switch` that is still open. The thread waits for its turn.
    const fn to_case(k: usize) -> Jump {
        Jump((k as u32) << 2 | 3)
    }
}

/// A run in the list of active threads.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Active {
    pub start: usize,
    pub end: usize,
}

impl Active {
    pub fn len(self) -> usize {
        self.end - self.start
    }
}

/// A region that is running, and the instruction that it belongs to.
#[derive(Clone, Copy, Debug)]
struct Open {
    /// `None` for the body of a function.
    inst: Option<InstId>,
    index: usize,
    region: RegionId,
    next: usize,
    /// The threads that started it. Those that have left are still in this list, because the instruction around it has to find them again.
    entered: Active,
    /// Those that are still in it.
    active: Active,
}

/// A call.
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub func: FuncId,
    /// The first slot of its values and of its variables.
    pub regs: usize,
    pub locals: usize,
    /// The first byte of the variables that have an address.
    pub bytes: usize,
    /// Where the result goes.
    pub result: usize,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum State {
    Running,
    /// All threads that still run have reached a barrier.
    Waiting,
    Done,
}

/// Threads that run in step with each other: a whole group, or one wave of it.
pub struct Strand {
    /// The number of threads that there is room for. Slots of values are this wide.
    pub width: usize,
    /// The number of threads that exist, from the first one on.
    pub count: usize,
    /// Which of the stacks in [`Regions`] it has.
    pub number: u32,
    /// The number of the first thread in its group.
    pub first: u32,
    /// Constants, then the values of all open calls. Slot `s` of thread `t` is at `s * width + t`.
    pub regs: List<u64>,
    pub locals: Slots,
    pub lanes: List<u32>,
    jumps: List<Jump>,
    /// Pixels that are only there for derivatives, or were discarded. They write nothing.
    pub helper: List<bool>,
    pub discarded: List<bool>,
    /// What each thread has printed.
    pub printed: List<Text>,
    pub frames: List<Frame>,
    open: List<Open>,
    pub active: Active,
    pub state: State,
    /// Room for the numbers of one load.
    pub held: List<u64>,
    /// Whether a copy that has begun has read something that was written.
    /// Between two copies it is false.
    pub moved: List<bool>,
    /// The slot where the result of the entry point goes.
    pub result: usize,
}

/// The body and the tables of the function that is running.
pub struct Code<'a, P: Expanded> {
    pub body: &'a Body<P>,
    pub info: &'a FuncInfo,
    pub program: &'a Program<'a, P>,
}

impl<P: Expanded> Clone for Code<'_, P> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<P: Expanded> Copy for Code<'_, P> {}

impl<'a, P: Expanded> Code<'a, P> {
    fn new(program: &'a Program<'a, P>, func: FuncId) -> Self {
        Code {
            body: &program.module.funcs[func].body,
            info: &program.funcs[func],
            program,
        }
    }
}

impl Strand {
    /// Makes room for threads and spreads the constants over them.
    pub fn new<P: Expanded>(w: &mut World<P>, width: usize) -> Result<Strand, Fault> {
        let constants = &w.program.const_data;
        w.reserve((constants.len() as u64 * 8 + 64) * width as u64)?;
        let mut regs = List::with_capacity(constants.len() * width);
        for &c in constants {
            regs.extend(core::iter::repeat_n(c, width));
        }
        let number = w.regions.stacks.len() as u32;
        w.regions.stacks.push(Bytes::default());
        for &(slot, at) in &w.program.own_addresses {
            for t in 0..width {
                let own = t as u64 * w.program.own_bytes.len() as u64;
                let [base, offset] = on_stack(number, own + at).words();
                regs[slot * width + t] = base;
                regs[(slot + 1) * width + t] = offset;
            }
        }
        let mut s = Strand {
            width,
            count: 0,
            number,
            first: 0,
            regs,
            locals: Slots::default(),
            lanes: List::new(),
            jumps: List::new(),
            helper: List::new(),
            discarded: List::new(),
            printed: List::new(),
            frames: List::new(),
            open: List::new(),
            active: Active::default(),
            state: State::Done,
            held: List::new(),
            moved: List::new(),
            result: 0,
        };
        s.jumps.resize(width, Jump::RETURN);
        s.moved.resize(width, false);
        Ok(s)
    }

    /// Prepares the threads from `first` on to run a function. `extra` is the number of slots of memory for the parameters of the entry point.
    pub fn start<P: Expanded>(
        &mut self,
        w: &mut World<P>,
        first: u32,
        count: usize,
        func: FuncId,
        extra: u64,
    ) -> Result<(), Fault> {
        let program = w.program;
        (self.first, self.count) = (first, count);
        self.regs.truncate(program.const_data.len() * self.width);
        self.locals.clear();
        self.frames.clear();
        self.open.clear();
        self.lanes.clear();
        for list in [&mut self.helper, &mut self.discarded] {
            list.clear();
            list.resize(self.width, false);
        }
        self.printed.clear();
        self.printed.resize(self.width, Text::new());
        self.lanes.extend(0..count as u32);
        if w.options.order.reversed {
            self.lanes.reverse();
        }
        self.active = Active {
            start: 0,
            end: count,
        };
        self.grow_locals(w, w.private.len() as u64 + extra)?;
        for (s, &(value, defined)) in w.private.iter().enumerate() {
            for t in 0..self.width {
                self.locals.put(s * self.width + t, value, defined);
            }
        }
        w.regions.stacks[self.number as usize].resize(0);
        self.grow_bytes(w, program.own_bytes.len() as u64)?;
        let own = &mut w.regions.stacks[self.number as usize];
        own.resize(0);
        for _ in 0..self.width {
            own.append(&program.own_bytes);
        }
        // The result of the entry point lies between the constants and the first frame.
        self.result = program.const_data.len();
        let result = program.values.slots[program.module.funcs[func].result];
        self.grow_regs(w, result)?;
        self.state = State::Running;
        self.push_frame(w, func, self.result)
    }

    /// The length of a list of slots after it has grown. The memory is counted first.
    fn grown<P: Expanded>(
        &self,
        w: &mut World<P>,
        len: usize,
        had: usize,
        bytes: u64,
        slots: u64,
    ) -> Result<usize, Fault> {
        let more = slots * self.width as u64;
        let len = len as u64 + more;
        w.reserve((len * bytes).saturating_sub(had as u64))?;
        w.meter.work(more as usize);
        Ok(len as usize)
    }

    fn grow_regs<P: Expanded>(&mut self, w: &mut World<P>, slots: u64) -> Result<(), Fault> {
        let len = self.grown(w, self.regs.len(), self.regs.bytes(), 8, slots)?;
        self.regs.resize(len, 0);
        Ok(())
    }

    fn grow_locals<P: Expanded>(&mut self, w: &mut World<P>, slots: u64) -> Result<(), Fault> {
        let len = self.grown(w, self.locals.data.len(), self.locals.bytes(), 9, slots)?;
        self.locals.resize(len);
        Ok(())
    }

    fn grow_bytes<P: Expanded>(&mut self, w: &mut World<P>, bytes: u64) -> Result<(), Fault> {
        if bytes == 0 {
            return Ok(());
        }
        let stack = &w.regions.stacks[self.number as usize];
        let (len, had) = (stack.len(), stack.held());
        let len = self.grown(w, len, had, 2, bytes)?;
        if len as u64 > u32::MAX as u64 {
            return Err(limit(
                slag_base::Span::NONE,
                "the variables of the threads are too large",
            )
            .help("make arrays and thread groups smaller")
            .into());
        }
        w.regions.stacks[self.number as usize].resize(len);
        Ok(())
    }

    fn push_frame<P: Expanded>(
        &mut self,
        w: &mut World<P>,
        func: FuncId,
        result: usize,
    ) -> Result<(), Fault> {
        if self.frames.len() >= MAX_CALLS {
            let span = w.program.module.funcs[func].span;
            return Err(limit(span, "functions call each other too deeply")
                .help("shaders cannot call a function from within itself")
                .into());
        }
        let info = &w.program.funcs[func];
        let frame = Frame {
            func,
            regs: self.regs.len() / self.width,
            locals: self.locals.data.len() / self.width,
            bytes: w.regions.stacks[self.number as usize].len(),
            result,
        };
        self.grow_regs(w, info.reg_slots)?;
        self.grow_locals(w, info.var_slots)?;
        self.grow_bytes(w, info.exposed_bytes)?;
        self.frames.push(frame);
        // The callee gets a list of its own, because threads leave it while the caller still needs them.
        let start = self.lanes.len();
        for i in self.active.start..self.active.end {
            self.lanes.push(self.lanes[i]);
        }
        let end = self.lanes.len();
        self.open.push(Open {
            inst: None,
            index: 0,
            region: w.program.module.funcs[func].body.root,
            next: 0,
            entered: Active { start, end },
            active: Active { start, end },
        });
        Ok(())
    }

    /// The first slot of an operand.
    pub fn slot<P: Expanded>(&self, c: Code<P>, v: Val) -> usize {
        match v.operand::<ConstId>() {
            Operand::Const(k) => c.program.const_slots[k] as usize,
            Operand::Value(v) => self.value_slot(c, v),
        }
    }

    pub fn value_slot<P: Expanded>(&self, c: Code<P>, v: ValueId) -> usize {
        self.frames.last().map_or(0, |f| f.regs) + c.info.regs[v] as usize
    }

    #[inline]
    pub fn get(&self, slot: usize, lane: usize) -> u64 {
        self.regs[slot * self.width + lane]
    }
    #[inline]
    pub fn set(&mut self, slot: usize, lane: usize, value: u64) {
        self.regs[slot * self.width + lane] = value;
    }
    pub fn pointer(&self, slot: usize, lane: usize) -> Pointer {
        Pointer::from_words(self.get(slot, lane), self.get(slot + 1, lane))
    }
    pub fn set_pointer(&mut self, slot: usize, lane: usize, p: Pointer) {
        let [base, offset] = p.words();
        self.set(slot, lane, base);
        self.set(slot + 1, lane, offset);
    }
    /// Copies components for the active threads.
    pub fn copy(&mut self, from: usize, to: usize, slots: usize) {
        for s in 0..slots {
            for i in self.active.start..self.active.end {
                let t = self.lanes[i] as usize;
                self.regs[(to + s) * self.width + t] = self.regs[(from + s) * self.width + t];
            }
        }
    }

    /// Runs until all threads have ended or wait at a barrier.
    pub fn run<P: Expanded>(&mut self, w: &mut World<P>) -> Result<(), Fault> {
        while self.state == State::Running {
            let (Some(open), Some(frame)) = (self.open.last_mut(), self.frames.last()) else {
                self.state = State::Done;
                break;
            };
            let code = Code::new(w.program, frame.func);
            let insts = code.body.insts_of(open.region);
            let Some(&id) = insts.get(open.next) else {
                return Err(internal(slag_base::Span::NONE, "a region has no end").into());
            };
            open.next += 1;
            self.active = open.active;
            w.meter.work(self.active.len());
            w.meter.check().map_err(Fault::Stop)?;
            self.step(w, code, id)?;
        }
        Ok(())
    }

    fn step<P: Expanded>(&mut self, w: &mut World<P>, c: Code<P>, id: InstId) -> Result<(), Fault> {
        let i = &c.body.insts[id];
        let args = c.body.args(id);
        // One instruction can move a value of millions of components, so each component counts as work.
        let slots = i
            .results
            .iter()
            .map(|v| c.program.values.slots[c.body.values[v]] as usize)
            .sum::<usize>();
        w.meter.work(self.active.len() * slots);
        match i.op {
            Op::Block | Op::If => self.start_regions(c, id),
            Op::Loop => {
                let params = c.body.regions[i.regions.at(0)].params;
                self.pass(c, args, params);
                self.start_regions(c, id);
            }
            Op::Switch => {
                self.choose_cases(c, id);
                self.start_regions(c, id);
            }
            Op::Break => {
                let target = InstId(i.data);
                self.pass(c, args, c.body.insts[target].results);
                self.leave(w, c, Jump::after(target));
            }
            Op::Continue => {
                let target = InstId(i.data);
                let step = c.body.insts[target].regions.at(1);
                self.pass(c, args, c.body.regions[step].params);
                self.leave(w, c, Jump::to_step(target));
            }
            Op::Next => {
                let target = InstId(i.data);
                let body = c.body.insts[target].regions.at(0);
                self.pass(c, args, c.body.regions[body].params);
                self.leave(w, c, Jump::to_body(target));
            }
            Op::Fallthrough => {
                let index = self.open.last().map_or(0, |o| o.index);
                self.leave(w, c, Jump::to_case(index + 1));
            }
            Op::Return | Op::Unreachable => {
                let frame = *self.frames.last().expect("an instruction runs in a call");
                if let Some(&v) = args.first() {
                    let from = self.slot(c, v);
                    self.copy(from, frame.result, c.program.slots_of(c.body, v));
                }
                if i.op == Op::Unreachable {
                    // The function ends here, and its result is whatever was there before.
                    w.event(Event::Unreachable, i.loc);
                }
                self.leave(w, c, Jump::RETURN);
            }
            Op::Call => {
                let func = FuncId(i.data);
                let result = i.results.first().map_or(0, |v| self.value_slot(c, v));
                let from: List<(usize, usize)> = args
                    .iter()
                    .map(|&a| (self.slot(c, a), c.program.slots_of(c.body, a)))
                    .collect();
                for (p, &a) in w.program.module.funcs[func].params.iter().zip(args) {
                    if p.mode == Mode::Out {
                        let slot = self.slot(c, a);
                        let leaves = c.program.pointee_leaves(c.body, a);
                        let behind = c.program.memory.behind(c.program.type_of(c.body, a));
                        let at = |p| c.program.leaves_at(p, behind, leaves);
                        self.disown(&mut w.regions, at, slot)?;
                    }
                }
                self.push_frame(w, func, result)?;
                let mut to = self.frames.last().map_or(0, |f| f.regs);
                for (from, slots) in from {
                    self.copy(from, to, slots);
                    to += slots;
                }
            }
            // The threads of a wave are always at the same place.
            Op::Barrier if Barrier::from_bits(i.data).wave => {}
            Op::Barrier if Barrier::from_bits(i.data).sync => {
                if self.active.len() != self.count {
                    w.event(Event::SplitBarrier, i.loc);
                }
                // Alone in its group, a strand has nobody to wait for: all of its threads have come here together.
                if self.count < w.size {
                    self.state = State::Waiting;
                }
            }
            _ => self.compute(w, c, id)?,
        }
        Ok(())
    }

    /// Makes the variable that a pointer points to undefined. `slot` holds the pointer.
    ///
    /// `leaves` are its components, and `own` the same in bytes, if its address goes elsewhere.
    pub fn forget(&mut self, regions: &mut Regions, leaves: &[Leaf], own: &[Leaf], slot: usize) {
        for i in self.active.start..self.active.end {
            let t = self.lanes[i] as usize;
            let p = self.pointer(slot, t);
            if p.tag == Tag::Local {
                for (k, leaf) in leaves.iter().enumerate() {
                    let at = slot_index(p, k, self.width, t);
                    self.locals.try_put(at, undefined(leaf.kind), false);
                }
            } else {
                regions.forget(p, own);
            }
        }
    }

    /// Notes that a function has not written its `out` parameter yet, whose address `slot` holds.
    ///
    /// The values stay.
    /// Targets give the function the address of the variable, so what a function leaves out is what was there before.
    /// `at` gives the components of the variable where a pointer points to.
    fn disown<'l>(
        &mut self,
        regions: &mut Regions,
        at: impl Fn(Pointer) -> Result<&'l [Leaf], Fault>,
        slot: usize,
    ) -> Result<(), Fault> {
        for i in self.active.start..self.active.end {
            let t = self.lanes[i] as usize;
            let p = self.pointer(slot, t);
            for (k, leaf) in at(p)?.iter().enumerate() {
                if p.tag == Tag::Local {
                    let place = slot_index(p, k, self.width, t);
                    if let Some(defined) = self.locals.defined.get_mut(place) {
                        *defined = false;
                    }
                } else if is_on_stack(p) {
                    regions.define(p, *leaf, false);
                }
            }
        }
        Ok(())
    }

    /// Gives values to the results of an instruction or the parameters of a region.
    fn pass<P: Expanded>(&mut self, c: Code<P>, args: &[Val], to: slag_base::Range<ValueId>) {
        if let [a] = args {
            let to = self.value_slot(c, to.at(0));
            self.copy(self.slot(c, *a), to, c.program.slots_of(c.body, *a));
            return;
        }
        // A loop can pass its own parameters in another order, so all are read before any is written.
        let mut held = core::mem::take(&mut self.held);
        held.clear();
        for &a in args {
            let from = self.slot(c, a);
            for s in from..from + c.program.slots_of(c.body, a) {
                let lanes = &self.lanes[self.active.start..self.active.end];
                held.extend(
                    lanes
                        .iter()
                        .map(|&t| self.regs[s * self.width + t as usize]),
                );
            }
        }
        let mut next = held.iter();
        for (&a, v) in args.iter().zip(to.iter()) {
            let to = self.value_slot(c, v);
            for s in to..to + c.program.slots_of(c.body, a) {
                for (i, &value) in (self.active.start..self.active.end).zip(&mut next) {
                    let t = self.lanes[i] as usize;
                    self.regs[s * self.width + t] = value;
                }
            }
        }
        self.held = held;
    }

    /// Finds the region of a `switch` for each thread and leaves it there as a jump.
    fn choose_cases<P: Expanded>(&mut self, c: Code<P>, id: InstId) {
        let cases = c.body.cases_of(id);
        let value = self.slot(c, c.body.args(id)[0]);
        let default = cases.iter().position(|k| k.default).unwrap_or(0);
        for i in self.active.start..self.active.end {
            let t = self.lanes[i] as usize;
            let v = self.get(value, t);
            let hit = cases.iter().position(|k| {
                let values = c.body.args.slice(k.values);
                values.iter().any(|&a| self.get(self.slot(c, a), t) == v)
            });
            self.jumps[t] = Jump::to_case(hit.unwrap_or(default));
        }
    }

    /// Ends the current region. All of its threads have jumped.
    fn leave<P: Expanded>(&mut self, w: &mut World<P>, c: Code<P>, jump: Jump) {
        for i in self.active.start..self.active.end {
            self.jumps[self.lanes[i] as usize] = jump;
        }
        while let Some(done) = self.open.pop() {
            let Some(id) = done.inst else {
                // The function has returned for all threads that called it.
                self.lanes.truncate(done.entered.start);
                if let Some(f) = self.frames.pop() {
                    self.regs.truncate(f.regs * self.width);
                    let locals = f.locals * self.width;
                    self.locals.data.truncate(locals);
                    self.locals.defined.truncate(locals);
                    // The variables of the next call start without values, and an address that is still somewhere finds nothing until then.
                    w.regions.stacks[self.number as usize].resize(f.bytes);
                }
                return;
            };
            if self.enter_after(c, id, done) || self.rejoin(id) {
                return;
            }
            // No thread goes on behind the instruction, so the region around it has ended too.
        }
    }

    fn start_regions<P: Expanded>(&mut self, c: Code<P>, id: InstId) {
        // For a loop only the body. Its second region starts when a thread jumps there.
        let started = self.enter(c, id, 0);
        debug_assert!(started, "every thread takes some region");
    }

    /// Starts region `index` of an instruction for the active threads that take it, or else the first later one that some thread takes.
    fn enter<P: Expanded>(&mut self, c: Code<P>, id: InstId, index: usize) -> bool {
        let i = &c.body.insts[id];
        let all = self.active;
        for k in index..i.regions.len() {
            let start = self.lanes.len();
            for n in all.start..all.end {
                let t = self.lanes[n];
                let takes = match i.op {
                    Op::If => {
                        let condition = self.slot(c, c.body.args(id)[0]);
                        (self.get(condition, t as usize) != 0) == (k == 0)
                    }
                    Op::Switch => self.jumps[t as usize] == Jump::to_case(k),
                    _ => true,
                };
                if takes {
                    self.lanes.push(t);
                }
            }
            let end = self.lanes.len();
            if self.open(c, id, k, Active { start, end }) {
                return true;
            }
        }
        false
    }

    /// Starts a region, unless there are no threads for it.
    fn open<P: Expanded>(&mut self, c: Code<P>, id: InstId, index: usize, active: Active) -> bool {
        if active.len() == 0 {
            return false;
        }
        self.open.push(Open {
            inst: Some(id),
            index,
            region: c.body.insts[id].regions.at(index),
            next: 0,
            entered: active,
            active,
        });
        true
    }

    /// Starts the region that comes after one that has ended, if it belongs to the same instruction.
    fn enter_after<P: Expanded>(&mut self, c: Code<P>, id: InstId, done: Open) -> bool {
        let op = c.body.insts[id].op;
        if op == Op::Loop {
            let (next, jump) = match done.index {
                0 => (1, Jump::to_step(id)),
                _ => (0, Jump::to_body(id)),
            };
            let rest = self.keep(done.entered, done.entered.start, jump);
            return self.open(c, id, next, rest);
        }
        self.lanes.truncate(done.entered.start);
        self.active = self.open.last().map_or(self.active, |o| o.active);
        matches!(op, Op::If | Op::Switch) && self.enter(c, id, done.index + 1)
    }

    /// Writes the threads of a run that have a certain jump to the end of the list, which begins at `start`.
    fn keep(&mut self, run: Active, start: usize, jump: Jump) -> Active {
        let mut end = start;
        for i in run.start..run.end {
            let t = self.lanes[i];
            if self.jumps[t as usize] == jump {
                // The place to write never passes the place to read, because the run is either the one that is written or lies before it.
                match self.lanes.get_mut(end) {
                    Some(place) => *place = t,
                    None => self.lanes.push(t),
                }
                end += 1;
            }
        }
        self.lanes.truncate(end);
        Active { start, end }
    }

    /// Brings the threads together that go on behind an instruction. Says whether there are any.
    fn rejoin(&mut self, id: InstId) -> bool {
        let Some(&around) = self.open.last() else {
            return false;
        };
        let rest = self.keep(around.active, around.entered.end, Jump::after(id));
        if let Some(o) = self.open.last_mut() {
            o.active = rest;
        }
        rest.len() > 0
    }
}

/// The memory of a `var` of the call that is running.
pub fn var_pointer(frame: &Frame, slot: u32) -> Pointer {
    Pointer::new(Tag::Local, 0, frame.locals as u64 + slot as u64)
}
