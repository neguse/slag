//! Entry points: what they receive and give, and running them for all threads.

use crate::machine::{State, Strand, World};
use crate::memory::{Pointer, Slots, Tag};
use crate::program::Program;
use crate::regions::Regions;
use crate::scalar;
use crate::wave::MAX_WAVE;
use crate::{Event, Fault, Host, Options, Report, UNBOUND, limit};
use slag_base::{Diag, List, Loc, Meter, Name, Set, Span, Text, text};
use slag_ir::*;

/// The most threads that run together: a group, or the threads of one call of [`draw`].
const MAX_THREADS: u64 = 1 << 16;

/// Where the numbers of a varying are while a stage runs.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Home {
    /// Slots of the values of the first call.
    Param(usize),
    /// Slots of the memory that the thread has for itself.
    Memory(usize),
    /// Slots of the result.
    Result(usize),
}

/// A scalar, vector or matrix that a stage receives or gives.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Varying {
    pub name: Name,
    /// The semantic, if one is written.
    pub io: Io,
    pub scalar: Scalar,
    /// How many numbers it has. An array counts all of its elements.
    pub count: usize,
    home: Home,
}

/// Inputs for [`draw`].
#[derive(Clone, Copy, Debug, Default)]
pub struct Batch<'a> {
    /// The number of threads. For fragments, each four in a row are a square: upper left, upper right, lower left, lower right.
    pub threads: usize,
    /// For each of [`Program::inputs`] the numbers of the first thread, then of the second, and so on. The bits are those of [`Scalar::wrap`].
    pub inputs: &'a [List<u64>],
    /// The fragments that no primitive covers, which run only for derivatives. Empty when there are none.
    pub helpers: &'a [bool],
    /// Values for `system_value`, in the same form as the inputs.
    pub systems: &'a [(System, List<u64>)],
}

/// The results of [`draw`].
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Shaded {
    /// For each of [`Program::outputs`] the numbers of all threads, in the form of the inputs.
    pub outputs: List<List<u64>>,
    pub discarded: List<bool>,
    pub report: Report,
}

/// The memory that an entry point needs for parameters that are pointers.
struct Interface {
    inputs: List<Varying>,
    outputs: List<Varying>,
    /// For each such parameter the slot of the pointer, that of the memory, and the type of the memory.
    pointers: List<(usize, usize, TypeId)>,
    extra: u64,
}

