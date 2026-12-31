//! Small programs that calculate with numbers near the ends of their types.
//!
//! The conditions in them speak of the same numbers, so it often depends on a single number whether a calculation gets too large.

use super::caller::{self, Run};
use super::eval::{self, Seen, V, leaves};
use super::random::{self, Rng};
use slag_base::Names;
use slag_ir::*;

pub fn module(seed: u64, names: &mut Names) -> Module<Mono> {
    super::chosen(names, |names| Edges::module(seed, names))
}

/// How often a shader calls its function.
const RUNS: usize = 8;

/// A compute shader that calls such a function a few times. The compilers know some of the arguments, and only the host knows the others.
pub fn shader(seed: u64, names: &mut Names) -> Module<Mono> {
    super::chosen(names, |names| with_runs(seed, names))
}

fn with_runs(seed: u64, names: &mut Names) -> Module<Mono> {
    let m = Edges::module(seed, names);
    let f = FuncId(m.funcs.len() as u32 - 1);
    let mut r = Rng::new(seed ^ 0x5555);
    let mut runs: Vec<Run> = Vec::new();
    for _ in 0..4 * RUNS {
        let args = arguments(&m, f, &mut r);
        let is_defined = |seen: Seen| {
            let written = seen.globals.values().chain(&seen.result);
            !written.flat_map(leaves).any(|v| v == V::Undef)
        };
        if runs.len() < RUNS && eval::run(&m, names, f, &args, 200_000).is_ok_and(is_defined) {
            runs.push(Run {
                f,
                args,
                is_hidden: false,
            });
        }
    }
    for run in &mut runs {
        run.is_hidden = r.chance(70);
    }
    caller::shader(m, &runs, names)
}

/// Most of them are numbers that the conditions of the function compare with, or the next ones.
pub fn arguments(m: &Module<Mono>, f: FuncId, r: &mut Rng) -> Vec<V> {
    let b = &m.funcs[f].body;
    let number = |v: Val| match m.consts.get(v.as_const()?) {
        Const::Scalar(s, bits) if s.is_int() => Some(*bits),
        _ => None,
    };
    let compares = |op| matches!(op, Op::Lt | Op::Le | Op::Gt | Op::Ge | Op::Eq | Op::Ne);
    let known: Vec<u64> = (b.insts.iter())
        .filter(|(_, i)| compares(i.op))
        .flat_map(|(id, _)| b.args(id).iter().filter_map(|&v| number(v)))
        .chain([0])
        .collect();
    let mut number = |s: Scalar| match r.chance(75) {
        true => {
            let n = known[r.below(known.len())];
            s.wrap(n.wrapping_add([0, 0, 1, u64::MAX][r.below(4)]))
        }
        false => near(r, s),
    };
    let of = b.params().iter().filter_map(|p| m.ty(b.values[p]).scalar());
    of.map(|s| V::Num(s, number(s))).collect()
}

/// A number near zero, or near one of the sixteenth parts of all numbers of a type.
///
/// With so few different numbers, sums often end exactly where a type or a condition ends.
fn near(r: &mut Rng, s: Scalar) -> u64 {
    let part = match r.chance(60) {
        true => (r.below(16) as u64) << (s.bits() - 4),
        false => 0,
    };
    s.wrap(part.wrapping_add(r.below(5) as u64).wrapping_sub(2))
}

/// Makes functions of a few integers, with conditions about the same numbers that are calculated with.
struct Edges {
    r: Rng,
    m: Module<Mono>,
    b: Builder<Mono>,
    /// What the function calculates with. The first is signed, the second unsigned and as large, the third any.
    kinds: [Scalar; 3],
    vals: Vec<(Val, Scalar)>,
    /// Those that the conditions before this place speak of, and what they are compared with.
    asked: Vec<(Val, Scalar, Option<i128>)>,
    /// The numbers in the function so far.
    numbers: Vec<i128>,
    /// The constructs around, each with what leaves it.
    around: Vec<(InstId, Vec<Scalar>)>,
    /// How many statements may still come.
    left: usize,
    out: Val,
}

