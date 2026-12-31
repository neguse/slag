//! A small evaluator, so that tests can compare a program before and after a pass.
//!
//! It keeps undefined values apart from others: a pass may replace what is undefined by anything, but nothing else.

use slag_ir::*;
use std::collections::BTreeMap;

#[derive(Clone, PartialEq, Debug)]
pub enum V {
    Undef,
    /// The bits have the form of [`Scalar::wrap`].
    Num(Scalar, u64),
    /// Components, rows, elements or fields.
    Agg(Vec<V>),
    Ptr(usize, Vec<Step>),
    /// Something that the host binds, by the name of the parameter and the way to it.
    /// Indices are put together to one number, so that a program with separate globals names the same things.
    Res(Place),
    Text(String),
}

#[derive(Clone, PartialEq, Debug)]
pub struct Place {
    pub name: String,
    pub index: u64,
    /// The type of what is there.
    ty: TypeId,
}

/// A step inside a memory cell.
#[derive(Clone, PartialEq, Debug)]
pub enum Step {
    At(u64),
}

#[derive(Debug)]
pub enum Jump {
    Break(InstId, Vec<V>),
    Continue(InstId, Vec<V>),
    Next(InstId, Vec<V>),
    Fallthrough,
    Return(Option<V>),
}

/// Why a run has no result. Programs that end like this are not compared.
#[derive(Clone, PartialEq, Debug)]
pub enum Stop {
    /// Something depends on an undefined value.
    Undefined,
    Fuel,
    Unsupported(String),
    /// The compiler of the target counts on it that this does not happen.
    Lost(String),
}

pub type Out<T> = Result<T, Stop>;

/// Somebody who looks at the operands of every instruction before it runs.
pub type Watch<'a> = &'a dyn Fn(FuncId, InstId, &[V]);

pub struct Eval<'a, P: Expanded> {
    m: &'a Module<P>,
    names: &'a slag_base::Names,
    /// Memory. The first cells belong to the globals.
    cells: Vec<V>,
    /// What the outside sees, in order.
    pub trace: Vec<String>,
    fuel: usize,
    /// The cells of the constant buffers that were used.
    buffers: BTreeMap<(String, u64), usize>,
    /// The language whose compiler gets the program, when what it gets wrong has to be found.
    target: Option<Lang>,
    watch: Option<Watch<'a>>,
}

struct Frame<'a, P: Phase> {
    id: FuncId,
    b: &'a Body<P>,
    values: Vec<V>,
}

/// What can be seen of a run.
#[derive(Debug, Clone)]
pub struct Seen {
    pub result: Option<V>,
    pub globals: BTreeMap<String, V>,
    pub trace: Vec<String>,
}

pub fn zero<P: Expanded>(m: &Module<P>, t: TypeId) -> V {
    fill(m, t, &|s| V::Num(s, 0))
}

pub fn fill<P: Expanded>(m: &Module<P>, t: TypeId, f: &dyn Fn(Scalar) -> V) -> V {
    let many = |t: TypeId, n: usize| V::Agg((0..n).map(|_| fill(m, t, f)).collect());
    match m.ty(t) {
        Type::Scalar(s) => f(s),
        Type::Vector(s, n) => V::Agg((0..n).map(|_| f(s)).collect()),
        Type::Matrix {
            scalar, rows, cols, ..
        } => V::Agg(
            (0..rows)
                .map(|_| {
                    if cols == 1 {
                        f(scalar)
                    } else {
                        V::Agg((0..cols).map(|_| f(scalar)).collect())
                    }
                })
                .collect(),
        ),
        Type::Array { elem, len, .. } => many(elem, len as usize),
        Type::Struct(s) => V::Agg(
            m.structs[s]
                .fields
                .iter()
                .map(|x| fill(m, x.ty, f))
                .collect(),
        ),
        _ => V::Undef,
    }
}

/// Runs a function with these arguments and reports everything that can be seen.
pub fn run<P: Expanded>(
    m: &Module<P>,
    names: &slag_base::Names,
    f: FuncId,
    args: &[V],
    fuel: usize,
) -> Out<Seen> {
    start(None, None, m, names, f, args, fuel)
}

/// Runs a function and stops with [`Stop::Lost`] when the compiler of the target would calculate something else.
pub fn run_for<P: Expanded>(
    target: Option<Lang>,
    m: &Module<P>,
    names: &slag_base::Names,
    f: FuncId,
    args: &[V],
    fuel: usize,
) -> Out<Seen> {
    start(target, None, m, names, f, args, fuel)
}

/// Runs a function and shows the operands of every instruction.
pub fn run_watched<P: Expanded>(
    watch: Watch,
    m: &Module<P>,
    names: &slag_base::Names,
    f: FuncId,
    args: &[V],
    fuel: usize,
) -> Out<Seen> {
    start(None, Some(watch), m, names, f, args, fuel)
}