impl<P: Expanded> Program<'_, P> {
    /// Takes a type apart into the varyings in it.
    fn varyings(
        &self,
        name: Name,
        ty: TypeId,
        io: Option<Io>,
        home: Home,
        out: &mut List<Varying>,
    ) -> Result<(), Fault> {
        let mut open = List::from([(name, ty, io, home)]);
        while let Some((name, ty, io, home)) = open.pop() {
            let shifted = |by: u64| match home {
                Home::Param(s) => Home::Param(s + by as usize),
                Home::Memory(s) => Home::Memory(s + by as usize),
                Home::Result(s) => Home::Result(s + by as usize),
            };
            match self.module.types.get(ty) {
                Type::Void => {}
                Type::Struct(s) => {
                    let fields = self.module.structs[s].fields.iter();
                    for (f, p) in fields.zip(&self.own.fields[s]).rev() {
                        open.push((f.name, f.ty, f.io.or(io), shifted(p.slot)));
                    }
                }
                mut t => {
                    while let Type::Array { elem, .. } = t {
                        t = self.module.types.get(elem);
                    }
                    let Some(scalar) = t.scalar() else {
                        let what = text!(
                            "a varying of the type of '{}' on the CPU",
                            self.names.get(name)
                        );
                        let help = "pass its numbers one by one";
                        return Err(Diag::unsupported(Span::NONE, what, help).into());
                    };
                    out.push(Varying {
                        name,
                        io: io.unwrap_or_default(),
                        scalar,
                        count: self.own.types[ty].slots as usize,
                        home,
                    });
                }
            }
        }
        Ok(())
    }

    fn interface(&self, entry: EntryId) -> Result<Interface, Fault> {
        let func = self.module.entries[entry].func;
        let f = &self.module.funcs[func];
        let mut i = Interface {
            inputs: List::new(),
            outputs: List::new(),
            pointers: List::new(),
            extra: 0,
        };
        for (id, g) in self.module.globals.iter() {
            let list = match g.kind {
                GlobalKind::Input => &mut i.inputs,
                GlobalKind::Output => &mut i.outputs,
                _ => continue,
            };
            if g.entry.is_none_or(|e| e == entry) {
                let home = Home::Memory(self.global_slots[id] as usize);
                self.varyings(g.name, g.ty, g.io, home, list)?;
            }
        }
        for (p, v) in f.params.iter().zip(f.body.params().iter()) {
            let (ty, reg) = (f.body.values[v], self.funcs[func].regs[v] as usize);
            if p.mode == Mode::In {
                self.varyings(p.name, ty, p.io, Home::Param(reg), &mut i.inputs)?;
                continue;
            }
            let Type::Ptr { to, .. } = self.module.types.get(ty) else {
                return Err(crate::internal(f.span, "an output parameter is not a pointer").into());
            };
            let slot = self.private.len() + i.extra as usize;
            i.pointers.push((reg, slot, to));
            i.extra += self.own.types[to].slots;
            if p.mode != Mode::Out {
                self.varyings(p.name, to, p.io, Home::Memory(slot), &mut i.inputs)?;
            }
            self.varyings(p.name, to, p.io, Home::Memory(slot), &mut i.outputs)?;
        }
        self.varyings(
            Name::NONE,
            f.result,
            f.result_io,
            Home::Result(0),
            &mut i.outputs,
        )?;
        Ok(i)
    }

    /// What an entry point receives, in the order in which [`draw`] wants the values.
    pub fn inputs(&self, entry: EntryId) -> Result<List<Varying>, Fault> {
        self.interface(entry).map(|i| i.inputs)
    }

    /// What an entry point gives, in the order in which [`draw`] returns the values.
    pub fn outputs(&self, entry: EntryId) -> Result<List<Varying>, Fault> {
        self.interface(entry).map(|i| i.outputs)
    }

    /// Whether the entry point can come to such an instruction.
    fn reaches(&self, entry: EntryId, is_wanted: impl Fn(&Inst) -> bool) -> bool {
        self.reachable(entry).iter().any(|&f| {
            let mut insts = self.module.funcs[f].body.insts.iter();
            insts.any(|(_, i)| is_wanted(i))
        })
    }

    /// Whether there is anything to read in a parameter of this type.
    fn has_contents(&self, t: TypeId) -> bool {
        // Structs can contain the same empty one very often.
        let (mut seen, mut open) = (Set::new(), List::from([t]));
        while let Some(t) = open.pop() {
            match self.module.types.get(t) {
                Type::Struct(s) => {
                    if seen.insert(s) {
                        open.extend(self.module.structs[s].fields.iter().map(|f| f.ty));
                    }
                }
                Type::ConstantBuffer { elem, .. } | Type::ParameterBlock { elem, .. } => {
                    open.push(elem);
                }
                _ => return true,
            }
        }
        false
    }
    /// Finds parameters that the host forgot. Their contents would be read as zeros, which looks like a wrong result.
    fn check_params(&self, entry: EntryId, host: &Host) -> Result<(), Fault> {
        for f in self.reachable(entry) {
            for v in self.module.funcs[f].body.args.as_slice() {
                let Some(Const::Global(g)) = v.as_const().map(|c| self.module.consts.get(c)) else {
                    continue;
                };
                let global = &self.module.globals[*g];
                if global.kind == GlobalKind::Param
                    && host.param(*g).is_none()
                    && self.has_contents(global.ty)
                {
                    let message = text!(
                        "nothing is bound to the parameter '{}'",
                        self.names.get(global.name)
                    );
                    return Err(Diag::error(UNBOUND, global.span, message)
                        .help("bind a resource or data to it before the run")
                        .into());
                }
            }
        }
        Ok(())
    }
}

