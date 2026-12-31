//! Functions with loops that hand on what their rounds make.
//!
//! Every thread does the same in them. All numbers are small and whole, so floats are exact.

use super::caller::{self, Run};
use super::eval::{self, V};
use super::random::{self, Rng};
use slag_base::Names;
use slag_ir::*;

/// How many functions a shader calls.
const FUNCTIONS: usize = 4;
/// How often it calls each of them.
const RUNS: usize = 2;

/// A module with one function.
pub fn module(seed: u64, names: &mut Names) -> Module<Mono> {
    super::chosen(names, |names| functions(seed, 1, names))
}

/// A compute shader that calls a few such functions. Only the host knows the arguments.
pub fn shader(seed: u64, names: &mut Names) -> Module<Mono> {
    super::chosen(names, |names| with_runs(seed, names))
}

fn with_runs(seed: u64, names: &mut Names) -> Module<Mono> {
    let m = functions(seed, FUNCTIONS, names);
    let mut r = Rng::new(seed ^ 0x5555);
    let mut runs = Vec::new();
    for f in m.funcs.ids() {
        for _ in 0..RUNS {
            runs.push(Run {
                f,
                args: arguments(&m, f, &mut r),
                is_hidden: true,
            });
        }
    }
    caller::shader(m, &runs, names)
}

pub fn arguments(m: &Module<Mono>, f: FuncId, r: &mut Rng) -> Vec<V> {
    let of = m.funcs[f].body.params().iter();
    of.map(|_| V::Num(Scalar::I32, r.below(9) as u64)).collect()
}

fn functions(seed: u64, count: usize, names: &mut Names) -> Module<Mono> {
    let mut m: Module<Mono> = Module::new();
    let int = m.types.scalar(Scalar::I32);
    let all = m.types.array(int, 8);
    let out = m.globals.push(Global {
        ty: all,
        init: Some(m.consts.add(Const::Zero(all))),
        ..random::global(names.add("out"), all, GlobalKind::Static, Space::Private)
    });
    let out = m.global_addr(out);
    let mut r = Rng::new(seed);
    // Some machines have only one size of numbers.
    let is_plain = r.chance(50);
    for k in 0..count {
        let mut l = Loops {
            b: Builder::new(&[int; 4]),
            // Most of what a function calculates with has one type.
            main: scalar(&mut r, is_plain),
            is_plain,
            r,
            m,
            out,
            args: Vec::new(),
            kept: Vec::new(),
        };
        l.function();
        let param = |k| Param {
            name: names.add(&format!("p{k}")),
            ..Param::default()
        };
        let params = (0..4).map(param).collect();
        l.m.funcs.push(Func {
            library: false,
            name: names.add(&format!("f{k}")),
            params,
            result: int,
            result_io: None,
            body: l.b.finish(),
            inline: Inline::Free,
            span: slag_base::Span::NONE,
        });
        (m, r) = (l.m, l.r);
    }
    m
}

fn scalar(r: &mut Rng, is_plain: bool) -> Scalar {
    use Scalar::*;
    match is_plain || r.chance(40) {
        true => r.one(&[I32, I32, U32, F32, F32]),
        false => r.one(&[I16, U16, I8, U8, F16, F16]),
    }
}

struct Loops {
    r: Rng,
    m: Module<Mono>,
    b: Builder<Mono>,
    main: Scalar,
    is_plain: bool,
    out: Val,
    args: Vec<Val>,
    /// What the function leaves in the end.
    kept: Vec<(Val, Scalar)>,
}