impl Edges {
    fn module(seed: u64, names: &mut Names) -> Module<Mono> {
        let mut r = Rng::new(seed);
        let mut m: Module<Mono> = Module::new();
        let (signed, unsigned) = match r.chance(75) {
            true => (Scalar::I32, Scalar::U32),
            false => (Scalar::I64, Scalar::U64),
        };
        let others: Vec<Scalar> = Scalar::ALL
            .into_iter()
            .filter(|s| s.is_int() && ![signed, unsigned].contains(s))
            .collect();
        // Some machines have only one size of integers.
        let other = match r.chance(50) {
            true => unsigned,
            false => others[r.below(others.len())],
        };
        let kinds = [signed, unsigned, other];
        let int = m.types.scalar(signed);
        let all = m.types.array(int, 8);
        let params = [signed, signed, unsigned, kinds[2]];
        let tys = params.map(|s| m.types.scalar(s));
        let b = Builder::new(&tys);
        let out = m.globals.push(Global {
            ty: all,
            init: Some(m.consts.add(Const::Zero(all))),
            ..random::global(names.add("out"), all, GlobalKind::Static, Space::Private)
        });
        let mut e = Edges {
            vals: (0..).map(|k| b.param(k)).zip(params).collect(),
            left: 4 + r.below(12),
            out: m.global_addr(out),
            asked: Vec::new(),
            numbers: vec![0],
            around: Vec::new(),
            r,
            m,
            b,
            kinds,
        };
        e.block(0);
        if !e.b.ended() {
            e.end();
        }
        let params = (0..params.len()).map(|k| Param {
            name: names.add(&format!("p{k}")),
            ..Param::default()
        });
        let params = params.collect();
        e.m.funcs.push(Func {
            library: false,
            name: names.add("f"),
            params,
            result: int,
            result_io: None,
            body: e.b.finish(),
            inline: Inline::Free,
            span: slag_base::Span::NONE,
        });
        e.m
    }