fn start<P: Expanded>(
    target: Option<Lang>,
    watch: Option<Watch>,
    m: &Module<P>,
    names: &slag_base::Names,
    f: FuncId,
    args: &[V],
    fuel: usize,
) -> Out<Seen> {
    let mut e = Eval {
        m,
        names,
        cells: Vec::new(),
        trace: Vec::new(),
        fuel,
        buffers: BTreeMap::new(),
        target,
        watch,
    };
    for (_, g) in m.globals.iter() {
        let v = match g.init {
            Some(c) => e.constant(c),
            None if g.kind == GlobalKind::Param => e.bound(names.get(g.name), 0, g.ty),
            None => zero(m, g.ty),
        };
        e.cells.push(v);
    }
    let result = e.call(f, args.to_vec())?;
    let mut globals = BTreeMap::new();
    for (id, g) in m.globals.iter() {
        if matches!(
            g.kind,
            GlobalKind::Static | GlobalKind::Shared | GlobalKind::Output
        ) {
            globals.insert(
                names.get(g.name).to_string(),
                e.cells[id.0 as usize].clone(),
            );
        }
    }
    Ok(Seen {
        result,
        globals,
        trace: e.trace,
    })
}

/// Whether `new` is a correct replacement for `old`.
pub fn refines(old: &V, new: &V) -> bool {
    match (old, new) {
        (V::Undef, _) => true,
        (V::Agg(a), V::Agg(b)) if a.len() == b.len() => a.iter().zip(b).all(|(a, b)| refines(a, b)),
        // A struct around something else changes nothing that can be seen.
        (_, V::Agg(b)) if b.len() == 1 => refines(old, &b[0]),
        // Neither does a zero behind a vector of three, nor a number in the place of a truth value.
        (V::Agg(a), V::Agg(b)) if a.len() == 3 && matches!(b[..], [_, _, _, V::Num(_, 0)]) => {
            a.iter().zip(b).all(|(a, b)| refines(a, b))
        }
        (V::Num(Scalar::Bool, a), V::Num(Scalar::U32, b)) => a == b,
        // An undefined whole and a whole of undefined parts say the same.
        (V::Agg(a), V::Undef) => a.iter().all(|a| refines(a, &V::Undef)),
        _ => old == new,
    }
}

pub fn same_run(old: &Seen, new: &Seen) -> bool {
    let results = match (&old.result, &new.result) {
        (Some(a), Some(b)) => refines(a, b),
        (None, None) => true,
        _ => false,
    };
    results
        && old.trace == new.trace
        && old
            .globals
            .iter()
            .all(|(k, v)| new.globals.get(k).is_none_or(|n| refines(v, n)))
}