impl Loops {
    fn function(&mut self) {
        self.args = (0..4).map(|k| self.b.param(k)).collect();
        for _ in 0..1 + self.r.below(3) {
            let s = self.scalar();
            let v = self.start(s);
            self.kept.push((v, s));
        }
        for _ in 0..1 + self.r.below(2) {
            self.kept = self.repeat(self.kept.clone());
        }
        let int = self.m.types.scalar(Scalar::I32);
        let to = self.m.types.ptr(int, Space::Private);
        let mut last = self.m.int(0);
        for (k, (v, s)) in self.kept.clone().into_iter().enumerate() {
            last = self.cast(v, s, Scalar::I32);
            let k = self.m.uint(k as u32);
            let at = self.b.val(Op::ElemPtr, 0, &[self.out, k], to);
            self.b.emit(Op::Store, 0, &[at, last], &[]);
        }
        self.b.emit(Op::Return, 0, &[last], &[]);
    }

    fn scalar(&mut self) -> Scalar {
        match self.r.chance(75) {
            true => self.main,
            false => scalar(&mut self.r, self.is_plain),
        }
    }
    fn op(&mut self, op: Op, args: &[Val], s: Scalar) -> Val {
        let ty = self.m.types.scalar(s);
        self.b.val(op, 0, args, ty)
    }
    fn number(&mut self, n: u32, s: Scalar) -> Val {
        let bits = eval::cast(Scalar::I32, s, n as u64);
        self.m.scalar_const(s, bits)
    }
    fn small(&mut self, s: Scalar) -> Val {
        let n = self.r.one(&[0, 1, 1, 2, 3, 5, 7]);
        self.number(n, s)
    }
    /// Small integers are too small for what floats can hold, so these go through `int`.
    fn cast(&mut self, v: Val, from: Scalar, to: Scalar) -> Val {
        if from == to {
            return v;
        }
        let through = from.is_float() && to != Scalar::I32;
        let v = match through && to.is_int() {
            true => self.op(Op::Cast, &[v], Scalar::I32),
            false => v,
        };
        self.op(Op::Cast, &[v], to)
    }
    fn start(&mut self, s: Scalar) -> Val {
        if self.r.chance(50) {
            return self.small(s);
        }
        let v = self.r.one(&self.args);
        self.cast(v, Scalar::I32, s)
    }

    /// A loop that changes these variables. Gives what is in them afterwards.
    fn repeat(&mut self, kept: Vec<(Val, Scalar)>) -> Vec<(Val, Scalar)> {
        let zero = self.m.uint(0);
        // What counts the rounds, and what gets more with each of them.
        let mut first = vec![(zero, Scalar::U32)];
        for _ in 0..1 + self.r.below(2) {
            let s = self.scalar();
            let v = self.start(s);
            first.push((v, s));
        }
        let counts = first.len();
        first.extend(kept.iter().copied());
        let [params, results] = [&first, &kept]
            .map(|all| -> Vec<TypeId> { all.iter().map(|v| self.m.types.scalar(v.1)).collect() });
        let starts: Vec<Val> = first.iter().map(|v| v.0).collect();
        let id = self.b.begin(Op::Loop, 0, &starts, 2, &results);
        let ps = self.b.open(id, 0, &params).iter().map(Val::value);
        let mut now: Vec<(Val, Scalar)> = ps.zip(first.iter().map(|v| v.1)).collect();
        let rounds = match self.r.chance(50) {
            true => {
                let n = self.r.one(&[2, 3, 4, 5, 8, 12, 20, 40]);
                self.m.uint(n)
            }
            false => {
                // The compilers replace some loops by what comes out of them, which depends on the exact number.
                let (n, more) = (self.r.one(&self.args), self.r.below(3) as u32);
                let more = self.m.uint(more);
                let n = self.op(Op::Cast, &[n], Scalar::U32);
                self.op(Op::Add, &[n, more], Scalar::U32)
            }
        };
        let bool_ = self.m.types.scalar(Scalar::Bool);
        // Not every loop asks first whether it is over.
        let (statements, asks) = (2 + self.r.below(5), self.r.chance(15));
        let last = if asks { self.r.below(statements) } else { 0 };
        let old = now[1..counts].to_vec();
        let steps: Vec<Val> = old.iter().map(|&(v, s)| self.step(v, s)).collect();
        for k in 0..statements {
            if k == last {
                let is_over = self.b.val(Op::Ge, 0, &[now[0].0, rounds], bool_);
                self.leave(id, is_over, &now[counts..]);
            }
            match self.r.below(5) {
                0 => {
                    let c = self.condition(&now[..counts]);
                    self.leave(id, c, &now[counts..]);
                }
                _ => self.assign(&mut now, counts),
            }
        }
        let one = self.m.uint(1);
        now[0].0 = self.op(Op::Add, &[now[0].0, one], Scalar::U32);
        for (v, step) in now[1..counts].iter_mut().zip(steps) {
            v.0 = step;
        }
        let next: Vec<Val> = now.iter().map(|v| v.0).collect();
        self.b.jump(Op::Continue, id, &next);
        self.b.close();
        let next = self.b.open(id, 1, &params);
        let next: Vec<Val> = next.iter().map(Val::value).collect();
        self.b.jump(Op::Next, id, &next);
        self.b.close();
        let kept = kept.into_iter().enumerate();
        kept.map(|(k, (_, s))| (self.b.result(id, k), s)).collect()
    }
    fn step(&mut self, v: Val, s: Scalar) -> Val {
        let n = match self.r.chance(70) {
            true => {
                let n = self.r.one(&[1, 2, 3]);
                self.number(n, s)
            }
            false => self.start(s),
        };
        self.op(Op::Add, &[v, n], s)
    }

