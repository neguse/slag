//! Runs shaders in DXIL, to see whether they do what they should.
//!
//! It knows what a program without textures needs: numbers, control flow, buffers, memory of a group, barriers and waves.
//! It can also call a function of a library, as the code of another compiler does after linking.
//! Everything else is an error, so that no test passes because something was left out.

// Each test uses a part of it.
#![allow(dead_code)]

pub mod stages;

use slag_base::{Id, float};
use slag_emit::dxil::ir::*;
use std::collections::BTreeMap;

/// The classes of resources in the arguments of `createHandle`.
pub const READ: u8 = 0;
pub const UNORDERED: u8 = 1;
pub const CONSTANT: u8 = 2;

#[derive(Clone, Default, Debug)]
pub struct Buffer {
    pub bytes: Vec<u8>,
    pub counter: u32,
}

/// The buffers that the host binds, by class, space and register.
pub type Buffers = BTreeMap<(u8, u32, u32), Buffer>;

/// How a resource of the metadata is laid out.
#[derive(Clone, Copy, Debug)]
struct Shape {
    space: u32,
    /// Bytes from one element to the next. Raw buffers count bytes.
    stride: usize,
    /// For typed buffers the bits and the number of the components.
    typed: Option<(u32, usize)>,
}

#[derive(Clone, Debug)]
enum V {
    Bits(u64),
    /// The fields of a structure, or the numbers of a vector or a matrix.
    Many(Vec<u64>),
    /// A number in the memory with this number.
    Place(usize, i64),
    Handle(u8, u32, u32, Option<Shape>),
    /// An output of a node, by its number.
    Node(u32),
    /// Records of a node, by their number in the exchange.
    Records(usize),
}

struct Thread {
    id: [u32; 3],
    block: BlockId,
    before: BlockId,
    at: usize,
    values: Vec<Option<V>>,
    args: Vec<V>,
    result: Option<V>,
}

impl Thread {
    /// A thread in front of the first instruction of a function.
    fn new(id: [u32; 3], f: &Function) -> Thread {
        Thread {
            id,
            block: BlockId(0),
            before: BlockId(0),
            at: 0,
            values: vec![None; f.insts.len()],
            args: Vec::new(),
            result: None,
        }
    }
}

/// Why a thread does not go on.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Stop {
    Done,
    Barrier,
    /// All threads of the wave have to come to the instruction.
    Wave(InstId),
}

enum Next {
    Block(BlockId),
    Stop(Stop),
}

struct Machine<'a> {
    m: &'a Module,
    f: &'a Function,
    entry: Option<MdId>,
    buffers: &'a mut Buffers,
    shapes: BTreeMap<(u8, u32), Shape>,
    /// The resources that the variables of a library stand for: the class, the first register and the number.
    bound: BTreeMap<usize, (u8, u32, u32, Shape)>,
    /// The memory of the shader: for each variable its numbers.
    memory: Vec<Vec<u64>>,
    vars: Vec<usize>,
    group: [u32; 3],
    size: [u32; 3],
    /// Instructions that may still run.
    left: u64,
    exchange: stages::Exchange,
    /// The memory that an amplification shader sends to its mesh shaders.
    sent: Option<usize>,
    /// How many numbers a record has whose address the current operation gives.
    record: usize,
    /// The run ends where a calculation breaks what its flags promise, because its result is not defined then.
    is_strict: bool,
}

/// What memory holds before the first write.
/// The interpreter fills it in the same way, so a program that copies it gives the same on both sides.
const POISON: u64 = 0xcdcd_cdcd_cdcd_cdcd;

type R<T> = Result<T, String>;

fn wrap(bits: u32, n: u64) -> u64 {
    if bits >= 64 { n } else { n & ((1 << bits) - 1) }
}

fn signed(bits: u32, n: u64) -> i64 {
    ((n << (64 - bits)) as i64) >> (64 - bits)
}

/// The number of a float with so many bits.
fn number(bits: u32, n: u64) -> f64 {
    match bits {
        16 => float::from_f16_bits(n as u16) as f64,
        32 => f32::from_bits(n as u32) as f64,
        _ => f64::from_bits(n),
    }
}

fn bits_of(bits: u32, x: f64) -> u64 {
    match bits {
        16 => float::to_f16_bits(x) as u64,
        32 => (x as f32).to_bits() as u64,
        _ => x.to_bits(),
    }
}

/// The smaller number, or the other one if one is no number.
///
/// Minus zero is the smaller one of the two zeros, as slag's interpreter has it.
/// `f64::min` gives either of them, and which one depends on the processor that runs the test.
fn smaller(x: f64, y: f64) -> f64 {
    match x == y {
        true if x.is_sign_negative() => x,
        true => y,
        false => x.min(y),
    }
}

/// The larger number, with the same rules.
fn larger(x: f64, y: f64) -> f64 {
    -smaller(-x, -y)
}

/// What a caller hands to a function of a library.
pub enum Passed {
    /// A number, or the numbers of a vector or a matrix.
    Value(Vec<u64>),
    /// The address of these numbers, which the function can change.
    Memory(Vec<u64>),
}

/// A shader that calls functions of a library. What they keep in variables of the module lasts from one call to the next.
pub struct Caller<'a>(Machine<'a>);

impl<'a> Caller<'a> {
    pub fn new(m: &'a Module, buffers: &'a mut Buffers) -> R<Caller<'a>> {
        let first = m.funcs.ids().find(|&f| !m.funcs[f].blocks.is_empty());
        let first = first.ok_or("there is no function")?;
        let mut machine = Machine::with(m, first, None, buffers);
        machine.read_metadata()?;
        machine.reserve_variables()?;
        Ok(Caller(machine))
    }
    /// What the functions hand to other shaders and get back.
    pub fn exchange(&mut self) -> &mut stages::Exchange {
        &mut self.0.exchange
    }
    /// Calls the function with this name. Gives the numbers of its result.
    pub fn call(&mut self, name: &str, args: &mut [Passed]) -> R<Vec<u64>> {
        let m = self.0.m;
        let f = m.funcs.ids().find(|&f| m.funcs[f].name.as_str() == name);
        let f = f.ok_or(format!("there is no function {name}"))?;
        self.0.f = &m.funcs[f];
        let mut thread = Thread::new([0; 3], self.0.f);
        for a in args.iter() {
            thread.args.push(match a {
                Passed::Value(v) if v.len() == 1 => V::Bits(v[0]),
                Passed::Value(v) => V::Many(v.clone()),
                Passed::Memory(numbers) => {
                    self.0.memory.push(numbers.clone());
                    V::Place(self.0.memory.len() - 1, 0)
                }
            });
        }
        loop {
            match self.0.go_on(&mut thread)? {
                Stop::Done => break,
                // The caller is alone in its group, so all of it has arrived.
                Stop::Barrier => {}
                Stop::Wave(_) => return Err("the function asks other threads".into()),
            }
        }
        for (a, v) in args.iter_mut().zip(&thread.args) {
            if let (Passed::Memory(numbers), V::Place(memory, _)) = (a, v) {
                *numbers = self.0.memory[*memory].clone();
            }
        }
        match thread.result {
            None => Ok(Vec::new()),
            Some(v) => many(v),
        }
    }
}