impl<P: Expanded> Eval<'_, P> {
    /// What the host gives to a parameter: every place in it has a value of its own.
    fn bound(&self, name: &str, index: u64, t: TypeId) -> V {
        match self.m.ty(t) {
            Type::Array { elem, len, .. } => V::Agg(
                (0..len as u64)
                    .map(|i| self.bound(name, index * len as u64 + i, elem))
                    .collect(),
            ),
            Type::Struct(s) => V::Agg(
                self.m.structs[s]
                    .fields
                    .iter()
                    .map(|f| {
                        let field = self.names.get(f.name);
                        let name = match name {
                            // The passes put loose data into these.
                            "globalParams" | "entryPointParams" => field.to_string(),
                            name => format!("{name}.{field}"),
                        };
                        self.bound(&name, index, f.ty)
                    })
                    .collect(),
            ),
            t if t.is_resource() => V::Res(Place {
                name: name.to_string(),
                index,
                ty: match t {
                    Type::ConstantBuffer { elem, .. } | Type::ParameterBlock { elem, .. } => elem,
                    _ => TypeId(0),
                },
            }),
            _ => {
                let mut h = 7 + index;
                for b in name.bytes() {
                    h = h.wrapping_mul(31).wrapping_add(b as u64);
                }
                fill(self.m, t, &|s| {
                    V::Num(
                        s,
                        if s.is_float() {
                            float_bits(s, (h % 64) as f64)
                        } else {
                            s.wrap(h % 64)
                        },
                    )
                })
            }
        }
    }
    fn constant(&self, c: ConstId) -> V {
        match self.m.consts.get(c) {
            Const::Scalar(s, b) => V::Num(*s, *b),
            Const::Composite(_, parts) => V::Agg(parts.iter().map(|&p| self.constant(p)).collect()),
            Const::Zero(t) => zero(self.m, *t),
            Const::Undef(t) => fill(self.m, *t, &|_| V::Undef),
            Const::Global(g) => V::Ptr(g.0 as usize, Vec::new()),
            Const::String(s) => V::Text(self.names.get(*s).to_string()),
            Const::Calc { op, .. } => panic!("{} waits for the host", op.name()),
        }
    }
    fn call(&mut self, f: FuncId, args: Vec<V>) -> Out<Option<V>> {
        let (m, id) = (self.m, f);
        let f = &m.funcs[f];
        let mut frame = Frame {
            id,
            b: &f.body,
            values: vec![V::Undef; f.body.values.len()],
        };
        for ((v, a), p) in f.body.params().iter().zip(args).zip(&f.params) {
            if p.mode == Mode::Out
                && let V::Ptr(cell, path) = &a
                && let Type::Ptr { to, .. } = m.ty(f.body.values[v])
            {
                self.write(*cell, path, fill(m, to, &|_| V::Undef))?;
            }
            frame.values[v.0 as usize] = a;
        }
        match self.region(&mut frame, f.body.root)? {
            Jump::Return(v) => Ok(v),
            j => panic!("{j:?} left the function"),
        }
    }
    fn val(&self, f: &Frame<P>, v: Val) -> V {
        match v.operand::<ConstId>() {
            Operand::Value(v) => f.values[v.0 as usize].clone(),
            Operand::Const(c) => self.constant(c),
        }
    }
    fn vals(&self, f: &Frame<P>, vs: &[Val]) -> Vec<V> {
        vs.iter().map(|&v| self.val(f, v)).collect()
    }
    fn enter(&mut self, f: &mut Frame<P>, r: RegionId, args: Vec<V>) -> Out<Jump> {
        for (v, a) in f.b.regions[r].params.iter().zip(args) {
            f.values[v.0 as usize] = a;
        }
        self.region(f, r)
    }
    fn region(&mut self, f: &mut Frame<P>, r: RegionId) -> Out<Jump> {
        for &id in f.b.insts_of(r) {
            if self.fuel == 0 {
                return Err(Stop::Fuel);
            }
            self.fuel -= 1;
            let i = &f.b.insts[id];
            let args = self.vals(f, f.b.args(id));
            if let Some(watch) = self.watch {
                watch(f.id, id, &args);
            }
            let to = InstId(i.data);
            let results: Vec<V> = match i.op {
                Op::Break => return Ok(Jump::Break(to, args)),
                Op::Continue => return Ok(Jump::Continue(to, args)),
                Op::Next => return Ok(Jump::Next(to, args)),
                Op::Fallthrough => return Ok(Jump::Fallthrough),
                Op::Return => return Ok(Jump::Return(args.into_iter().next())),
                Op::Unreachable => return Err(Stop::Undefined),
                Op::Block | Op::If => {
                    let k = match args.first() {
                        None => 0,
                        Some(V::Num(_, b)) => (*b == 0) as usize,
                        Some(_) => return Err(Stop::Undefined),
                    };
                    match self.region(f, i.regions.at(k))? {
                        Jump::Break(t, vs) if t == id => vs,
                        j => return Ok(j),
                    }
                }
                Op::Switch => {
                    let V::Num(_, x) = args[0] else {
                        return Err(Stop::Undefined);
                    };
                    let cases = f.b.cases_of(id);
                    let hit = cases.iter().position(|c| {
                        f.b.args
                            .slice(c.values)
                            .iter()
                            .any(|&v| matches!(self.val(f, v), V::Num(_, b) if b == x))
                    });
                    let mut k = hit
                        .or_else(|| cases.iter().position(|c| c.default))
                        .expect("a default");
                    loop {
                        match self.region(f, i.regions.at(k))? {
                            Jump::Break(t, vs) if t == id => break vs,
                            Jump::Fallthrough => k += 1,
                            j => return Ok(j),
                        }
                    }
                }
                Op::Loop => {
                    let mut now = args;
                    loop {
                        let step = match self.enter(f, i.regions.at(0), now)? {
                            Jump::Break(t, vs) if t == id => break vs,
                            Jump::Continue(t, vs) if t == id => vs,
                            j => return Ok(j),
                        };
                        now = match self.enter(f, i.regions.at(1), step)? {
                            Jump::Break(t, vs) if t == id => break vs,
                            Jump::Next(t, vs) if t == id => vs,
                            j => return Ok(j),
                        };
                    }
                }
                Op::MatMul => {
                    let ty = |v: Val| match (v.as_value(), v.as_const::<ConstId>()) {
                        (Some(v), _) => self.m.ty(f.b.values[v]),
                        (_, Some(c)) => match self.m.consts.get(c) {
                            Const::Composite(t, _) | Const::Zero(t) | Const::Undef(t) => {
                                self.m.ty(*t)
                            }
                            c => panic!("{c:?} is no factor"),
                        },
                        _ => unreachable!(),
                    };
                    let types = f.b.args(id);
                    let (l, r) = (ty(types[0]), ty(types[1]));
                    vec![self.product((&args[0], l), (&args[1], r))?]
                }
                _ => {
                    if self.target.is_some_and(|l| is_lost(l, i.op, &args)) {
                        let args: Vec<String> = args.iter().map(|v| format!("{v:?}")).collect();
                        let text = format!("{} {}", i.op.name(), args.join(", "));
                        return Err(Stop::Lost(text));
                    }
                    let is_known = f.b.args(id).last().is_some_and(|v| v.is_const());
                    match self.target {
                        // Something else may be chosen instead of it later.
                        Some(l) if !is_known && is_rounded(l, i.op, &args) => vec![V::Undef],
                        _ => {
                            let tys = i.results.iter().map(|v| f.b.values[v]);
                            self.inst(i, &args, &tys.collect::<Vec<_>>())?
                        }
                    }
                }
            };
            for (v, x) in i.results.iter().zip(results) {
                f.values[v.0 as usize] = x;
            }
        }
        panic!("a region without an end")
    }
    fn read(&self, cell: usize, path: &[Step]) -> V {
        let mut v = &self.cells[cell];
        for Step::At(i) in path {
            match v {
                V::Agg(parts) if (*i as usize) < parts.len() => v = &parts[*i as usize],
                _ => return V::Undef,
            }
        }
        v.clone()
    }
    fn write(&mut self, cell: usize, path: &[Step], new: V) -> Out<()> {
        let mut v = &mut self.cells[cell];
        for Step::At(i) in path {
            match v {
                V::Agg(parts) if (*i as usize) < parts.len() => v = &mut parts[*i as usize],
                // Writing outside of a variable is not defined.
                _ => return Err(Stop::Undefined),
            }
        }
        *v = new;
        Ok(())
    }
    fn inst(&mut self, i: &Inst, a: &[V], tys: &[TypeId]) -> Out<Vec<V>> {
        let index = |v: &V| match v {
            V::Num(_, b) => Ok(*b),
            _ => Err(Stop::Undefined),
        };
        let one = |v: V| Ok(vec![v]);
        let ptr = |v: &V| match v {
            V::Ptr(c, p) => Ok((*c, p.clone())),
            _ => Err(Stop::Undefined),
        };
        let with = |v: &V, i: u64, new: V| match v {
            V::Agg(p) => {
                let mut p = p.clone();
                if let Some(x) = p.get_mut(i as usize) {
                    *x = new;
                }
                V::Agg(p)
            }
            _ => v.clone(),
        };
        match i.op {
            Op::Var => {
                let Type::Ptr { to, .. } = self.m.ty(tys[0]) else {
                    panic!()
                };
                self.cells.push(fill(self.m, to, &|_| V::Undef));
                one(V::Ptr(self.cells.len() - 1, Vec::new()))
            }
            Op::Load => {
                let (c, p) = ptr(&a[0])?;
                one(self.read(c, &p))
            }
            Op::Store => {
                let (c, p) = ptr(&a[0])?;
                self.write(c, &p, a[1].clone())?;
                Ok(Vec::new())
            }
            Op::StoreSwizzle => {
                let (c, p) = ptr(&a[0])?;
                let s = Swizzle(i.data);
                for (k, at) in s.iter().enumerate() {
                    let mut p = p.clone();
                    p.push(Step::At(at as u64));
                    let v = if s.len() == 1 {
                        a[1].clone()
                    } else {
                        part(&a[1], k as u64)
                    };
                    self.write(c, &p, v)?;
                }
                Ok(Vec::new())
            }
            Op::FieldPtr | Op::ElemPtr => {
                let (c, mut p) = ptr(&a[0])?;
                p.push(Step::At(if i.op == Op::FieldPtr {
                    i.data as u64
                } else {
                    index(&a[1])?
                }));
                one(V::Ptr(c, p))
            }
            Op::ConstPtr => {
                let V::Res(p) = &a[0] else {
                    return Err(Stop::Undefined);
                };
                let key = (p.name.clone(), p.index);
                let cell = match self.buffers.get(&key) {
                    Some(c) => *c,
                    None => {
                        self.cells.push(self.bound(&p.name, p.index, p.ty));
                        self.buffers.insert(key, self.cells.len() - 1);
                        self.cells.len() - 1
                    }
                };
                one(V::Ptr(cell, Vec::new()))
            }
            Op::NonUniform => one(a[0].clone()),
            Op::Make => {
                if let Type::Vector(..) = self.m.ty(tys[0]) {
                    let mut all = Vec::new();
                    for x in a {
                        match x {
                            V::Agg(p) => all.extend(p.iter().cloned()),
                            x => all.push(x.clone()),
                        }
                    }
                    return one(V::Agg(all));
                }
                one(V::Agg(a.to_vec()))
            }
            Op::Splat => {
                let x = a[0].clone();
                if let Type::Array { len, .. } = self.m.ty(tys[0]) {
                    return one(V::Agg(vec![x; len as usize]));
                }
                one(fill(self.m, tys[0], &|_| x.clone()))
            }
            Op::Field => one(part(&a[0], i.data as u64)),
            Op::Elem => one(part(&a[0], index(&a[1])?)),
            Op::WithField => one(with(&a[0], i.data as u64, a[1].clone())),
            Op::WithElem => one(with(&a[0], index(&a[1])?, a[2].clone())),
            Op::Swizzle => {
                let s = Swizzle(i.data);
                let v: Vec<V> = s.iter().map(|c| part(&a[0], c as u64)).collect();
                one(if v.len() == 1 {
                    v[0].clone()
                } else {
                    V::Agg(v)
                })
            }
            Op::WithSwizzle => {
                let s = Swizzle(i.data);
                let mut v = a[0].clone();
                for (k, c) in s.iter().enumerate() {
                    let new = if s.len() == 1 {
                        a[1].clone()
                    } else {
                        part(&a[1], k as u64)
                    };
                    v = with(&v, c as u64, new);
                }
                one(v)
            }
            Op::Select => match &a[0] {
                V::Agg(c) => {
                    let mut out = Vec::new();
                    for (k, c) in c.iter().enumerate() {
                        out.push(match c {
                            V::Num(_, b) => part(&a[2 - (*b != 0) as usize], k as u64),
                            _ => V::Undef,
                        });
                    }
                    one(V::Agg(out))
                }
                V::Num(_, b) => one(a[2 - (*b != 0) as usize].clone()),
                // What a pass has written for a division chooses even where nobody needs the result.
                _ if self.target.is_some() => one(V::Undef),
                // As for a branch.
                _ => Err(Stop::Undefined),
            },
            Op::Any | Op::All => {
                let V::Agg(p) = &a[0] else {
                    return one(a[0].clone());
                };
                if p.contains(&V::Undef) {
                    return one(V::Undef);
                }
                let on = |v: &V| matches!(v, V::Num(_, b) if *b != 0);
                let r = if i.op == Op::Any {
                    p.iter().any(on)
                } else {
                    p.iter().all(on)
                };
                one(V::Num(Scalar::Bool, r as u64))
            }
            Op::Call => {
                let r = self.call(FuncId(i.data), a.to_vec())?;
                Ok(r.into_iter().collect())
            }
            Op::Printf | Op::Discard | Op::Barrier | Op::TexStore | Op::ByteStore => {
                self.trace
                    .push(format!("{} {} {}", i.op.name(), i.data, seen(a)));
                Ok(Vec::new())
            }
            // What comes out of a resource depends on which one it is and on the operands.
            Op::TexSample
            | Op::TexLoad
            | Op::TexGather
            | Op::TexSize
            | Op::BufLen
            | Op::ByteLoad => {
                let text = format!("{} {} {}", i.op.name(), i.data, seen(a));
                if text.contains("Undef") {
                    return Err(Stop::Undefined);
                }
                let mut h = 1469598103934665603u64;
                for b in text.bytes() {
                    h = (h ^ b as u64).wrapping_mul(1099511628211);
                }
                let v = |t: TypeId| {
                    let k = std::cell::Cell::new(h);
                    fill(self.m, t, &|s| {
                        k.set(k.get().rotate_left(13).wrapping_mul(5));
                        let n = k.get() % 100;
                        V::Num(
                            s,
                            if s.is_float() {
                                float_bits(s, n as f64)
                            } else {
                                s.wrap(n)
                            },
                        )
                    })
                };
                Ok(tys.iter().map(|&t| v(t)).collect())
            }
            Op::Dot => {
                let mul = self.elementwise(Op::Mul, &a[..2])?;
                let V::Agg(p) = mul else {
                    return one(mul);
                };
                let mut sum = p[0].clone();
                for x in &p[1..] {
                    sum = self.elementwise(Op::Add, &[sum, x.clone()])?;
                }
                one(sum)
            }
            Op::Transpose => {
                let V::Agg(rows) = &a[0] else {
                    return one(V::Undef);
                };
                let n = match &rows[0] {
                    V::Agg(r) => r.len(),
                    _ => 1,
                };
                one(V::Agg(
                    (0..n)
                        .map(|c| V::Agg(rows.iter().map(|r| part(r, c as u64)).collect()))
                        .collect(),
                ))
            }
            Op::Cast | Op::BitCast => {
                let to = self.m.ty(tys[0]).scalar().expect("numbers");
                if i.op == Op::Cast {
                    return one(map(&a[0], &|s, b| V::Num(to, cast(s, to, b))));
                }
                let mut bits: Vec<Option<bool>> = Vec::new();
                for x in leaves(&a[0]) {
                    let V::Num(s, b) = x else {
                        return one(V::Undef);
                    };
                    bits.extend((0..s.bits()).map(|k| Some(b >> k & 1 != 0)));
                }
                let mut parts: Vec<V> = bits
                    .chunks(to.bits() as usize)
                    .map(|c| {
                        let n = c
                            .iter()
                            .enumerate()
                            .fold(0, |n, (k, b)| n | (b.unwrap() as u64) << k);
                        V::Num(to, to.wrap(n))
                    })
                    .collect();
                one(if parts.len() == 1 {
                    parts.remove(0)
                } else {
                    V::Agg(parts)
                })
            }
            Op::MulWide => {
                let f = |high: bool| {
                    zip(&a[0], &a[1], &|s, x, y| {
                        let p = if s.is_signed() {
                            (x as i64 as i128 * y as i64 as i128) as u128
                        } else {
                            x as u128 * y as u128
                        };
                        V::Num(s, s.wrap((p >> if high { s.bits() } else { 0 }) as u64))
                    })
                };
                Ok(vec![f(false), f(true)])
            }
            _ => {
                let v = self.elementwise(i.op, a)?;
                let to = self.m.ty(tys[0]).scalar();
                one(match to {
                    // The result of counting bits may have another type than the operand.
                    Some(to) => map(&v, &|s, b| {
                        if s == to {
                            V::Num(s, b)
                        } else {
                            V::Num(to, to.wrap(b))
                        }
                    }),
                    None => v,
                })
            }
        }
    }
    /// A vector on the left is a row, and one on the right is a column.
    fn product(&self, l: (&V, Type), r: (&V, Type)) -> Out<V> {
        let size = |t: Type| match t {
            Type::Matrix { rows, cols, .. } => (rows as u64, cols as u64),
            t => (1, t.width().unwrap() as u64),
        };
        let at = |(v, t): (&V, Type), i: u64, k: u64| match t {
            // The row of a matrix with one column is a number.
            Type::Matrix { cols: 1, .. } => part(v, i),
            Type::Matrix { .. } => part(&part(v, i), k),
            _ => part(v, k),
        };
        let inner = size(l.1).1;
        let entry = |i: u64, j: u64| {
            let mut sum = None;
            for k in 0..inner {
                let y = match r.1 {
                    Type::Matrix { .. } => at(r, k, j),
                    _ => part(r.0, k),
                };
                let p = self.elementwise(Op::Mul, &[at(l, i, k), y])?;
                sum = Some(match sum {
                    None => p,
                    Some(s) => self.elementwise(Op::Add, &[s, p])?,
                });
            }
            Ok(sum.expect("a factor is not empty"))
        };
        let (rows, cols) = (size(l.1).0, size(r.1).1);
        let line = |n: u64, f: &dyn Fn(u64) -> Out<V>| -> Out<V> {
            let mut all = (0..n).map(f).collect::<Out<Vec<V>>>()?;
            Ok(match n {
                1 => all.remove(0),
                _ => V::Agg(all),
            })
        };
        match (l.1, r.1) {
            (Type::Matrix { .. }, Type::Matrix { .. }) => (0..rows)
                .map(|i| line(cols, &|j| entry(i, j)))
                .collect::<Out<Vec<V>>>()
                .map(V::Agg),
            (Type::Matrix { .. }, _) => line(rows, &|i| entry(i, 0)),
            _ => line(cols, &|j| entry(0, j)),
        }
    }
    fn elementwise(&self, op: Op, a: &[V]) -> Out<V> {
        if a.iter().any(|x| matches!(x, V::Agg(_))) {
            let n = a
                .iter()
                .find_map(|x| match x {
                    V::Agg(p) => Some(p.len()),
                    _ => None,
                })
                .unwrap();
            let mut out = Vec::new();
            for k in 0..n {
                let xs: Vec<V> = a
                    .iter()
                    .map(|x| match x {
                        V::Agg(p) => p[k].clone(),
                        x => x.clone(),
                    })
                    .collect();
                out.push(self.elementwise(op, &xs)?);
            }
            return Ok(V::Agg(out));
        }
        let mut xs = Vec::new();
        for x in a {
            match x {
                V::Num(s, b) => xs.push((*s, *b)),
                _ => return Ok(V::Undef),
            }
        }
        scalar(op, &xs)
    }
}

