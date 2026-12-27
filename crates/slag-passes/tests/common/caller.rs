//! A compute shader around functions of a few numbers.
//!
//! Such a function gives one number and leaves others of the same type in the first variable of the module.

use super::eval::V;
use super::host::raw_word;
use super::random;
use slag_base::Names;
use slag_ir::*;

/// One call.
pub struct Run {
    pub f: FuncId,
    pub args: Vec<V>,
    /// Whether only the host knows the arguments. The compilers know the others.
    pub is_hidden: bool,
}

/// What a call leaves: its result, and the numbers that it has written down. Each has two words.
const WORDS: u32 = 2 * 9;

/// The same calls for every thread, so all of them leave the same.
pub fn shader(mut m: Module<Mono>, runs: &[Run], names: &mut Names) -> Module<Mono> {
    let uint = m.types.scalar(Scalar::U32);
    let given = m.types.add(Type::ByteBuffer {
        access: Access::Read,
    });
    let words = m.types.array(uint, WORDS);
    let results = m.types.add(Type::StructuredBuffer {
        elem: words,
        access: Access::ReadWrite,
        rules: Rules::Target,
        single: false,
    });
    let mut param = |name, ty| {
        let new = random::global(names.add(name), ty, GlobalKind::Param, Space::Handle);
        m.globals.push(new)
    };
    let [given, results] = [(GIVEN, given), ("results", results)].map(|(n, t)| param(n, t));
    let uint3 = m.types.vector(Scalar::U32, 3);
    let mut b = Builder::new(&[uint3]);
    let [given, results] = [given, results].map(|g| {
        let at = m.global_addr(g);
        b.val(Op::Load, 0, &[at], m.globals[g].ty)
    });
    let mut s = Caller {
        m,
        b,
        given,
        read: 0,
    };
    for (n, run) in runs.iter().enumerate() {
        s.call(run, (results, n as u32));
    }
    let Caller { mut m, mut b, .. } = s;
    b.emit(Op::Return, 0, &[], &[]);
    random::entry_point(&mut m, names, b.finish());
    m
}

/// The raw buffer that holds the arguments.
const GIVEN: &str = "given";

/// Writes the calls of a shader.
struct Caller {
    m: Module<Mono>,
    b: Builder<Mono>,
    given: Val,
    /// How many words of the buffer have been read.
    read: u32,
}

impl Caller {
    fn val(&mut self, op: Op, args: &[Val], s: Scalar) -> Val {
        let ty = self.m.types.scalar(s);
        self.b.val(op, 0, args, ty)
    }
    /// Calls a function and puts what it leaves into one element of the results.
    fn call(&mut self, run: &Run, (results, n): (Val, u32)) {
        let out = self.m.globals.ids().next().unwrap();
        let (at, whole) = (self.m.global_addr(out), self.m.globals[out].ty);
        let zero = Val::constant(self.m.consts.add(Const::Zero(whole)));
        self.b.emit(Op::Store, 0, &[at, zero], &[]);
        let args: Vec<Val> = run
            .args
            .iter()
            .map(|v| match *v {
                V::Num(s, bits) if run.is_hidden => self.hidden(s, bits),
                V::Num(s, bits) => self.m.scalar_const(s, bits),
                _ => unreachable!("the arguments are numbers"),
            })
            .collect();
        let result = self.m.funcs[run.f].result;
        let mut left = vec![self.b.val(Op::Call, run.f.0, &args, result)];
        for k in 0..8 {
            let to = self.m.types.ptr(result, Space::Private);
            let k = self.m.uint(k);
            let at = self.b.val(Op::ElemPtr, 0, &[at, k], to);
            left.push(self.b.val(Op::Load, 0, &[at], result));
        }
        let uint = self.m.types.scalar(Scalar::U32);
        let words = self.m.types.array(uint, WORDS);
        let to = self.m.types.ptr(words, Space::Storage);
        let n = self.m.uint(n);
        let element = self.b.val(Op::BufPtr, 0, &[results, n], to);
        let s = self.m.ty(result).scalar().unwrap();
        for (k, v) in left.into_iter().enumerate() {
            let high = match s.bits() {
                64 => {
                    let half = self.m.scalar_const(s, 32);
                    self.val(Op::Shr, &[v, half], s)
                }
                _ => self.m.scalar_const(s, 0),
            };
            for (part, v) in [v, high].into_iter().enumerate() {
                let v = self.val(Op::Cast, &[v], Scalar::U32);
                let k = self.m.uint(2 * k as u32 + part as u32);
                let to = self.m.types.ptr(uint, Space::Storage);
                let at = self.b.val(Op::ElemPtr, 0, &[element, k], to);
                self.b.emit(Op::Store, 0, &[at, v], &[]);
            }
        }
    }
    /// A number that no compiler can know: a word out of the buffer, and what is missing to the number.
    fn hidden(&mut self, s: Scalar, bits: u64) -> Val {
        if s.bits() < 64 {
            let v = self.word(bits as u32);
            return self.val(Op::Cast, &[v], s);
        }
        let halves = [bits, bits >> 32].map(|half| {
            let v = self.word(half as u32);
            self.val(Op::Cast, &[v], Scalar::U64)
        });
        let half = self.m.scalar_const(Scalar::U64, 32);
        let high = self.val(Op::Shl, &[halves[1], half], Scalar::U64);
        let v = self.val(Op::BitOr, &[halves[0], high], Scalar::U64);
        self.val(Op::Cast, &[v], s)
    }
    fn word(&mut self, bits: u32) -> Val {
        let at = self.m.uint(4 * self.read);
        let v = self.val(Op::ByteLoad, &[self.given, at], Scalar::U32);
        let there = raw_word(GIVEN, 0, self.read as u64);
        self.read += 1;
        let missing = self.m.uint(bits.wrapping_sub(there));
        self.val(Op::Add, &[v, missing], Scalar::U32)
    }
}