impl<'a, P: Expanded> World<'a, P> {
    fn new(
        program: &'a Program<'a, P>,
        host: &'a mut Host,
        options: &'a Options,
        meter: &'a mut Meter,
    ) -> Self {
        let mut private = program.private.clone();
        for (id, g) in program.module.globals.iter() {
            if let GlobalKind::Specialization(n) = g.kind
                && let Some(bits) = host.constant(n)
                && let Type::Scalar(s) = program.module.types.get(g.ty)
            {
                private[program.global_slots[id] as usize] = (s.wrap(bits), true);
            }
        }
        let mut tables = Slots::default();
        tables.fill(&program.tables);
        let regions = Regions {
            tables: program.table_bytes.clone(),
            texts: program.texts.clone(),
            ..Regions::default()
        };
        World {
            program,
            host,
            options,
            meter,
            report: Report::default(),
            private,
            shared: Slots::default(),
            tables,
            regions,
            group: [0; 3],
            groups: [1; 3],
            threads: [1; 3],
            // The hosts of stages without groups give the threads in squares, one after the other.
            fours: Ok(Fours::Rows),
            lanes: 0,
            size: 0,
            used: 0,
            printed: 0,
            systems: &[],
        }
    }

    pub fn wave(&self) -> u32 {
        match self.lanes {
            0 => self.options.wave.clamp(1, MAX_WAVE),
            n => n,
        }
    }

    /// Component `k` of a system value of thread `index`, as a number of type `to`.
    pub fn system_value(&self, index: usize, system: System, k: usize, to: Scalar) -> Option<u64> {
        if let Some((_, values)) = self.systems.iter().find(|s| s.0 == system) {
            let count = values.len() / self.size.max(1);
            return values.get(index * count + k).copied();
        }
        let index = index as u32;
        let [x, y, _] = self.threads;
        let own = match self.fours {
            // The threads run in the order of the quads, so that those which are compared run together.
            Ok(Fours::Quads) => {
                let quad = index / 4;
                let (across, down) = (x / 2, y / 2);
                let place = [quad % across, quad / across % down];
                [
                    place[0] * 2 + index % 2,
                    place[1] * 2 + index / 2 % 2,
                    quad / across / down,
                ]
            }
            _ => [index % x, index / x % y, index / x / y],
        };
        let has_groups = self.systems.is_empty();
        let v = match system {
            System::WaveLaneCount => self.wave(),
            System::WaveLaneIndex => index % self.wave(),
            System::QuadLaneIndex => index % 4,
            _ if !has_groups => return None,
            System::WaveIndex => index / self.wave(),
            System::WaveCount => (x * y * self.threads[2]).div_ceil(self.wave()),
            System::GroupIndex => (own[2] * y + own[1]) * x + own[0],
            System::GroupId => *self.group.get(k)?,
            System::GroupThreadId => *own.get(k)?,
            System::GroupSize => *self.threads.get(k)?,
            System::GroupCount => *self.groups.get(k)?,
            System::DispatchThreadId => {
                let size = *self.threads.get(k)?;
                self.group[k].wrapping_mul(size).wrapping_add(own[k])
            }
            _ => return None,
        };
        Some(scalar::cast(Scalar::U32, to, v as u64))
    }
}

impl Strand {
    /// Gives a thread one of its inputs.
    fn give(&mut self, v: &Varying, t: usize, k: usize, value: u64) {
        match v.home {
            Home::Memory(s) => {
                let at = (s + k) * self.width + t;
                self.locals.put(at, v.scalar.wrap(value), true);
            }
            Home::Param(s) => {
                let first = self.frames.last().map_or(0, |f| f.regs);
                self.set(first + s + k, t, v.scalar.wrap(value));
            }
            Home::Result(_) => {}
        }
    }

    /// Points the parameters that are pointers to memory of their own.
    fn set_pointers<P: Expanded>(&mut self, w: &mut World<P>, i: &Interface) {
        let first = self.frames.last().map_or(0, |f| f.regs);
        for &(reg, slot, ty) in &i.pointers {
            for t in 0..self.width {
                let p = Pointer::new(Tag::Local, 0, slot as u64);
                self.set_pointer(first + reg, t, p);
            }
            let leaves = w.program.leaves(ty);
            self.forget(&mut w.regions, leaves, first + reg);
        }
    }
}

fn wrong_stage(stage: Stage, wanted: &str) -> Fault {
    let what = text!(
        "{} where the host asked for a {wanted} shader",
        stage.title()
    );
    Diag::unsupported(Span::NONE, what, "start it with the function for its stage").into()
}