/// The integers in some operands, if they have nothing else.
fn integers(args: &[V]) -> Option<Vec<Vec<(Scalar, i128)>>> {
    let number = |v: &V| match v {
        V::Num(s, b) if s.is_signed() => Some((*s, *b as i64 as i128)),
        V::Num(s, b) if s.is_unsigned() => Some((*s, *b as i128)),
        _ => None,
    };
    let all = |v: &V| leaves(v).iter().map(number).collect();
    args.iter().map(all).collect()
}

/// Whether Metal's compiler divides this wrongly when it finds out what is divided.
///
/// It rounds a number just below 2 to the 32nd, and divides with 64 bits only where a number needs them.
fn is_rounded(lang: Lang, op: Op, args: &[V]) -> bool {
    if !matches!(op, Op::Div | Op::Rem) || lang == Lang::Hlsl {
        return false;
    }
    let Some(of) = integers(args) else {
        return false;
    };
    let divides = |(&(s, a), &(_, b)): (&(Scalar, i128), &(Scalar, i128))| {
        let is_large = (0xffff_ff80..=0xffff_ffff).contains(&a.abs());
        let exists = lang != Lang::Wgsl || s.bits() <= 32;
        is_large && exists && s != Scalar::I32 && b.abs() <= 0xffff_ffff
    };
    of[0].iter().zip(&of[1]).any(divides)
}