/// The types of all numbers in a type, in the order in which they lie in memory.
pub fn leaves(m: &Module, t: TyId) -> Vec<TyId> {
    let times = |n: u64, t| {
        let one = leaves(m, t);
        (0..n).flat_map(|_| one.clone()).collect()
    };
    match m.ty(t) {
        Ty::Array(n, t) => times(*n, *t),
        Ty::Vector(n, t) => times(*n as u64, *t),
        Ty::Struct { fields, .. } => fields.iter().flat_map(|&t| leaves(m, t)).collect(),
        Ty::Ptr(t, _) => leaves(m, *t),
        _ => vec![t],
    }
}

/// The numbers of a value.
fn many(v: V) -> R<Vec<u64>> {
    match v {
        V::Bits(n) => Ok(vec![n]),
        V::Many(all) => Ok(all),
        v => Err(format!("{v:?} has no numbers")),
    }
}

/// The function of the last entry point of a module.
pub fn entry_of(m: &Module) -> R<FnId> {
    let mut buffers = Buffers::new();
    let f = Machine::new(m, &mut buffers)?.f;
    let mut same = m.funcs.ids().filter(|&k| std::ptr::eq(&m.funcs[k], f));
    same.next().ok_or("there is no entry point".into())
}

/// Runs the last entry point of a module for groups of threads.
///
/// `is_strict` ends the run at a calculation that breaks what its flags promise. Such a result is not defined.
pub fn run(m: &Module, groups: [u32; 3], buffers: &mut Buffers, is_strict: bool) -> R<()> {
    let mut machine = Machine::new(m, buffers)?;
    machine.is_strict = is_strict;
    machine.read_metadata()?;
    for z in 0..groups[2] {
        for y in 0..groups[1] {
            for x in 0..groups[0] {
                machine.group = [x, y, z];
                machine.run_group()?;
            }
        }
    }
    Ok(())
}