    fn ty(&mut self, s: Scalar) -> TypeId {
        self.m.types.scalar(s)
    }
    fn kind(&mut self) -> Scalar {
        self.kinds[[0, 0, 0, 1, 1, 2][self.r.below(6)]]
    }
    fn number(&mut self, s: Scalar) -> Val {
        let bits = near(&mut self.r, s);
        self.numbers.push(whole(s, bits));
        self.m.scalar_const(s, bits)
    }
    /// What has to be added to a number to come to an end of its type, or not quite there, or a little further.
    fn distance(&mut self, s: Scalar, from: Option<i128>) -> u64 {
        let (k, small) = (self.r.below(self.numbers.len()), 1 + self.r.below(5));
        let is_known = from.is_some() && self.r.chance(60);
        let n = from.filter(|_| is_known).unwrap_or(self.numbers[k]);
        // This is where the results of other calculations end.
        let n = match self.r.below(if is_known { 20 } else { 10 }) {
            0 | 1 => -n,
            2 => (1 << (128 - n.unsigned_abs().leading_zeros())) - 1,
            3 => n * small as i128,
            4 => n / small as i128,
            5 => n >> small,
            _ => n,
        };
        let half = 1i128 << (s.bits() - 1);
        let mut ends = match s.is_signed() {
            true => vec![-half, half - 1],
            false => vec![0, 2 * half - 1],
        };
        // Metal's compiler divides the numbers from one of these to the other wrongly.
        match s {
            Scalar::U32 | Scalar::U64 => ends.extend([0xffff_ff80, 0xffff_ffff]),
            Scalar::I64 => ends.extend([0xffff_ff80, 0xffff_ffff, -0xffff_ff80, -0xffff_ffff]),
            _ => {}
        }
        let near = [0, 0, 1, -1, 2, -2][self.r.below(6)];
        s.wrap((ends[self.r.below(ends.len())] - n + near) as u64)
    }
    /// Takes a number that a condition speaks of to an end of its type.
    fn stretch(&mut self) -> (Val, Scalar) {
        let known = self.asked.len();
        let (v, s, from) = match known > 0 && self.r.chance(75) {
            true => self.asked[known - 1 - self.r.below(known.min(3))],
            false => {
                let k = self.r.below(self.vals.len().min(4));
                let (v, s) = self.vals[self.vals.len() - 1 - k];
                (v, s, None)
            }
        };
        let n = self.distance(s, from);
        let [one, plus, minus] =
            [1, n, s.wrap(n.wrapping_neg())].map(|n| self.m.scalar_const(s, n));
        let v = match self.r.below(20) {
            0..8 => self.op(Op::Sub, &[v, minus], s),
            8..13 => self.op(Op::Add, &[v, plus], s),
            13..15 => self.op(Op::Add, &[plus, v], s),
            15 | 16 => {
                let two = self.m.types.vector(s, 2);
                let [v, w] = [[v, plus], [one, one]].map(|of| self.b.val(Op::Make, 0, &of, two));
                self.op(Op::Dot, &[v, w], s)
            }
            17 => self.op(Op::Mad, &[v, one, plus], s),
            _ => {
                // The product can be too large, and the sum not.
                let k = 2 << self.r.below(3);
                let less = self.r.below(9) as u64;
                let of = [k, s.wrap(4u64.wrapping_sub(less))];
                let [k, less] = of.map(|n| self.m.scalar_const(s, n));
                self.op(Op::Mad, &[v, k, less], s)
            }
        };
        if matches!(s, Scalar::U32 | Scalar::U64 | Scalar::I64) && self.r.chance(40) {
            let w = self.pick(s);
            let w = self.op(Op::BitOr, &[w, one], s);
            let op = [Op::Div, Op::Rem][self.r.below(2)];
            return (self.op(op, &[v, w], s), s);
        }
        (v, s)
    }
    /// The number that a constant is.
    fn known(&self, v: Val) -> Option<i128> {
        match self.m.consts.get(v.as_const()?) {
            Const::Scalar(s, bits) => Some(whole(*s, *bits)),
            _ => None,
        }
    }
    fn small(&mut self, s: Scalar) -> Val {
        let n = 1 + self.r.below(5) as u64;
        self.m.scalar_const(s, n)
    }
    /// Something that is there already, or a number.
    fn pick(&mut self, s: Scalar) -> Val {
        let all: Vec<Val> = self.vals.iter().filter(|v| v.1 == s).map(|v| v.0).collect();
        match all.is_empty() || self.r.chance(35) {
            true => self.number(s),
            // What came last is most likely what a condition speaks of.
            false => all[all.len() - 1 - self.r.below(all.len()).min(self.r.below(all.len()))],
        }
    }
    fn op(&mut self, op: Op, args: &[Val], s: Scalar) -> Val {
        let ty = self.ty(s);
        self.b.val(op, 0, args, ty)
    }