/// Whether a signed number gets too large, which the languages that come from C++ do not allow.
fn is_lost(lang: Lang, op: Op, args: &[V]) -> bool {
    let Some(of) = integers(args) else {
        return false;
    };
    let becomes_metal = matches!(lang, Lang::Metal | Lang::Spirv | Lang::Glsl);
    let is_asked = match op {
        Op::Add | Op::Sub | Op::Mul | Op::Neg => becomes_metal || lang == Lang::Hlsl,
        Op::Mad => becomes_metal,
        Op::Dot => becomes_metal || lang == Lang::Wgsl,
        _ => return false,
    };
    let s = of[0][0].0;
    let is_single = op == Op::Dot || of[0].len() == 1;
    let is_int = match s {
        Scalar::I32 => true,
        Scalar::I64 => lang != Lang::Wgsl,
        // C++ makes these larger first, and HLSL does not.
        Scalar::I16 => lang == Lang::Hlsl,
        _ => false,
    };
    if !is_asked || !is_single || !is_int {
        return false;
    }
    let n = |k: usize| of[k][0].1;
    // Everything that is there on the way to the result.
    let steps = match op {
        Op::Neg => vec![-n(0)],
        Op::Add => vec![n(0) + n(1)],
        Op::Sub => vec![n(0) - n(1)],
        Op::Mul => vec![n(0) * n(1)],
        Op::Mad => vec![n(0) * n(1), n(0) * n(1) + n(2)],
        _ => {
            let mut sum = 0;
            let mut steps = Vec::new();
            for (a, b) in of[0].iter().zip(&of[1]) {
                sum += a.1 * b.1;
                steps.extend([a.1 * b.1, sum]);
            }
            steps
        }
    };
    let half = 1 << (s.bits() - 1);
    steps.iter().any(|&x: &i128| x < -half || x >= half)
}