/// Runs a compute shader for `groups` groups of threads in each direction.
///
/// The groups run one after the other. What the shader wrote is in the buffers and images of `host` afterwards, also when the run ended early.
pub fn dispatch<P: Expanded>(
    program: &Program<P>,
    entry: EntryId,
    groups: [u32; 3],
    host: &mut Host,
    options: &Options,
    meter: &mut Meter,
) -> Result<Report, Fault> {
    let e = &program.module.entries[entry];
    if e.stage != Stage::Compute {
        return Err(wrong_stage(e.stage, "compute"));
    }
    // `specialize` has replaced the numbers that the host decides.
    let threads = e.threads.map(|t| t.known().unwrap_or(0));
    let size = threads
        .iter()
        .fold(1u64, |n, &t| n.saturating_mul(t as u64));
    let span = program.module.funcs[e.func].span;
    if size == 0 || size > MAX_THREADS {
        let message = text!("a group of {size} threads cannot run");
        let help = text!("choose between 1 and {MAX_THREADS} threads");
        return Err(limit(span, message).help(help).into());
    }
    program.check_params(entry, host)?;
    let interface = program.interface(entry)?;
    let mut w = World::new(program, host, options, meter);
    w.threads = threads;
    let at = e.setup.fours.map_or(Span::NONE, |_| span);
    w.fours = program.division.fours(entry, threads, at);
    w.lanes = e.setup.lanes.choice().unwrap_or(0);
    w.groups = groups;
    w.size = size as usize;
    for v in &interface.inputs {
        let known = v.io.system.is_some_and(|s| {
            w.system_value(0, s, v.count.saturating_sub(1), v.scalar)
                .is_some()
        });
        if !known {
            let name = program.names.get(if v.io.semantic.is_none() {
                v.name
            } else {
                v.io.semantic
            });
            return Err(Diag::unsupported(
                span,
                text!("the input '{name}' of a compute shader"),
                crate::ELSEWHERE,
            )
            .into());
        }
    }

    let is_quad = |i: &Inst| i.op == Op::Wave && Wave::from_bits(i.data).is_of_quad();
    let squares = program.reaches(entry, |i| program.division.compares(i) || is_quad(i));
    let wave = w.wave() as usize;
    let count = match options.order.by_wave {
        // Four threads that are compared with each other have to run together.
        true if program.joins_groups() => w.size,
        true if squares && !wave.is_multiple_of(4) => wave * 4,
        true => wave,
        false => w.size,
    }
    .min(w.size);
    let width = if squares {
        count.next_multiple_of(4)
    } else {
        count
    };
    let mut strands: List<Strand> = List::new();
    for _ in 0..w.size.div_ceil(count) {
        strands.push(Strand::new(&mut w, width)?);
    }
    for z in 0..groups[2] {
        for y in 0..groups[1] {
            for x in 0..groups[0] {
                w.group = [x, y, z];
                run_group(&mut w, &mut strands, e.func, count, &interface)?;
            }
        }
    }
    Ok(w.report)
}

fn run_group<P: Expanded>(
    w: &mut World<P>,
    strands: &mut List<Strand>,
    func: FuncId,
    count: usize,
    interface: &Interface,
) -> Result<(), Fault> {
    w.shared.fill(&w.program.shared);
    w.regions.shared = w.program.shared_bytes.clone();
    for (k, s) in strands.iter_mut().enumerate() {
        let first = k * count;
        s.start(
            w,
            first as u32,
            count.min(w.size - first),
            func,
            interface.extra,
        )?;
        s.set_pointers(w, interface);
        for v in &interface.inputs {
            for t in 0..s.count {
                for k in 0..v.count {
                    let system = v.io.system.unwrap_or(System::GroupIndex);
                    let value = w.system_value(first + t, system, k, v.scalar).unwrap_or(0);
                    s.give(v, t, k, value);
                }
            }
        }
    }
    loop {
        for k in 0..strands.len() {
            let k = if w.options.order.reversed {
                strands.len() - 1 - k
            } else {
                k
            };
            strands[k].run(w)?;
        }
        let waiting = strands.iter().filter(|s| s.state == State::Waiting).count();
        if waiting == 0 {
            break;
        }
        if waiting < strands.len() {
            w.event(Event::SplitBarrier, Loc::NONE);
        }
        for s in strands.iter_mut().filter(|s| s.state == State::Waiting) {
            s.state = State::Running;
        }
    }
    let mut texts: List<(Option<u64>, &Text)> = List::new();
    for s in strands.iter() {
        let printed = s.printed.iter().enumerate();
        for (t, text) in printed.filter(|(_, text)| !text.is_empty()) {
            let index = s.first as usize + t;
            let number = w.system_value(index, System::GroupIndex, 0, Scalar::U32);
            texts.push((number, text));
        }
    }
    // Quads decide in which order the threads run, but a reader expects the order of their numbers.
    texts.sort_by_key(|x| x.0);
    for (_, text) in texts {
        w.report.text.push_str(text);
    }
    Ok(())
}