impl<'a> Machine<'a> {
    fn new(m: &'a Module, buffers: &'a mut Buffers) -> R<Machine<'a>> {
        let mut entries = m.named.iter().filter(|n| n.0.as_str() == "dx.entryPoints");
        let entry = entries.next().and_then(|n| n.1.last()).copied();
        let function = match entry.map(|e| &m.metadata[e]) {
            Some(Md::Node { items, .. }) => items[0].map(|f| &m.metadata[f]),
            _ => None,
        };
        let Some(&Md::Value(_, Value::Func(f))) = function else {
            return Err("there is no entry point".into());
        };
        Ok(Machine::with(m, f, entry, buffers))
    }
    fn with(m: &'a Module, f: FnId, entry: Option<MdId>, buffers: &'a mut Buffers) -> Machine<'a> {
        Machine {
            m,
            f: &m.funcs[f],
            entry,
            buffers,
            shapes: BTreeMap::new(),
            bound: BTreeMap::new(),
            memory: Vec::new(),
            vars: Vec::new(),
            group: [0; 3],
            size: [1; 3],
            left: 1 << 26,
            exchange: Default::default(),
            sent: None,
            record: 0,
            is_strict: false,
        }
    }
    fn bits(&self, t: TyId) -> R<u32> {
        Ok(match self.m.ty(t) {
            Ty::Int(n) => *n,
            Ty::Half => 16,
            Ty::Float => 32,
            Ty::Double => 64,
            t => return Err(format!("a number is wanted instead of {t:?}")),
        })
    }
    fn is_float(&self, t: TyId) -> bool {
        matches!(self.m.ty(t), Ty::Half | Ty::Float | Ty::Double)
    }
    /// The size of an operand.
    fn size_of(&self, v: Value) -> R<u32> {
        self.bits(self.m.type_in(self.f, v).ok_or("an operand has no type")?)
    }

    // Metadata.

    fn node(&self, id: Option<MdId>) -> R<&'a [Option<MdId>]> {
        match id.map(|i| &self.m.metadata[i]) {
            Some(Md::Node { items, .. }) => Ok(items),
            _ => Err("a node is missing".into()),
        }
    }
    fn int(&self, id: Option<MdId>) -> R<u64> {
        match id.map(|i| &self.m.metadata[i]) {
            Some(&Md::Value(_, v)) => self.m.as_int(v).ok_or("no integer".into()),
            _ => Err("an integer is missing".into()),
        }
    }
    fn named(&self, name: &str) -> Option<MdId> {
        let (_, nodes) = self.m.named.iter().find(|n| n.0.as_str() == name)?;
        nodes.first().copied()
    }
    fn read_metadata(&mut self) -> R<()> {
        const THREADS: u64 = 4;
        const MESH: u64 = 9;
        const AMPLIFICATION: u64 = 10;
        const STRIDE: u64 = 1;
        const TYPED: u64 = 10;
        const TEXTURE_BUFFER: u64 = 15;
        let properties = match self.entry {
            Some(_) => self.node(self.entry)?[4],
            None => None,
        };
        let properties = match properties {
            Some(_) => self.node(properties)?,
            None => &[],
        };
        for pair in properties.chunks(2) {
            let tag = self.int(pair[0])?;
            let mut size = pair[1];
            if [MESH, AMPLIFICATION].contains(&tag) {
                size = self.node(size)?[0];
            }
            if [THREADS, MESH, AMPLIFICATION].contains(&tag) {
                for (k, &n) in self.node(size)?.iter().enumerate() {
                    self.size[k] = self.int(n)? as u32;
                }
            }
        }
        let Some(resources) = self.named("dx.resources") else {
            return Ok(());
        };
        for (class, &list) in self.node(Some(resources))?.iter().enumerate() {
            let list = if list.is_some() {
                self.node(list)?
            } else {
                &[]
            };
            for &r in list {
                let r = self.node(r)?;
                let mut shape = Shape {
                    space: self.int(r[3])? as u32,
                    stride: 1,
                    typed: None,
                };
                if class < 2 {
                    if let Some(Some(more)) = r.last() {
                        for pair in self.node(Some(*more))?.chunks(2) {
                            if self.int(pair[0])? == STRIDE {
                                shape.stride = self.int(pair[1])? as usize;
                            }
                        }
                    }
                    // It counts in rows.
                    if class == READ as usize && self.int(r[6])? == TEXTURE_BUFFER {
                        shape.stride = 16;
                    }
                    if self.int(r[6])? == TYPED {
                        shape = typed(shape.space, self.element(r[1])?);
                    }
                }
                let id = self.int(r[0])? as u32;
                self.shapes.insert((class as u8, id), shape);
                if let Some(v) = self.symbol(r[1]) {
                    let (first, count) = (self.int(r[4])? as u32, self.int(r[5])? as u32);
                    let resource = (class as u8, first, count, shape);
                    self.bound.insert(v.index(), resource);
                }
            }
        }
        Ok(())
    }
    /// The variable that stands for a resource, by what its record names.
    fn symbol(&self, id: Option<MdId>) -> Option<VarId> {
        let Some(&Md::Value(_, mut v)) = id.map(|i| &self.m.metadata[i]) else {
            return None;
        };
        if let Value::Const(c) = v
            && let Const::Cast(_, _, inside) = self.m.constant(c)
        {
            v = *inside;
        }
        match v {
            Value::Var(v) => Some(v),
            _ => None,
        }
    }
    /// The handle that a variable of a library holds. From shader model 6.6 on it does not know what it is for.
    fn resource(&self, t: &Thread, v: Value, ty: TyId) -> R<V> {
        let V::Place(memory, at) = self.value(t, v)? else {
            return Err("an address is wanted".into());
        };
        let var = self.vars.iter().position(|&v| v == memory);
        // The type of a structured buffer has an element in it, and an address counts all numbers on its way.
        let all = var.and_then(|v| self.m.vars.iter().nth(v));
        let mut one = all.ok_or("an address of no variable")?.1.ty;
        while let Ty::Array(_, t) = self.m.ty(one) {
            one = *t;
        }
        let at = at / self.numbers_of(one).max(1) as i64;
        let resource = var.and_then(|v| self.bound.get(&v));
        let &(class, first, count, shape) = resource.ok_or("a variable is no resource")?;
        let at = u32::try_from(at).ok().filter(|&at| at < count);
        let at = at.ok_or("an index is outside of an array of resources")?;
        let is_plain =
            matches!(self.m.ty(ty), Ty::Struct { name, .. } if name.as_str() == "dx.types.Handle");
        let shape_known = (!is_plain).then_some(shape);
        Ok(V::Handle(class, shape.space, first + at, shape_known))
    }
    /// The bits and the number of the components of a typed buffer, by the type in its record.
    fn element(&self, id: Option<MdId>) -> R<(u32, usize)> {
        let Some(&Md::Value(mut ty, _)) = id.map(|i| &self.m.metadata[i]) else {
            return Err("a resource has no type".into());
        };
        loop {
            ty = match self.m.ty(ty) {
                Ty::Ptr(t, _) | Ty::Array(_, t) => *t,
                Ty::Struct { fields, .. } => fields[0],
                Ty::Vector(n, t) => return Ok((self.bits(*t)?, *n as usize)),
                _ => return Ok((self.bits(ty)?, 1)),
            };
        }
    }

    // Threads.

    /// The scalars of a type in memory.
    fn numbers_of(&self, ty: TyId) -> usize {
        match self.m.ty(ty) {
            Ty::Array(n, t) => *n as usize * self.numbers_of(*t),
            Ty::Vector(n, _) => *n as usize,
            Ty::Struct { fields, .. } => fields.iter().map(|&t| self.numbers_of(t)).sum(),
            _ => 1,
        }
    }
    fn reserve(&mut self, ty: TyId) -> usize {
        self.memory.push(vec![POISON; self.numbers_of(ty)]);
        self.memory.len() - 1
    }
    fn reserve_variables(&mut self) -> R<()> {
        self.memory.clear();
        self.vars.clear();
        for (_, v) in self.m.vars.iter() {
            let at = self.reserve(v.ty);
            if let Some(init) = v.init {
                self.memory[at] = self.constant(init)?;
            }
            self.vars.push(at);
        }
        Ok(())
    }
    fn run_group(&mut self) -> R<()> {
        self.reserve_variables()?;
        let [x, y, z] = self.size;
        let id = |n: u32| [n % x, n / x % y, n / (x * y)];
        let threads = (0..x * y * z).map(|n| Thread::new(id(n), self.f));
        let mut threads: Vec<Thread> = threads.collect();
        let mut stops = Vec::new();
        for t in &mut threads {
            stops.push(self.go_on(t)?);
        }
        loop {
            // Waves go first, and among them the one that is in front of the others in the program.
            let place = |t: &Thread| (t.block.0, t.at);
            let waiting = threads.iter().zip(&stops);
            let waiting = waiting.filter(|(_, s)| matches!(s, Stop::Wave(_)));
            if let Some(first) = waiting.map(|(t, _)| place(t)).min() {
                let is_here =
                    |k: &usize| matches!(stops[*k], Stop::Wave(_)) && place(&threads[*k]) == first;
                let who: Vec<usize> = (0..threads.len()).filter(is_here).collect();
                if let Stop::Wave(i) = stops[who[0]] {
                    self.wave(i, &who, &mut threads)?;
                }
                for k in who {
                    threads[k].at += 1;
                    stops[k] = self.go_on(&mut threads[k])?;
                }
                continue;
            }
            if stops.iter().all(|s| *s == Stop::Done) {
                return Ok(());
            }
            for (t, s) in threads.iter_mut().zip(&mut stops) {
                if *s == Stop::Barrier {
                    *s = self.go_on(t)?;
                }
            }
        }
    }
    /// The numbers of a constant, in the order in which they lie in memory.
    fn constant(&self, v: Value) -> R<Vec<u64>> {
        let Value::Const(c) = v else {
            return Err("a constant is wanted".into());
        };
        Ok(match *self.m.constant(c) {
            Const::Int(_, n) | Const::Float(_, n) => vec![n],
            Const::Null(t) => vec![0; self.numbers_of(t)],
            Const::Undef(t) => {
                let one = match self.m.ty(t) {
                    Ty::Vector(_, one) => *one,
                    _ => t,
                };
                vec![wrap(self.bits(one).unwrap_or(64), POISON); self.numbers_of(t)]
            }
            Const::Aggregate(_, ref items) => {
                let mut all = Vec::new();
                for &v in items {
                    all.extend(self.constant(v)?);
                }
                all
            }
            Const::Cast(_, Cast::Bitcast, v) => self.constant(v)?,
            Const::Cast(t, op, v) => {
                let [n] = self.constant(v)?[..] else {
                    return Err("one number is converted at a time".into());
                };
                vec![convert(op, self.size_of(v)?, self.bits(t)?, n)?]
            }
            ref c => return Err(format!("the constant {c:?} is no number")),
        })
    }
    fn go_on(&mut self, t: &mut Thread) -> R<Stop> {
        loop {
            let block = &self.f.blocks[t.block];
            let i = *block.get(t.at).ok_or("a block does not end with a jump")?;
            self.left = self.left.checked_sub(1).ok_or("the program does not end")?;
            if self.f.insts[i].op == Op::Phi {
                // All phis of a block take their values at the same time.
                let mut new = Vec::new();
                let is_phi = |i: &&InstId| self.f.insts[**i].op == Op::Phi;
                for &p in block.iter().take_while(is_phi) {
                    let mut pairs = self.f.args(p).chunks(2);
                    let from = Value::Block(t.before);
                    let pair = pairs.find(|c| c[1] == from).ok_or("a phi lacks a block")?;
                    new.push((p, self.value(t, pair[0])?));
                }
                t.at += new.len();
                for (p, v) in new {
                    t.values[p.index()] = Some(v);
                }
                continue;
            }
            match self.step(t, i)? {
                None => t.at += 1,
                Some(Next::Block(b)) => (t.before, t.block, t.at) = (t.block, b, 0),
                Some(Next::Stop(s)) => {
                    t.at += (s == Stop::Barrier) as usize;
                    return Ok(s);
                }
            }
        }
    }
    fn value(&self, t: &Thread, v: Value) -> R<V> {
        Ok(match v {
            Value::Inst(i) => {
                let v = t.values[i.index()].clone();
                v.ok_or("a value is used before it is set")?
            }
            Value::Var(v) => V::Place(self.vars[v.index()], 0),
            Value::Const(c) => match self.m.constant(c) {
                Const::Gep { source, args, .. } => self.address(t, *source, args)?,
                Const::Cast(to, _, v) if matches!(self.m.ty(*to), Ty::Ptr(..)) => {
                    self.value(t, *v)?
                }
                _ => {
                    let all = self.constant(v)?;
                    let ty = self.m.type_in(self.f, v).map(|t| self.m.ty(t));
                    match ty {
                        Some(Ty::Vector(..) | Ty::Struct { .. } | Ty::Array(..)) => V::Many(all),
                        _ => V::Bits(all[0]),
                    }
                }
            },
            Value::Arg(n) => {
                let v = t.args.get(n as usize).cloned();
                v.ok_or("an argument is missing")?
            }
            _ => return Err(format!("the operand {v:?}")),
        })
    }
    /// How many numbers a vector or a matrix has. A structure that stands for a resource has none.
    fn width(&self, t: TyId) -> Option<usize> {
        match self.m.ty(t) {
            Ty::Vector(n, _) => Some(*n as usize),
            Ty::Struct { name, .. } if name.starts_with("class.matrix.") => {
                Some(self.numbers_of(t))
            }
            _ => None,
        }
    }
    fn num(&self, t: &Thread, v: Value) -> R<u64> {
        match self.value(t, v)? {
            V::Bits(n) => Ok(n),
            v => Err(format!("{v:?} is no number")),
        }
    }
    fn address(&self, t: &Thread, whole: TyId, args: &[Value]) -> R<V> {
        let V::Place(memory, mut at) = self.value(t, args[0])? else {
            return Err("an address is wanted".into());
        };
        let steps = |v: Value| Ok::<_, String>(signed(self.size_of(v)?, self.num(t, v)?));
        at += steps(args[1])? * self.numbers_of(whole) as i64;
        let mut inside = whole;
        for &v in &args[2..] {
            let n = steps(v)?;
            inside = match self.m.ty(inside) {
                Ty::Array(len, _) if !(0..*len as i64).contains(&n) => {
                    return Err(format!("{n} is outside of an array with {len} elements"));
                }
                Ty::Array(_, elem) => {
                    at += n * self.numbers_of(*elem) as i64;
                    *elem
                }
                Ty::Vector(len, _) if !(0..*len as i64).contains(&n) => {
                    return Err(format!("{n} is outside of a vector of {len} numbers"));
                }
                Ty::Vector(_, elem) => {
                    at += n;
                    *elem
                }
                Ty::Struct { fields, .. } => {
                    let before = &fields[..n as usize];
                    at += before
                        .iter()
                        .map(|&f| self.numbers_of(f) as i64)
                        .sum::<i64>();
                    fields[n as usize]
                }
                _ => return Err("an address goes into a number".into()),
            };
        }
        Ok(V::Place(memory, at))
    }
    fn cell(&mut self, t: &Thread, v: Value) -> R<&mut u64> {
        Ok(&mut self.cells(t, v, 1)?[0])
    }
    fn cells(&mut self, t: &Thread, v: Value, count: usize) -> R<&mut [u64]> {
        let V::Place(memory, at) = self.value(t, v)? else {
            return Err("an address is wanted".into());
        };
        let numbers = &mut self.memory[memory];
        let n = numbers.len();
        let at = usize::try_from(at).ok();
        let cells = at.and_then(|at| numbers.get_mut(at..at + count));
        cells.ok_or(format!(
            "{count} numbers at {at:?} are outside of a variable with {n} numbers"
        ))
    }
    fn step(&mut self, t: &mut Thread, i: InstId) -> R<Option<Next>> {
        let inst = &self.f.insts[i];
        let args = self.f.args(i);
        let jump = |to: Value| match to {
            Value::Block(b) => Ok(Some(Next::Block(b))),
            _ => Err("a jump leads to no block".to_string()),
        };
        let out = match inst.op {
            Op::Br => {
                return match *args {
                    [to] => jump(to),
                    [yes, no, c] => jump(if self.num(t, c)? != 0 { yes } else { no }),
                    _ => Err("a jump has odd operands".into()),
                };
            }
            Op::Switch => {
                let v = self.num(t, args[0])?;
                for pair in args[2..].chunks(2) {
                    if self.num(t, pair[0])? == v {
                        return jump(pair[1]);
                    }
                }
                return jump(args[1]);
            }
            Op::Ret => {
                if let Some(&v) = args.first() {
                    t.result = Some(self.value(t, v)?);
                }
                return Ok(Some(Next::Stop(Stop::Done)));
            }
            Op::Alloca => V::Place(self.reserve(inst.inner.ok_or("no type")?), 0),
            Op::Gep => self.address(t, inst.inner.ok_or("no type")?, args)?,
            Op::Load if let Some(n) = self.width(inst.ty) => {
                V::Many(self.cells(t, args[0], n)?.to_vec())
            }
            Op::Load if matches!(self.m.ty(inst.ty), Ty::Struct { .. }) => {
                self.resource(t, args[0], inst.ty)?
            }
            Op::Load => V::Bits(wrap(self.bits(inst.ty)?, *self.cell(t, args[0])?)),
            Op::Store => {
                let all = many(self.value(t, args[1])?)?;
                self.cells(t, args[0], all.len())?.copy_from_slice(&all);
                return Ok(None);
            }
            Op::ExtractElement => {
                let all = many(self.value(t, args[0])?)?;
                let k = self.num(t, args[1])? as usize;
                V::Bits(*all.get(k).ok_or("a vector is shorter")?)
            }
            Op::InsertElement => {
                let mut all = many(self.value(t, args[0])?)?;
                let (n, k) = (self.num(t, args[1])?, self.num(t, args[2])? as usize);
                *all.get_mut(k).ok_or("a vector is shorter")? = n;
                V::Many(all)
            }
            Op::ShuffleVector => {
                let mut all = many(self.value(t, args[0])?)?;
                all.extend(many(self.value(t, args[1])?)?);
                let mask = many(self.value(t, args[2])?)?;
                let one = |k: u64| all.get(k as usize).copied();
                V::Many(mask.into_iter().map(|k| one(k).unwrap_or(POISON)).collect())
            }
            Op::Rmw(op) => {
                let bits = self.bits(inst.ty)?;
                let n = self.num(t, args[1])?;
                let cell = self.cell(t, args[0])?;
                let old = *cell;
                *cell = change(op, bits, old, n);
                V::Bits(old)
            }
            Op::CmpXchg => {
                let (compare, new) = (self.num(t, args[1])?, self.num(t, args[2])?);
                let cell = self.cell(t, args[0])?;
                let old = *cell;
                if old == compare {
                    *cell = new;
                }
                V::Many(vec![old, (old == compare) as u64])
            }
            Op::ExtractValue(n) => match self.value(t, args[0])? {
                V::Many(l) => V::Bits(*l.get(n as usize).ok_or("no such field")?),
                _ => return Err("a structure is wanted".into()),
            },
            Op::Select => {
                let which = if self.num(t, args[0])? != 0 { 1 } else { 2 };
                self.value(t, args[which])?
            }
            Op::Binary(op) => {
                let (a, b) = (self.num(t, args[0])?, self.num(t, args[1])?);
                let bits = self.bits(inst.ty)?;
                let is_float = self.is_float(inst.ty);
                if self.is_strict && !is_float && breaks_promise(op, inst.flags, bits, a, b) {
                    return Err(format!("{op:?} of {a:#x} and {b:#x} is not defined"));
                }
                V::Bits(match is_float {
                    true => float_op(op, bits, number(bits, a), number(bits, b))?,
                    false => wrap(bits, int_op(op, bits, a, b)?),
                })
            }
            Op::Cast(_) if matches!(self.m.ty(inst.ty), Ty::Ptr(..)) => self.value(t, args[0])?,
            // Between a number and a vector that has only this one.
            Op::Cast(Cast::Bitcast) if self.width(inst.ty) == Some(1) => {
                V::Many(many(self.value(t, args[0])?)?)
            }
            Op::Cast(Cast::Bitcast) if let V::Many(all) = self.value(t, args[0])? => {
                V::Bits(all[0])
            }
            Op::Cast(op) => {
                let (from, n) = (self.size_of(args[0])?, self.num(t, args[0])?);
                V::Bits(convert(op, from, self.bits(inst.ty)?, n)?)
            }
            Op::Cmp(p) => {
                let (a, b) = (self.num(t, args[0])?, self.num(t, args[1])?);
                V::Bits(compare(p, self.size_of(args[0])?, a, b) as u64)
            }
            // Other compilers note where a variable begins and ends.
            Op::Call(f) if self.m.funcs[f].name.starts_with("llvm.lifetime.") => return Ok(None),
            Op::Call(f) if self.m.funcs[f].name.starts_with("llvm.dbg.") => return Ok(None),
            Op::Call(f) => {
                let done = match self.m.funcs[f].name.starts_with("dx.op.") {
                    true => self.call(t, i)?,
                    false => self.enter(t, i, f)?,
                };
                match done {
                    Done::Value(v) => v,
                    Done::Nothing => return Ok(None),
                    Done::Stop(s) => return Ok(Some(Next::Stop(s))),
                }
            }
            op => return Err(format!("the instruction {op:?}")),
        };
        t.values[i.index()] = Some(out);
        Ok(None)
    }

    /// Runs a function that the compiler keeps apart from its callers.
    fn enter(&mut self, t: &Thread, i: InstId, f: FnId) -> R<Done> {
        let inner = &self.m.funcs[f];
        let mut thread = Thread::new(t.id, inner);
        for &a in self.f.args(i) {
            thread.args.push(self.value(t, a)?);
        }
        let outer = std::mem::replace(&mut self.f, inner);
        let stop = self.go_on(&mut thread);
        self.f = outer;
        match stop? {
            Stop::Done => Ok(thread.result.map_or(Done::Nothing, Done::Value)),
            _ => Err("the threads meet inside a function".into()),
        }
    }

    // Operations.

    fn buffer(&mut self, t: &Thread, v: Value) -> R<(&mut Buffer, Shape)> {
        let V::Handle(class, space, register, shape) = self.value(t, v)? else {
            return Err("a handle is wanted".into());
        };
        let b = self.buffers.get_mut(&(class, space, register));
        let b = b.ok_or(format!(
            "nothing is bound to class {class}, space {space}, register {register}"
        ))?;
        Ok((b, shape.ok_or("a handle has no properties")?))
    }
    /// The byte that the two coordinates of a buffer mean.
    fn place(&self, t: &Thread, shape: &Shape, args: &[Value]) -> R<usize> {
        let index = self.num(t, args[0])? as usize;
        let inside = match self.is_undef(args[1]) {
            true => 0,
            false => self.num(t, args[1])? as usize,
        };
        Ok(index * shape.stride + inside)
    }
    fn is_undef(&self, v: Value) -> bool {
        matches!(v, Value::Const(c) if matches!(self.m.constant(c), Const::Undef(_)))
    }
    fn field_bits(&self, t: TyId) -> R<u32> {
        match self.m.ty(t) {
            Ty::Struct { fields, .. } => self.bits(fields[0]),
            _ => Err("a structure is wanted".into()),
        }
    }
    fn call(&mut self, t: &Thread, i: InstId) -> R<Done> {
        let inst = &self.f.insts[i];
        let args = self.f.args(i);
        let op = self.num(t, args[0])? as u32;
        let a = &args[1..];
        if let Some(v) = self.mathematics(t, op, a)? {
            return Ok(Done::Value(V::Bits(v)));
        }
        if let Ty::Ptr(record, _) = self.m.ty(inst.ty) {
            self.record = self.numbers_of(*record);
        }
        if let Some(done) = self.exchange(t, op, a)? {
            return Ok(done);
        }
        let lane = t.id[0] + self.size[0] * (t.id[1] + self.size[1] * t.id[2]);
        let out = match op {
            41 => {
                let p = signed(32, self.num(t, a[0])?) * signed(32, self.num(t, a[1])?);
                V::Many(vec![wrap(32, (p >> 32) as u64), wrap(32, p as u64)])
            }
            42 => {
                let p = self.num(t, a[0])? * self.num(t, a[1])?;
                V::Many(vec![p >> 32, wrap(32, p)])
            }
            57 => {
                let class = self.num(t, a[0])? as u8;
                let shape = self.shapes.get(&(class, self.num(t, a[1])? as u32));
                let shape = *shape.ok_or("a handle names no resource")?;
                V::Handle(class, shape.space, self.num(t, a[2])? as u32, Some(shape))
            }
            160 => self.value(t, a[0])?,
            217 => {
                let V::Many(bind) = self.value(t, a[0])? else {
                    return Err("a binding is wanted".into());
                };
                let register = self.num(t, a[1])? as u32;
                if (register as u64) < bind[0] || register as u64 > bind[1] {
                    return Err(format!("register {register} is outside of its range"));
                }
                V::Handle(bind[3] as u8, bind[2] as u32, register, None)
            }
            216 => {
                let V::Handle(class, space, register, _) = self.value(t, a[0])? else {
                    return Err("a handle is wanted".into());
                };
                let V::Many(p) = self.value(t, a[1])? else {
                    return Err("properties are wanted".into());
                };
                V::Handle(class, space, register, Some(properties(space, p[0], p[1])))
            }
            59 => {
                let row = self.num(t, a[1])? as usize * 16;
                let bits = self.field_bits(inst.ty)?;
                let (b, _) = self.buffer(t, a[0])?;
                let at = |k: u32| row + (k * bits / 8) as usize;
                V::Many((0..128 / bits).map(|k| read(b, at(k), bits)).collect())
            }
            68 | 139 => {
                let bits = self.field_bits(inst.ty)?;
                let shape = self.buffer(t, a[0])?.1;
                let at = self.place(t, &shape, &a[1..3])?;
                let mask = if op == 139 { self.num(t, a[3])? } else { 15 };
                let (b, _) = self.buffer(t, a[0])?;
                let mut out = Vec::new();
                for k in 0..4 {
                    let place = at + k * bits as usize / 8;
                    out.push(match shape.typed {
                        Some((_, count)) if k >= count => 0,
                        None if mask >> k & 1 == 0 => wrap(bits, POISON),
                        _ => read(b, place, bits),
                    });
                }
                out.push(1);
                V::Many(out)
            }
            69 | 140 => {
                let shape = self.buffer(t, a[0])?.1;
                let at = self.place(t, &shape, &a[1..3])?;
                let bits = self.size_of(a[3])?;
                let mask = self.num(t, a[7])?;
                let mut values = Vec::new();
                for k in 0..4 {
                    if mask >> k & 1 != 0 && shape.typed.is_none_or(|s| k < s.1) {
                        if self.is_undef(a[3 + k]) {
                            return Err("a store writes a value that is not set".into());
                        }
                        values.push((at + k * bits as usize / 8, self.num(t, a[3 + k])?));
                    }
                }
                let (b, _) = self.buffer(t, a[0])?;
                for (at, v) in values {
                    write(b, at, bits, v);
                }
                return Ok(Done::Nothing);
            }
            70 => {
                let up = self.num(t, a[1])? == 1;
                let (b, _) = self.buffer(t, a[0])?;
                let old = b.counter;
                b.counter = if up {
                    old.wrapping_add(1)
                } else {
                    old.wrapping_sub(1)
                };
                V::Bits(if up { old } else { b.counter } as u64)
            }
            72 => {
                let (b, shape) = self.buffer(t, a[0])?;
                V::Many(vec![(b.bytes.len() / shape.stride) as u64, 0, 0, 0])
            }
            78 | 79 => {
                let first = if op == 78 { 2 } else { 1 };
                let shape = self.buffer(t, a[0])?.1;
                let at = self.place(t, &shape, &a[first..first + 2])?;
                let bits = self.bits(inst.ty)?;
                let v = self.num(t, a[first + 3])?;
                let old = read(self.buffer(t, a[0])?.0, at, bits);
                let next = if op == 79 {
                    let new = self.num(t, a[first + 4])?;
                    if old == v { new } else { old }
                } else {
                    const KINDS: [Rmw; 9] = [
                        Rmw::Add,
                        Rmw::And,
                        Rmw::Or,
                        Rmw::Xor,
                        Rmw::Min,
                        Rmw::Max,
                        Rmw::UMin,
                        Rmw::UMax,
                        Rmw::Xchg,
                    ];
                    let kind = KINDS.get(self.num(t, a[1])? as usize);
                    change(*kind.ok_or("an unknown atomic operation")?, bits, old, v)
                };
                write(self.buffer(t, a[0])?.0, at, bits, next);
                V::Bits(old)
            }
            80 => {
                return Ok(match self.num(t, a[0])? & 1 != 0 {
                    true => Done::Stop(Stop::Barrier),
                    false => Done::Nothing,
                });
            }
            93 => {
                let k = self.num(t, a[0])? as usize;
                V::Bits((self.group[k] * self.size[k] + t.id[k]) as u64)
            }
            94 => V::Bits(self.group[self.num(t, a[0])? as usize] as u64),
            95 => V::Bits(t.id[self.num(t, a[0])? as usize] as u64),
            96 | 111 => V::Bits(lane as u64),
            112 => V::Bits(self.size.iter().product::<u32>() as u64),
            102 => {
                let n = self.num(t, a[0])?;
                V::Many(vec![wrap(32, n), n >> 32])
            }
            110 | 113..=123 | 135 | 136 | 222 => return Ok(Done::Stop(Stop::Wave(i))),
            _ => return Err(format!("the operation {op}")),
        };
        Ok(Done::Value(out))
    }
    /// The operations that turn numbers into a number.
    fn mathematics(&self, t: &Thread, op: u32, a: &[Value]) -> R<Option<u64>> {
        if !matches!(op, 6..=56 | 101 | 124..=131) || matches!(op, 41 | 42) {
            return Ok(None);
        }
        let of = self.size_of(a[0])?;
        let n: Vec<u64> = a.iter().map(|&v| self.num(t, v)).collect::<R<_>>()?;
        let x = |k: usize| number(of, n[k]);
        let real = |v: f64| bits_of(of, v);
        // The number of a bit, or minus one if there is none. From the top, bits count from the other end.
        let from_top = |v: u64| match v {
            0 => wrap(32, u64::MAX),
            v => (v.leading_zeros() - (64 - of)) as u64,
        };
        let (width, offset) = ((n[0] & 31) as u32, (n.get(1).unwrap_or(&0) & 31) as u32);
        Ok(Some(match op {
            6 => real(x(0).abs()),
            // What is no number becomes zero.
            7 if x(0) > 0.0 => real(x(0).min(1.0)),
            7 => 0,
            8 => x(0).is_nan() as u64,
            9 => x(0).is_infinite() as u64,
            10 => x(0).is_finite() as u64,
            12 => real(x(0).cos()),
            13 => real(x(0).sin()),
            14 => real(x(0).tan()),
            15 => real(x(0).acos()),
            16 => real(x(0).asin()),
            17 => real(x(0).atan()),
            18 => real(x(0).cosh()),
            19 => real(x(0).sinh()),
            20 => real(x(0).tanh()),
            21 => real(x(0).exp2()),
            22 => real(x(0) - x(0).floor()),
            23 => real(x(0).log2()),
            24 => real(x(0).sqrt()),
            25 => real(1.0 / x(0).sqrt()),
            26 => real(x(0).round_ties_even()),
            27 => real(x(0).floor()),
            28 => real(x(0).ceil()),
            29 => real(x(0).trunc()),
            30 => n[0].reverse_bits() >> (64 - of),
            31 => n[0].count_ones() as u64,
            32 if n[0] == 0 => wrap(32, u64::MAX),
            32 => n[0].trailing_zeros() as u64,
            33 => from_top(n[0]),
            34 => {
                let v = signed(of, n[0]);
                from_top(wrap(of, if v < 0 { !v } else { v } as u64))
            }
            // If one is no number, these give the other.
            35 => real(larger(x(0), x(1))),
            36 => real(smaller(x(0), x(1))),
            37 => wrap(of, signed(of, n[0]).max(signed(of, n[1])) as u64),
            38 => wrap(of, signed(of, n[0]).min(signed(of, n[1])) as u64),
            39 => n[0].max(n[1]),
            40 => n[0].min(n[1]),
            46 => real(number(of, real(x(0) * x(1))) + x(2)),
            47 => real(x(0).mul_add(x(1), x(2))),
            48 | 49 => wrap(of, n[0].wrapping_mul(n[1]).wrapping_add(n[2])),
            51 if width == 0 => 0,
            51 if width + offset >= 32 => wrap(32, (signed(32, n[2]) >> offset) as u64),
            51 => wrap(32, signed(width, wrap(width, n[2] >> offset)) as u64),
            52 if width == 0 => 0,
            52 => wrap(width, n[2] >> offset),
            53 => {
                let mask = wrap(32, ((1u64 << width) - 1) << offset);
                (n[2] << offset) & mask | n[3] & !mask
            }
            54..=56 => {
                let count = op as usize - 52;
                let part = |k: usize| number(of, real(x(k) * x(k + count)));
                real((1..count).fold(part(0), |sum, k| number(of, real(sum + part(k)))))
            }
            101 => n[0] | n[1] << 32,
            124..=129 => n[0],
            130 => bits_of(16, number(32, n[0])),
            131 => bits_of(32, number(16, wrap(16, n[0]))),
            _ => return Err(format!("the operation {op}")),
        }))
    }
    /// An operation that needs the values of several threads.
    fn wave(&self, i: InstId, who: &[usize], threads: &mut [Thread]) -> R<()> {
        let args = self.f.args(i);
        let inst = &self.f.insts[i];
        let op = self.num(&threads[who[0]], args[0])? as u32;
        let numbers = |k: usize| -> R<Vec<u64>> {
            who.iter()
                .map(|&w| self.num(&threads[w], args[k]))
                .collect()
        };
        let all = match args.len() {
            1 => Vec::new(),
            _ => numbers(1)?,
        };
        let more = |k: usize| -> R<u64> { Ok(numbers(k)?[0]) };
        let bits = self.bits(inst.ty).unwrap_or(32);
        let is_float = self.is_float(inst.ty);
        let combine = |l: &[u64], kind: u64, sign: u64| -> R<u64> {
            let first = match kind {
                0 => 0,
                1 if is_float => bits_of(bits, 1.0),
                1 => 1,
                _ => *l.first().ok_or("nothing to choose from")?,
            };
            l.iter().try_fold(first, |a, &b| {
                let (x, y) = (number(bits, a), number(bits, b));
                Ok(match (kind, is_float) {
                    (0, true) => bits_of(bits, x + y),
                    (1, true) => bits_of(bits, x * y),
                    (2, true) => bits_of(bits, smaller(x, y)),
                    (3, true) => bits_of(bits, larger(x, y)),
                    (0, _) => wrap(bits, a.wrapping_add(b)),
                    (1, _) => wrap(bits, a.wrapping_mul(b)),
                    (2, _) => change(if sign == 0 { Rmw::Min } else { Rmw::UMin }, bits, a, b),
                    (3, _) => change(if sign == 0 { Rmw::Max } else { Rmw::UMax }, bits, a, b),
                    _ => return Err(format!("the operation {kind} of a wave")),
                })
            })
        };
        let lane = |w: usize| who.iter().position(|&o| o == w);
        let of_lane = |w: usize| -> R<u64> { Ok(all[lane(w).ok_or("no such lane")?]) };
        let mut out: Vec<V> = Vec::new();
        for (k, &w) in who.iter().enumerate() {
            out.push(V::Bits(match op {
                110 => (k == 0) as u64,
                113 => all.iter().any(|&v| v != 0) as u64,
                114 => all.iter().all(|&v| v != 0) as u64,
                115 => all.iter().all(|&v| v == all[0]) as u64,
                116 => {
                    let mut words = vec![0; 4];
                    for (&w, &v) in who.iter().zip(&all) {
                        words[w / 32] |= v << (w % 32);
                    }
                    out.push(V::Many(words));
                    continue;
                }
                117 => of_lane(numbers(2)?[k] as usize)?,
                118 => all[0],
                119 => combine(&all, more(2)?, more(3)?)?,
                120 => {
                    let l = all.iter().copied();
                    match more(2)? {
                        0 => l.fold(wrap(bits, u64::MAX), |a, b| a & b),
                        1 => l.fold(0, |a, b| a | b),
                        _ => l.fold(0, |a, b| a ^ b),
                    }
                }
                121 => combine(&all[..k], more(2)?, more(3)?)?,
                122 => of_lane(w / 4 * 4 + numbers(2)?[k] as usize)?,
                123 => of_lane(w ^ (more(2)? as usize + 1))?,
                135 => all.iter().sum(),
                136 => all[..k].iter().sum(),
                222 => {
                    let near = |o: usize| lane(o).is_some_and(|k| all[k] != 0);
                    let mut votes = (0..4).map(|n| near(w / 4 * 4 + n));
                    match more(2)? {
                        0 => votes.any(|v| v) as u64,
                        _ => votes.all(|v| v) as u64,
                    }
                }
                _ => return Err(format!("the operation {op} of a wave")),
            }));
        }
        for (&w, v) in who.iter().zip(out) {
            threads[w].values[i.index()] = Some(v);
        }
        Ok(())
    }
}