    /// Calculates something and writes it down.
    fn calculate(&mut self) {
        if self.r.chance(50) {
            let (v, s) = self.stretch();
            self.vals.push((v, s));
            return self.write(v, s);
        }
        let s = self.kind();
        let [a, b] = [self.pick(s), self.pick(s)];
        let bits = s.bits() as usize;
        let v = match self.r.below(28) {
            0..3 => self.op(Op::Add, &[a, b], s),
            3..6 => self.op(Op::Sub, &[a, b], s),
            6..9 => {
                // The components have a range together.
                let two = self.m.types.vector(s, 2);
                let v = self.b.val(Op::Make, 0, &[a, b], two);
                let [c, d] = [self.pick(s), self.small(s)];
                let w = self.b.val(Op::Make, 0, &[c, d], two);
                let ops = [Op::Add, Op::Sub, Op::Mul, Op::Min, Op::Max];
                let k = self.r.below(ops.len() + 2);
                match ops.get(k) {
                    None => self.op(Op::Dot, &[v, w], s),
                    Some(&op) => {
                        let v = self.b.val(op, 0, &[v, w], two);
                        let k = Swizzle::new(&[self.r.below(2) as u32]).0;
                        let ty = self.ty(s);
                        self.b.val(Op::Swizzle, k, &[v], ty)
                    }
                }
            }
            9..13 if self.r.chance(50) => {
                let ops = [Op::Min, Op::Max, Op::BitAnd, Op::BitOr, Op::BitXor];
                let op = ops[self.r.below(ops.len())];
                self.op(op, &[a, b], s)
            }
            9 | 10 if s.is_signed() => self.op(Op::Abs, &[a], s),
            9..13 => {
                let b = self.small(s);
                self.op(Op::Mul, &[a, b], s)
            }
            13 => self.op(Op::Mul, &[a, b], s),
            14 | 15 => self.op(Op::Neg, &[a], s),
            16 => {
                let b = self.small(s);
                let c = self.pick(s);
                self.op(Op::Mad, &[a, b, c], s)
            }
            17 if s.is_signed() => self.op(Op::Abs, &[a], s),
            18 => self.op(Op::Min, &[a, b], s),
            19 => self.op(Op::Max, &[a, b], s),
            20 => {
                let c = self.pick(s);
                self.op(Op::Clamp, &[a, b, c], s)
            }
            21 | 22 => {
                let op = [Op::Div, Op::Rem][self.r.below(2)];
                let one = self.m.scalar_const(s, 1);
                let b = match self.r.below(3) {
                    0 => self.small(s),
                    1 => self.op(Op::Max, &[b, one], s),
                    _ => self.op(Op::BitOr, &[b, one], s),
                };
                self.op(op, &[a, b], s)
            }
            23 => {
                let op = [Op::BitAnd, Op::BitOr, Op::BitXor][self.r.below(3)];
                self.op(op, &[a, b], s)
            }
            24 => {
                let n = self.r.below(bits) as u64;
                let n = self.m.scalar_const(s, n);
                let n = match self.r.chance(50) {
                    true => n,
                    false => self.op(Op::BitAnd, &[b, n], s),
                };
                let op = [Op::Shl, Op::Shr][self.r.below(2)];
                self.op(op, &[a, n], s)
            }
            25 => {
                let c = self.condition(1);
                self.op(Op::Select, &[c, a, b], s)
            }
            _ => {
                let from = self.kind();
                let a = self.pick(from);
                self.op(Op::Cast, &[a], s)
            }
        };
        self.vals.push((v, s));
        self.write(v, s);
    }
    fn write(&mut self, v: Val, s: Scalar) {
        let v = match s == self.kinds[0] {
            true => v,
            false => self.op(Op::Cast, &[v], self.kinds[0]),
        };
        let int = self.ty(self.kinds[0]);
        let ty = self.m.types.ptr(int, Space::Private);
        let k = self.r.below(8) as u32;
        let k = self.m.uint(k);
        let to = self.b.val(Op::ElemPtr, 0, &[self.out, k], ty);
        self.b.emit(Op::Store, 0, &[to, v], &[]);
    }

    fn condition(&mut self, depth: usize) -> Val {
        if depth < 3 && self.r.chance(35) {
            let a = self.condition(depth + 1);
            return match self.r.below(5) {
                0 => self.op(Op::Not, &[a], Scalar::Bool),
                1 | 2 => {
                    let b = self.condition(depth + 1);
                    let op = [Op::And, Op::Or][self.r.below(2)];
                    self.op(op, &[a, b], Scalar::Bool)
                }
                // This is what `a && b` and `a || b` become.
                n => {
                    let bool = self.ty(Scalar::Bool);
                    let id = self.b.begin(Op::If, 0, &[a], 2, &[bool]);
                    for side in 0..2 {
                        self.b.open(id, side, &[]);
                        let v = match (side == 0) == (n == 3) {
                            true => self.condition(depth + 1),
                            false => self.m.scalar_const(Scalar::Bool, (n == 4) as u64),
                        };
                        self.b.jump(Op::Break, id, &[v]);
                        self.b.close();
                    }
                    self.b.result(id, 0)
                }
            };
        }
        let s = self.kind();
        // A condition about a converted number also tells something about the number before.
        let from = match self.r.chance(20) {
            true => self.kind(),
            false => s,
        };
        let v = self.pick(from);
        let a = match from == s {
            true => v,
            false => self.op(Op::Cast, &[v], s),
        };
        let b = match self.r.chance(70) {
            true => self.number(s),
            false => self.pick(s),
        };
        let limit = |v| self.known(v);
        let asked = [(v, from, limit(b)), (b, s, limit(v))];
        self.asked
            .extend(asked.into_iter().filter(|v| !v.0.is_const()));
        let args = match self.r.chance(30) {
            true => [b, a],
            false => [a, b],
        };
        let all = [Op::Lt, Op::Le, Op::Gt, Op::Ge, Op::Eq, Op::Ne];
        let op = all[self.r.below(all.len())];
        self.op(op, &args, Scalar::Bool)
    }