/// Runs a vertex or fragment shader for threads whose inputs the host has computed.
pub fn draw<P: Expanded>(
    program: &Program<P>,
    entry: EntryId,
    batch: Batch,
    host: &mut Host,
    options: &Options,
    meter: &mut Meter,
) -> Result<Shaded, Fault> {
    let e = &program.module.entries[entry];
    if !matches!(e.stage, Stage::Vertex | Stage::Fragment) {
        return Err(wrong_stage(e.stage, "vertex or fragment"));
    }
    program.check_params(entry, host)?;
    let interface = program.interface(entry)?;
    let n = batch.threads;
    let fragment = e.stage == Stage::Fragment;
    let sizes_fit = batch.inputs.len() == interface.inputs.len()
        && interface
            .inputs
            .iter()
            .zip(batch.inputs)
            .all(|(v, given)| given.len() == v.count * n)
        && (batch.helpers.is_empty() || batch.helpers.len() == n)
        && (!fragment || n.is_multiple_of(4));
    if !sizes_fit || n as u64 > MAX_THREADS {
        let message = text!("the inputs do not fit {n} threads of this shader");
        let help = text!(
            "give each input of the shader all of its numbers for each thread, whole squares of four fragments, and at most {MAX_THREADS} threads"
        );
        return Err(limit(program.module.funcs[e.func].span, message)
            .help(help)
            .into());
    }
    let mut out = Shaded::default();
    if n == 0 {
        out.outputs.resize(interface.outputs.len(), List::new());
        return Ok(out);
    }
    let mut w = World::new(program, host, options, meter);
    // Values of compute shaders do not exist here, which a list that is not empty says.
    let none = [(System::GroupIndex, List::new())];
    w.systems = if batch.systems.is_empty() {
        &none
    } else {
        batch.systems
    };
    w.threads = [n as u32, 1, 1];
    w.size = n;
    w.shared.fill(&program.shared);
    w.regions.shared = program.shared_bytes.clone();
    let mut s = Strand::new(&mut w, n)?;
    s.start(&mut w, 0, n, e.func, interface.extra)?;
    s.set_pointers(&mut w, &interface);
    for (v, given) in interface.inputs.iter().zip(batch.inputs) {
        for (i, &value) in given.iter().enumerate() {
            s.give(v, i / v.count, i % v.count, value);
        }
    }
    s.helper[..batch.helpers.len()].copy_from_slice(batch.helpers);
    s.run(&mut w)?;
    for v in &interface.outputs {
        let mut numbers = List::with_capacity(v.count * n);
        for t in 0..n {
            for k in 0..v.count {
                let (value, defined) = match v.home {
                    Home::Memory(at) => {
                        let at = (at + k) * s.width + t;
                        (s.locals.data[at], s.locals.defined[at])
                    }
                    Home::Result(at) => (s.get(s.result + at + k, t), true),
                    Home::Param(_) => (0, true),
                };
                if !defined && !s.helper[t] {
                    w.event(Event::Undefined, Loc::NONE);
                }
                numbers.push(value);
            }
        }
        out.outputs.push(numbers);
    }
    out.discarded = s.discarded;
    for t in &s.printed {
        w.report.text.push_str(t);
    }
    out.report = w.report;
    Ok(out)
}