/// What a call leaves behind.
enum Done {
    Value(V),
    Nothing,
    Stop(Stop),
}

fn typed(space: u32, (bits, count): (u32, usize)) -> Shape {
    Shape {
        space,
        stride: bits as usize / 8 * count,
        typed: Some((bits, count)),
    }
}

/// The two words next to a handle in later shader models.
fn properties(space: u32, kind: u64, more: u64) -> Shape {
    let plain = Shape {
        space,
        stride: 1,
        typed: None,
    };
    match kind & 0xff {
        10 => {
            let bits = match more & 0xff {
                2 | 3 | 8 => 16,
                6 | 7 | 10 => 64,
                _ => 32,
            };
            typed(space, (bits, (more >> 8 & 0xff) as usize))
        }
        12 => Shape {
            stride: more as usize,
            ..plain
        },
        // It counts in rows.
        15 => Shape {
            stride: 16,
            ..plain
        },
        _ => plain,
    }
}

/// What lies outside of a buffer reads as zero and is not written.
fn read(b: &Buffer, at: usize, bits: u32) -> u64 {
    let n = bits as usize / 8;
    let mut word = [0; 8];
    if let Some(part) = b.bytes.get(at..at + n) {
        word[..n].copy_from_slice(part);
    }
    u64::from_le_bytes(word)
}