    fn block(&mut self, depth: usize) {
        for _ in 0..1 + self.r.below(5) {
            if self.b.ended() || self.left == 0 {
                return;
            }
            self.left -= 1;
            match self.r.below(if depth < 4 { 10 } else { 5 }) {
                0..5 => self.calculate(),
                5 | 6 => self.branch(depth),
                7 => self.choose(depth),
                _ => self.repeat(depth),
            }
        }
    }
    /// What the constructs give.
    fn some(&mut self) -> Vec<Scalar> {
        (0..self.r.below(3)).map(|_| self.kind()).collect()
    }
    fn picks(&mut self, kinds: &[Scalar]) -> Vec<Val> {
        kinds.iter().map(|&s| self.pick(s)).collect()
    }
    fn begin(&mut self, op: Op, args: &[Val], regions: usize, gives: &[Scalar]) -> InstId {
        let tys: Vec<TypeId> = gives.iter().map(|&s| self.ty(s)).collect();
        self.b.begin(op, 0, args, regions, &tys)
    }
    fn end(&mut self) {
        let v = self.pick(self.kinds[0]);
        self.b.emit(Op::Return, 0, &[v], &[]);
    }
    /// Fills the region that is open, and leaves it for the end of the construct or for one around it.
    fn fill(&mut self, depth: usize, id: InstId, gives: &[Scalar]) {
        let (known, asked) = (self.vals.len(), self.asked.len());
        self.around.push((id, gives.to_vec()));
        if self.r.chance(80) {
            self.block(depth + 1);
        }
        if !self.b.ended() {
            match self.r.below(10) {
                0 => self.end(),
                1 | 2 => {
                    let k = self.r.below(self.around.len());
                    let (to, gives) = self.around[k].clone();
                    let vs = self.picks(&gives);
                    self.b.jump(Op::Break, to, &vs);
                }
                _ => {
                    let vs = self.picks(gives);
                    self.b.jump(Op::Break, id, &vs);
                }
            }
        }
        self.around.pop();
        self.b.close();
        self.vals.truncate(known);
        self.asked.truncate(asked);
    }
    fn results(&mut self, id: InstId, gives: &[Scalar]) {
        for (k, &s) in gives.iter().enumerate() {
            let v = self.b.result(id, k);
            self.vals.push((v, s));
            self.write(v, s);
        }
    }

    fn branch(&mut self, depth: usize) {
        let c = self.condition(0);
        let gives = self.some();
        let id = self.begin(Op::If, &[c], 2, &gives);
        for side in 0..2 {
            self.b.open(id, side, &[]);
            self.fill(depth, id, &gives);
        }
        self.results(id, &gives);
    }

    fn choose(&mut self, depth: usize) {
        let s = self.kinds[self.r.below(2)];
        let x = self.pick(s);
        let mut labels: Vec<Val> = Vec::new();
        for _ in 0..4 {
            let n = self.number(s);
            if !labels.contains(&n) {
                labels.push(n);
            }
        }
        let n = 1 + self.r.below(3);
        let default = self.r.below(n);
        let cases: Vec<(&[Val], bool)> = (0..n)
            .map(|k| {
                let [from, to] = [k, k + 1].map(|k| k * labels.len() / n);
                (&labels[from..to], k == default)
            })
            .collect();
        let gives = self.some();
        let tys: Vec<TypeId> = gives.iter().map(|&s| self.ty(s)).collect();
        let id = self.b.begin_switch(x, &cases, &tys);
        for k in 0..n {
            self.b.open(id, k, &[]);
            if k + 1 < n && self.r.chance(30) {
                self.calculate();
                self.vals.pop();
                self.b.emit(Op::Fallthrough, 0, &[], &[]);
                self.b.close();
                continue;
            }
            self.fill(depth, id, &gives);
        }
        self.results(id, &gives);
    }