fn part(v: &V, i: u64) -> V {
    match v {
        V::Agg(p) => p.get(i as usize).cloned().unwrap_or(V::Undef),
        V::Num(..) if i == 0 => v.clone(),
        _ => V::Undef,
    }
}

/// Operands as text, without the types that the evaluator remembers for itself.
fn seen(a: &[V]) -> String {
    let one = |v: &V| match v {
        V::Res(p) => format!("{}[{}]", p.name, p.index),
        v => format!("{v:?}"),
    };
    a.iter().map(one).collect::<Vec<_>>().join(" ")
}

pub fn leaves(v: &V) -> Vec<V> {
    match v {
        V::Agg(p) => p.iter().flat_map(leaves).collect(),
        v => vec![v.clone()],
    }
}

fn map(v: &V, f: &dyn Fn(Scalar, u64) -> V) -> V {
    match v {
        V::Num(s, b) => f(*s, *b),
        V::Agg(p) => V::Agg(p.iter().map(|x| map(x, f)).collect()),
        v => v.clone(),
    }
}

fn zip(a: &V, b: &V, f: &dyn Fn(Scalar, u64, u64) -> V) -> V {
    match (a, b) {
        (V::Num(s, x), V::Num(_, y)) => f(*s, *x, *y),
        (V::Agg(p), V::Agg(q)) => V::Agg(p.iter().zip(q).map(|(x, y)| zip(x, y, f)).collect()),
        _ => V::Undef,
    }
}