fn write(b: &mut Buffer, at: usize, bits: u32, v: u64) {
    let n = bits as usize / 8;
    if let Some(part) = b.bytes.get_mut(at..at + n) {
        part.copy_from_slice(&v.to_le_bytes()[..n]);
    }
}

fn change(op: Rmw, bits: u32, a: u64, b: u64) -> u64 {
    let (x, y) = (signed(bits, a), signed(bits, b));
    let out = match op {
        Rmw::Xchg => b,
        Rmw::Add => a.wrapping_add(b),
        Rmw::Sub => a.wrapping_sub(b),
        Rmw::And => a & b,
        Rmw::Nand => !(a & b),
        Rmw::Or => a | b,
        Rmw::Xor => a ^ b,
        Rmw::Max => x.max(y) as u64,
        Rmw::Min => x.min(y) as u64,
        Rmw::UMax => a.max(b),
        Rmw::UMin => a.min(b),
    };
    wrap(bits, out)
}

fn float_op(op: Binary, bits: u32, x: f64, y: f64) -> R<u64> {
    // A double has more than twice the digits of the smaller types, so rounding the result a second time changes nothing.
    let out = match op {
        Binary::Add => x + y,
        Binary::Sub => x - y,
        Binary::Mul => x * y,
        Binary::Div => x / y,
        Binary::Rem => x % y,
        op => return Err(format!("{op:?} of floats")),
    };
    Ok(bits_of(bits, out))
}