    /// A loop that counts from one number in steps while some condition holds, but for a few rounds at most.
    fn repeat(&mut self, depth: usize) {
        let gives = self.some();
        let mut kinds = vec![Scalar::U32, self.kind()];
        kinds.extend(self.some());
        let more = self.some();
        let mut first = vec![self.m.uint(0)];
        first.extend(self.picks(&kinds[1..]));
        let id = self.begin(Op::Loop, &first, 2, &gives);
        let (known, asked) = (self.vals.len(), self.asked.len());
        let tys: Vec<TypeId> = kinds.iter().map(|&s| self.ty(s)).collect();
        let params: Vec<Val> = self.b.open(id, 0, &tys).iter().map(Val::value).collect();
        let bool = Scalar::Bool;
        let five = self.m.uint(5);
        let has_ended = self.op(Op::Ge, &[params[0], five], bool);
        self.leave_if(has_ended, id, &gives);
        self.vals
            .extend(params.iter().copied().zip(kinds.iter().copied()).skip(1));
        if self.r.chance(80) {
            let all = [Op::Lt, Op::Le, Op::Gt, Op::Ge, Op::Eq, Op::Ne];
            let limit = self.pick(kinds[1]);
            let op = all[self.r.below(all.len())];
            let c = self.op(op, &[params[1], limit], bool);
            self.leave_if(c, id, &gives);
            let limit = self.known(limit);
            self.asked.push((params[1], kinds[1], limit));
        }
        self.around.push((id, gives.clone()));
        self.block(depth + 1);
        // A round can end in several places.
        if !self.b.ended() && self.r.chance(40) {
            let c = self.condition(1);
            let test = self.b.begin(Op::If, 0, &[c], 2, &[]);
            self.b.open(test, 0, &[]);
            let vs = self.picks(&more);
            self.b.jump(Op::Continue, id, &vs);
            self.b.close();
            self.b.open(test, 1, &[]);
            self.b.jump(Op::Break, test, &[]);
            self.b.close();
            self.calculate();
        }
        if !self.b.ended() {
            let vs = self.picks(&more);
            self.b.jump(Op::Continue, id, &vs);
        }
        self.around.pop();
        self.b.close();
        self.vals.truncate(known);
        self.asked.truncate(asked);
        self.vals
            .extend(params.iter().copied().zip(kinds.iter().copied()).skip(1));
        let tys: Vec<TypeId> = more.iter().map(|&s| self.ty(s)).collect();
        let given: Vec<Val> = self.b.open(id, 1, &tys).iter().map(Val::value).collect();
        self.vals.extend(given.into_iter().zip(more));
        let one = self.m.uint(1);
        let mut next = vec![self.op(Op::Add, &[params[0], one], Scalar::U32)];
        let step = match self.r.below(3) {
            0 => self.small(kinds[1]),
            1 => self.number(kinds[1]),
            _ => {
                let n = self.distance(kinds[1], None);
                self.m.scalar_const(kinds[1], n)
            }
        };
        let op = [Op::Add, Op::Sub][self.r.below(2)];
        let i = self.op(op, &[params[1], step], kinds[1]);
        next.push(i);
        next.extend(self.picks(&kinds[2..]));
        self.b.jump(Op::Next, id, &next);
        self.b.close();
        self.vals.truncate(known);
        self.results(id, &gives);
    }
    fn leave_if(&mut self, c: Val, id: InstId, gives: &[Scalar]) {
        let test = self.b.begin(Op::If, 0, &[c], 2, &[]);
        self.b.open(test, 0, &[]);
        let vs = self.picks(gives);
        self.b.jump(Op::Break, id, &vs);
        self.b.close();
        self.b.open(test, 1, &[]);
        self.b.jump(Op::Break, test, &[]);
        self.b.close();
    }
}

/// The number that some bits stand for.
fn whole(s: Scalar, bits: u64) -> i128 {
    match s.is_signed() {
        true => bits as i64 as i128,
        false => bits as i128,
    }
}