pub fn float_bits(s: Scalar, x: f64) -> u64 {
    match s {
        Scalar::F16 => slag_base::float::to_f16_bits(x) as u64,
        Scalar::F32 => (x as f32).to_bits() as u64,
        _ => x.to_bits(),
    }
}

pub fn float_of(s: Scalar, b: u64) -> f64 {
    match s {
        Scalar::F16 => slag_base::float::from_f16_bits(b as u16) as f64,
        Scalar::F32 => f32::from_bits(b as u32) as f64,
        _ => f64::from_bits(b),
    }
}

pub fn cast(s: Scalar, to: Scalar, b: u64) -> u64 {
    if s == to {
        return b;
    }
    if s.is_float() {
        let x = float_of(s, b);
        return match to {
            Scalar::Bool => (x != 0.0) as u64,
            t if t.is_float() => float_bits(t, x),
            t if t.is_signed() => {
                let max = (1i128 << (t.bits() - 1)) - 1;
                t.wrap((x as i128).clamp(-max - 1, max) as u64)
            }
            t => t.wrap((x as u128).min((1u128 << t.bits()) - 1) as u64),
        };
    }
    if to.is_float() {
        return match (to, s.is_signed()) {
            (Scalar::F32, true) => (b as i64 as f32).to_bits() as u64,
            (Scalar::F32, false) => (b as f32).to_bits() as u64,
            (t, true) => float_bits(t, b as i64 as f64),
            (t, false) => float_bits(t, b as f64),
        };
    }
    to.wrap(b)
}