/// Whether the flags of a calculation promise something that is not true for these numbers.
fn breaks_promise(op: Binary, flags: u8, bits: u32, a: u64, b: u64) -> bool {
    let of = |x: i128, y: i128| match op {
        Binary::Add => Some(x + y),
        Binary::Sub => Some(x - y),
        Binary::Mul => Some(x * y),
        Binary::Shl if y < 64 => Some(x << y),
        _ => None,
    };
    let signed = of(signed(bits, a) as i128, signed(bits, b) as i128);
    let unsigned = of(a as i128, b as i128);
    let end = 1i128 << (bits - 1);
    flags & flag::NSW != 0 && signed.is_some_and(|n| n < -end || n >= end)
        || flags & flag::NUW != 0 && unsigned.is_some_and(|n| n < 0 || n >= 2 * end)
}

fn int_op(op: Binary, bits: u32, a: u64, b: u64) -> R<u64> {
    let (x, y) = (signed(bits, a), signed(bits, b));
    if matches!(op, Binary::UDiv | Binary::Div | Binary::URem | Binary::Rem) && b == 0 {
        return Err("a division by zero".into());
    }
    if matches!(op, Binary::Shl | Binary::LShr | Binary::AShr) && b >= bits as u64 {
        return Err(format!("a shift of {bits} bits by {b}"));
    }
    Ok(match op {
        Binary::Add => a.wrapping_add(b),
        Binary::Sub => a.wrapping_sub(b),
        Binary::Mul => a.wrapping_mul(b),
        Binary::UDiv => a / b,
        Binary::Div => x.wrapping_div(y) as u64,
        Binary::URem => a % b,
        Binary::Rem => x.wrapping_rem(y) as u64,
        Binary::Shl => a << b,
        Binary::LShr => a >> b,
        Binary::AShr => (x >> b) as u64,
        Binary::And => a & b,
        Binary::Or => a | b,
        Binary::Xor => a ^ b,
    })
}