    /// Something about the numbers that change from round to round, or about those that do not. It is true now and then.
    fn condition(&mut self, counts: &[(Val, Scalar)]) -> Val {
        let (v, s) = match self.r.chance(50) {
            true => (self.r.one(&self.args), Scalar::I32),
            false => self.r.one(counts),
        };
        let n = self.r.one(&[3, 6, 7, 57, 99]);
        let n = self.number(n, s);
        let op = self.r.one(&[Op::Eq, Op::Eq, Op::Gt, Op::Lt, Op::Ne]);
        let bool_ = self.m.types.scalar(Scalar::Bool);
        let c = self.b.val(op, 0, &[v, n], bool_);
        match self.r.chance(25) {
            true => {
                let other = self.condition(counts);
                let op = self.r.one(&[Op::Or, Op::And]);
                self.b.val(op, 0, &[c, other], bool_)
            }
            false => c,
        }
    }
    /// Leaves a loop when a condition is true.
    fn leave(&mut self, id: InstId, c: Val, kept: &[(Val, Scalar)]) {
        let test = self.b.begin(Op::If, 0, &[c], 2, &[]);
        self.b.open(test, 0, &[]);
        let kept: Vec<Val> = kept.iter().map(|v| v.0).collect();
        self.b.jump(Op::Break, id, &kept);
        self.b.close();
        self.b.open(test, 1, &[]);
        self.b.jump(Op::Break, test, &[]);
        self.b.close();
    }

    /// Puts something new into one of the variables behind the first `counts`.
    fn assign(&mut self, now: &mut [(Val, Scalar)], counts: usize) {
        let to = counts + self.r.below(now.len() - counts);
        // Most of it comes from what changes with each round.
        let from = if self.r.chance(75) { counts } else { now.len() };
        let ((v, from), s) = (self.r.one(&now[..from]), now[to].1);
        let n = self.small(from);
        let v = match self.r.below(4) {
            0 | 1 => v,
            2 if from.is_int() => self.op(Op::BitXor, &[v, n], from),
            _ => self.op(Op::Add, &[v, n], from),
        };
        let mut v = self.cast(v, from, s);
        if self.r.chance(15) {
            v = self.op(Op::Add, &[now[to].0, v], s);
        }
        if self.r.chance(20) {
            let c = self.condition(&now[..counts]);
            v = self.op(Op::Select, &[c, v, now[to].0], s);
        }
        now[to].0 = v;
    }
}