fn scalar(op: Op, a: &[(Scalar, u64)]) -> Out<V> {
    let s = a[0].0;
    let bool_ = |b: bool| Ok(V::Num(Scalar::Bool, b as u64));
    if s.is_float() && !matches!(op, Op::Ldexp) {
        let x: Vec<f64> = a.iter().map(|(s, b)| float_of(*s, *b)).collect();
        let y = |i: usize| x[i];
        let r = match op {
            Op::Eq => return bool_(y(0) == y(1)),
            Op::Ne => return bool_(y(0) != y(1)),
            Op::Lt => return bool_(y(0) < y(1)),
            Op::Le => return bool_(y(0) <= y(1)),
            Op::Gt => return bool_(y(0) > y(1)),
            Op::Ge => return bool_(y(0) >= y(1)),
            Op::IsNan => return bool_(y(0).is_nan()),
            Op::IsInf => return bool_(y(0).is_infinite()),
            Op::IsFinite => return bool_(y(0).is_finite()),
            Op::Neg => -y(0),
            Op::Add => y(0) + y(1),
            Op::Sub => y(0) - y(1),
            Op::Mul => y(0) * y(1),
            Op::Div => y(0) / y(1),
            Op::Rem => y(0) % y(1),
            Op::Abs => y(0).abs(),
            Op::Sign => (y(0) > 0.0) as u32 as f64 - (y(0) < 0.0) as u32 as f64,
            Op::Floor => y(0).floor(),
            Op::Ceil => y(0).ceil(),
            Op::Trunc => y(0).trunc(),
            Op::Round => y(0).round_ties_even(),
            Op::Frac => y(0) - y(0).floor(),
            // A NaN becomes 0.
            Op::Saturate if y(0) > 0.0 => y(0).min(1.0),
            Op::Saturate => 0.0,
            Op::Min => y(0).min(y(1)),
            Op::Max => y(0).max(y(1)),
            Op::Step => (y(1) >= y(0)) as u32 as f64,
            Op::Clamp => y(0).max(y(1)).min(y(2)),
            Op::Sin => y(0).sin(),
            Op::Cos => y(0).cos(),
            Op::Exp => y(0).exp(),
            Op::Log => y(0).ln(),
            Op::Sqrt => y(0).sqrt(),
            Op::Pow => y(0).powf(y(1)),
            Op::Lerp => y(0) + (y(1) - y(0)) * y(2),
            Op::Mad | Op::Fma => y(0) * y(1) + y(2),
            _ => return Err(Stop::Unsupported(op.name().to_string())),
        };
        return Ok(V::Num(s, float_bits(s, r)));
    }
    let x = a[0].1;
    let y = a.get(1).map_or(0, |v| v.1);
    let z = a.get(2).map_or(0, |v| v.1);
    let bits = s.bits() as u64;
    let less = |a: u64, b: u64| {
        if s.is_signed() {
            (a as i64) < b as i64
        } else {
            a < b
        }
    };
    let mask = if bits == 64 {
        u64::MAX
    } else {
        (1u64 << bits) - 1
    };
    let r = match op {
        Op::Neg => (x as i64).wrapping_neg() as u64,
        Op::Add => x.wrapping_add(y),
        Op::Sub => x.wrapping_sub(y),
        Op::Mul => x.wrapping_mul(y),
        Op::Div | Op::Rem if y == 0 => return Ok(V::Undef),
        Op::Div if s.is_signed() => (x as i64).wrapping_div(y as i64) as u64,
        Op::Rem if s.is_signed() => (x as i64).wrapping_rem(y as i64) as u64,
        Op::Div => x / y,
        Op::Rem => x % y,
        Op::BitNot => !x,
        Op::BitAnd | Op::And => x & y,
        Op::BitOr | Op::Or => x | y,
        Op::BitXor => x ^ y,
        Op::Not => (x == 0) as u64,
        Op::Shl => x << (y % bits),
        Op::Shr if s.is_signed() => ((x as i64) >> (y % bits)) as u64,
        Op::Shr => x >> (y % bits),
        Op::Eq => return bool_(x == y),
        Op::Ne => return bool_(x != y),
        Op::Lt => return bool_(less(x, y)),
        Op::Le => return bool_(!less(y, x)),
        Op::Gt => return bool_(less(y, x)),
        Op::Ge => return bool_(!less(x, y)),
        Op::Abs => (x as i64).wrapping_abs() as u64,
        Op::Sign => (x as i64).signum() as u64,
        Op::Min => {
            if less(y, x) {
                y
            } else {
                x
            }
        }
        Op::Max => {
            if less(x, y) {
                y
            } else {
                x
            }
        }
        Op::Clamp => {
            let x = if less(x, y) { y } else { x };
            if less(z, x) { z } else { x }
        }
        Op::Mad => x.wrapping_mul(y).wrapping_add(z),
        Op::CountBits => (x & mask).count_ones() as u64,
        Op::ReverseBits => (0..bits).fold(0, |r, k| r | (x >> k & 1) << (bits - 1 - k)),
        Op::FirstBitLow => (0..bits).find(|k| x >> k & 1 == 1).unwrap_or(u64::MAX),
        Op::FirstBitHigh => {
            let x = if s.is_signed() && (x as i64) < 0 {
                !x
            } else {
                x
            };
            (0..bits)
                .rev()
                .find(|k| x >> k & 1 == 1)
                .unwrap_or(u64::MAX)
        }
        Op::BitFieldExtract => {
            if y + z > bits {
                return Ok(V::Undef);
            }
            if z == 0 {
                0
            } else {
                let v = (x & mask) >> y & (u64::MAX >> (64 - z));
                if s.is_signed() && v >> (z - 1) & 1 == 1 {
                    v | u64::MAX.checked_shl(z as u32).unwrap_or(0)
                } else {
                    v
                }
            }
        }
        Op::BitFieldInsert => {
            let n = a[3].1;
            if z + n > bits {
                return Ok(V::Undef);
            }
            let m = if n == 0 {
                0
            } else {
                (u64::MAX >> (64 - n)) << z
            };
            x & !m | (y << (z % 64)) & m
        }
        _ => return Err(Stop::Unsupported(op.name().to_string())),
    };
    Ok(V::Num(s, s.wrap(r)))
}