fn convert(op: Cast, from: u32, to: u32, n: u64) -> R<u64> {
    let x = || number(from, n);
    Ok(match op {
        Cast::Trunc | Cast::ZExt | Cast::Bitcast => wrap(to, n),
        Cast::SExt => wrap(to, signed(from, n) as u64),
        // The hardware takes the nearest number that fits, and zero for what is no number.
        Cast::FpToUi => (x() as u64).min(wrap(to, u64::MAX)),
        Cast::FpToSi => {
            let top = wrap(to - 1, u64::MAX) as i64;
            wrap(to, (x() as i64).clamp(-top - 1, top) as u64)
        }
        // On the way through a double, a number of 64 bits would be rounded twice.
        Cast::UiToFp if to == 32 => (n as f32).to_bits() as u64,
        Cast::SiToFp if to == 32 => (signed(from, n) as f32).to_bits() as u64,
        Cast::UiToFp => bits_of(to, n as f64),
        Cast::SiToFp => bits_of(to, signed(from, n) as f64),
        Cast::FpTrunc | Cast::FpExt => bits_of(to, x()),
        op => return Err(format!("{op:?}")),
    })
}

fn compare(p: Pred, bits: u32, a: u64, b: u64) -> bool {
    let (i, j) = (signed(bits, a), signed(bits, b));
    let (x, y) = (number(bits, a), number(bits, b));
    let open = x.is_nan() || y.is_nan();
    match p {
        Pred::False => false,
        Pred::Oeq => x == y,
        Pred::Ogt => x > y,
        Pred::Oge => x >= y,
        Pred::Olt => x < y,
        Pred::Ole => x <= y,
        Pred::One => !open && x != y,
        Pred::Ord => !open,
        Pred::Uno => open,
        Pred::Ueq => open || x == y,
        Pred::FUgt => open || x > y,
        Pred::FUge => open || x >= y,
        Pred::FUlt => open || x < y,
        Pred::FUle => open || x <= y,
        Pred::Une => open || x != y,
        Pred::True => true,
        Pred::Eq => a == b,
        Pred::Ne => a != b,
        Pred::Ugt => a > b,
        Pred::Uge => a >= b,
        Pred::Ult => a < b,
        Pred::Ule => a <= b,
        Pred::Sgt => i > j,
        Pred::Sge => i >= j,
        Pred::Slt => i < j,
        Pred::Sle => i <= j,
    }
}
