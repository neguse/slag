//! Arithmetic, conversions and mathematics, one scalar at a time.

use super::emit::Emitter;
use super::ir::{Binary, Cast, Pred, Value};
use super::table::op;
use core::f64::consts::{LN_2, LOG2_10, LOG2_E, PI};
use slag_base::{List, list, text};
use slag_ir::*;

impl Emitter<'_> {
    /// Handles everything that only computes. Tells whether it was such an instruction.
    pub fn arithmetic(&mut self, i: &Inst, args: &[Val]) -> bool {
        let Some(&first) = args.first() else {
            return false;
        };
        let s = self.scalar_of(first).unwrap_or(Scalar::U32);
        if let Some(out) = self.whole_vector(i, args, s) {
            self.give(i, &out);
            return true;
        }
        let all: List<List<Value>> = args.iter().map(|&a| self.leaves(a)).collect();
        // Operands that belong to all elements, such as the position of a bit field, are scalars.
        let get = |arg: usize, k: usize| {
            let l = all.get(arg)?;
            l.get(k).or(l.first()).copied()
        };
        let n = all[0].len();
        let mut out = List::new();
        let mut second = List::new();
        for k in 0..n {
            let Some(a) = get(0, k) else { return false };
            let (b, c, d) = (get(1, k), get(2, k), get(3, k));
            if matches!(i.op, Op::Modf | Op::Frexp | Op::MulWide) {
                let (x, y) = self.pair(i.op, s, a, b.unwrap_or(a));
                out.push(x);
                second.push(y);
                continue;
            }
            let v = match (b, c, d) {
                (None, ..) => self.unary(i, s, a),
                (Some(b), None, _) => {
                    let of_second = self.scalar_of(args[1]).unwrap_or(s);
                    self.binary(i.op, s, a, b, of_second)
                }
                (Some(b), Some(c), None) => self.ternary(i.op, s, a, b, c),
                (Some(b), Some(c), Some(d)) => match i.op {
                    Op::BitFieldInsert => Some(self.insert_bits(s, a, b, c, d)),
                    _ => None,
                },
            };
            let Some(v) = v else { return false };
            out.push(v);
        }
        out.append(&mut second);
        self.give(i, &out);
        true
    }

    // Small things.

    pub fn add(&mut self, a: Value, b: Value) -> Value {
        self.bin(Binary::Add, a, b)
    }
    fn sub(&mut self, a: Value, b: Value) -> Value {
        self.bin(Binary::Sub, a, b)
    }
    pub fn mul(&mut self, a: Value, b: Value) -> Value {
        self.bin(Binary::Mul, a, b)
    }
    fn div(&mut self, s: Scalar, a: Value, b: Value) -> Value {
        // Signed integers and floats share a number.
        let op = if s.is_unsigned() {
            Binary::UDiv
        } else {
            Binary::Div
        };
        self.bin(op, a, b)
    }
    fn negate(&mut self, s: Scalar, a: Value) -> Value {
        // A subtraction of the smallest numbers may give zero on the hardware, and constants can be exact.
        if let Value::Const(c) = a
            && let super::ir::Const::Float(t, bits) = *self.out.constant(c)
        {
            let sign = 1 << (s.bits() - 1);
            return self.out.add_const(super::ir::Const::Float(t, bits ^ sign));
        }
        // Only minus zero gives the right sign for zero.
        let zero = if s.is_float() {
            self.real(s, -0.0)
        } else {
            self.scalar(s, 0)
        };
        self.sub(zero, a)
    }
    fn times(&mut self, s: Scalar, a: Value, factor: f64) -> Value {
        let factor = self.real(s, factor);
        self.mul(a, factor)
    }
    pub fn min_max(&mut self, s: Scalar, max: bool, a: Value, b: Value) -> Value {
        let op = match (s.is_float(), s.is_signed(), max) {
            (true, _, false) => op::F_MIN,
            (true, _, true) => op::F_MAX,
            (_, true, false) => op::I_MIN,
            (_, true, true) => op::I_MAX,
            (_, _, false) => op::U_MIN,
            (_, _, true) => op::U_MAX,
        };
        self.math(op, &[a, b])
    }
    /// `a * b + c`
    fn mad(&mut self, s: Scalar, a: Value, b: Value, c: Value) -> Value {
        let op = match (s.is_float(), s.is_signed()) {
            (true, _) => op::FMAD,
            (_, true) => op::IMAD,
            _ => op::UMAD,
        };
        self.math(op, &[a, b, c])
    }
    /// The comparison of two numbers of one type.
    pub fn compare(&mut self, op: Op, s: Scalar, a: Value, b: Value) -> Value {
        let float = s.is_float();
        let signed = s.is_signed();
        let p = match op {
            Op::Eq if float => Pred::Oeq,
            Op::Ne if float => Pred::Une,
            Op::Lt if float => Pred::Olt,
            Op::Le if float => Pred::Ole,
            Op::Gt if float => Pred::Ogt,
            Op::Ge if float => Pred::Oge,
            Op::Eq => Pred::Eq,
            Op::Ne => Pred::Ne,
            Op::Lt if signed => Pred::Slt,
            Op::Lt => Pred::Ult,
            Op::Le if signed => Pred::Sle,
            Op::Le => Pred::Ule,
            Op::Gt if signed => Pred::Sgt,
            Op::Gt => Pred::Ugt,
            _ if signed => Pred::Sge,
            _ => Pred::Uge,
        };
        self.cmp(p, a, b)
    }

    // Element by element.

    fn unary(&mut self, i: &Inst, s: Scalar, a: Value) -> Option<Value> {
        let float = s.is_float();
        let to = self.result_scalar(i);
        Some(match i.op {
            Op::Neg => self.negate(s, a),
            Op::Not => self.not(a),
            Op::BitNot => {
                let ones = self.scalar(s, u64::MAX);
                self.bin(Binary::Xor, a, ones)
            }
            Op::Cast => self.convert(s, to, a),
            Op::Abs if float => self.math(op::F_ABS, &[a]),
            Op::Abs if s.is_signed() => {
                let n = self.negate(s, a);
                self.min_max(s, true, a, n)
            }
            Op::Abs => a,
            Op::Sign => {
                let zero = self.scalar(s, 0);
                let up = self.compare(Op::Gt, s, a, zero);
                let down = self.compare(Op::Lt, s, a, zero);
                let int = self.t.int;
                let up = self.cast(Cast::ZExt, up, int);
                let down = self.cast(Cast::ZExt, down, int);
                let v = self.sub(up, down);
                self.convert(Scalar::I32, s, v)
            }
            Op::Rcp => {
                let one = self.real(s, 1.0);
                self.div(s, one, a)
            }
            Op::IsNan if s == Scalar::F64 => self.cmp(Pred::Uno, a, a),
            Op::IsInf | Op::IsFinite if s == Scalar::F64 => {
                let size = self.math(op::F_ABS, &[a]);
                let end = self.real(s, f64::INFINITY);
                let p = if i.op == Op::IsInf {
                    Pred::Oeq
                } else {
                    Pred::Olt
                };
                self.cmp(p, size, end)
            }
            // The logarithms and powers of DXIL have the base two.
            Op::Exp => {
                let x = self.times(s, a, LOG2_E);
                self.math(op::EXP, &[x])
            }
            Op::Exp10 => {
                let x = self.times(s, a, LOG2_10);
                self.math(op::EXP, &[x])
            }
            Op::Log => {
                let x = self.math(op::LOG, &[a]);
                self.times(s, x, LN_2)
            }
            Op::Log10 => {
                let x = self.math(op::LOG, &[a]);
                self.times(s, x, 1.0 / LOG2_10)
            }
            Op::Asinh => {
                // The logarithm loses the sign and the small numbers, so it gets the size and the sign comes back later.
                let x = self.math(op::F_ABS, &[a]);
                let v = self.area(s, x, 1.0);
                let zero = self.scalar(s, 0);
                let is_negative = self.cmp(Pred::Olt, a, zero);
                let n = self.negate(s, v);
                self.select(is_negative, n, v)
            }
            Op::Acosh => self.area(s, a, -1.0),
            Op::Atanh => {
                let one = self.real(s, 1.0);
                let (up, down) = (self.add(one, a), self.sub(one, a));
                let x = self.div(s, up, down);
                let x = self.math(op::LOG, &[x]);
                self.times(s, x, LN_2 * 0.5)
            }
            Op::Degrees => self.times(s, a, 180.0 / PI),
            Op::Radians => self.times(s, a, PI / 180.0),
            Op::CountBits => {
                let v = self.math(op::COUNTBITS, &[a]);
                self.convert(Scalar::U32, to, v)
            }
            Op::FirstBitLow => {
                let v = self.math(op::FIRSTBIT_LO, &[a]);
                self.convert(Scalar::I32, to, v)
            }
            Op::FirstBitHigh => {
                // The operation counts from the highest bit.
                let signed = s.is_signed();
                let op = if signed {
                    op::FIRSTBIT_S_HI
                } else {
                    op::FIRSTBIT_HI
                };
                let v = self.math(op, &[a]);
                let last = self.int(s.bits() - 1);
                let none = self.int(u32::MAX);
                let from_low = self.sub(last, v);
                let missing = self.cmp(Pred::Eq, v, none);
                let v = self.select(missing, none, from_low);
                self.convert(Scalar::I32, to, v)
            }
            Op::F32ToF16 => {
                let a = self.convert(s, Scalar::F32, a);
                let v = self.dx_call(op::LEGACY_F32_TO_F16, self.t.void, &[a]);
                self.convert(Scalar::U32, to, v)
            }
            Op::F16ToF32 => {
                let a = self.convert(s, Scalar::U32, a);
                let v = self.dx_call(op::LEGACY_F16_TO_F32, self.t.void, &[a]);
                self.convert(Scalar::F32, to, v)
            }
            Op::Ddx | Op::Ddy => self.derivative(i.op, i.data, a),
            Op::Fwidth => {
                let x = self.derivative(Op::Ddx, i.data, a);
                let y = self.derivative(Op::Ddy, i.data, a);
                let x = self.math(op::F_ABS, &[x]);
                let y = self.math(op::F_ABS, &[y]);
                self.add(x, y)
            }
            o => {
                let op = match o {
                    Op::Floor => op::ROUND_NI,
                    Op::Ceil => op::ROUND_PI,
                    Op::Round => op::ROUND_NE,
                    Op::Trunc => op::ROUND_Z,
                    Op::Frac => op::FRC,
                    Op::Sqrt => op::SQRT,
                    Op::RSqrt => op::RSQRT,
                    Op::Exp2 => op::EXP,
                    Op::Log2 => op::LOG,
                    Op::Sin => op::SIN,
                    Op::Cos => op::COS,
                    Op::Tan => op::TAN,
                    Op::Asin => op::ASIN,
                    Op::Acos => op::ACOS,
                    Op::Atan => op::ATAN,
                    Op::Sinh => op::HSIN,
                    Op::Cosh => op::HCOS,
                    Op::Tanh => op::HTAN,
                    Op::Saturate => op::SATURATE,
                    Op::IsNan => op::IS_NAN,
                    Op::IsInf => op::IS_INF,
                    Op::IsFinite => op::IS_FINITE,
                    Op::ReverseBits => op::BFREV,
                    _ => return None,
                };
                let tests = matches!(op, op::IS_NAN | op::IS_INF | op::IS_FINITE);
                if tests && s.bits() == 64 {
                    // There is no operation for `double`, but comparisons tell the same.
                    if op == op::IS_NAN {
                        return Some(self.cmp(Pred::Uno, a, a));
                    }
                    let (size, most) = (self.math(op::F_ABS, &[a]), self.real(s, f64::INFINITY));
                    let how = [Pred::Oeq, Pred::Olt][(op == op::IS_FINITE) as usize];
                    return Some(self.cmp(how, size, most));
                }
                if tests && s.bits() == 16 && self.minor < 9 {
                    // These take `half` only since shader model 6.9.
                    let a = self.cast(Cast::FpExt, a, self.t.float);
                    return Some(self.math(op, &[a]));
                }
                self.math(op, &[a])
            }
        })
    }
    /// `ln(x + sqrt(x * x + more))`
    fn area(&mut self, s: Scalar, x: Value, more: f64) -> Value {
        let more = self.real(s, more);
        let y = self.mul(x, x);
        let y = self.add(y, more);
        let y = self.math(op::SQRT, &[y]);
        let y = self.add(x, y);
        let y = self.math(op::LOG, &[y]);
        self.times(s, y, LN_2)
    }
    fn derivative(&mut self, op: Op, data: u32, a: Value) -> Value {
        self.need_neighbours("a derivative");
        let fine = Precision::from_bits(data) == Precision::Fine;
        let op = match (op, fine) {
            (Op::Ddx, false) => op::DERIV_COARSE_X,
            (Op::Ddx, true) => op::DERIV_FINE_X,
            (_, false) => op::DERIV_COARSE_Y,
            (_, true) => op::DERIV_FINE_Y,
        };
        self.math(op, &[a])
    }
    /// Says that the code compares neighbouring threads, which only pixels have in the first shader models.
    /// Whether the callers of an exported function have them is up to the callers.
    pub fn need_neighbours(&mut self, what: &str) {
        if let Some(stage) = self.stage()
            && stage != Stage::Fragment
        {
            self.need(6, &text!("{what} in {}", stage.title()));
            self.neighbours.get_or_insert(self.loc);
        }
    }
    fn binary(&mut self, op: Op, s: Scalar, a: Value, b: Value, t: Scalar) -> Option<Value> {
        let float = s.is_float();
        Some(match op {
            Op::Add => self.add(a, b),
            Op::Sub => self.sub(a, b),
            Op::Mul => self.mul(a, b),
            Op::Div => self.div(s, a, b),
            Op::Rem => {
                let op = if s.is_unsigned() {
                    Binary::URem
                } else {
                    Binary::Rem
                };
                self.bin(op, a, b)
            }
            Op::BitAnd | Op::And => self.bin(Binary::And, a, b),
            Op::BitOr | Op::Or => self.bin(Binary::Or, a, b),
            Op::BitXor => self.bin(Binary::Xor, a, b),
            Op::Shl | Op::Shr => {
                let op = match (op, s.is_signed()) {
                    (Op::Shl, _) => Binary::Shl,
                    (_, true) => Binary::AShr,
                    _ => Binary::LShr,
                };
                let count = self.convert(t, s, b);
                self.shift(op, s, a, count)
            }
            Op::Eq | Op::Ne | Op::Lt | Op::Le | Op::Gt | Op::Ge => self.compare(op, s, a, b),
            Op::Min | Op::Max => self.min_max(s, op == Op::Max, a, b),
            Op::Step => {
                let (zero, one) = (self.real(s, 0.0), self.real(s, 1.0));
                let below = self.cmp(Pred::Olt, b, a);
                self.select(below, zero, one)
            }
            Op::Pow if float => {
                let x = self.math(op::LOG, &[a]);
                let x = self.mul(x, b);
                self.math(op::EXP, &[x])
            }
            Op::Atan2 if float => self.angle(s, a, b),
            Op::Ldexp if float => {
                let e = self.convert(t, s, b);
                let factor = self.math(op::EXP, &[e]);
                self.mul(a, factor)
            }
            _ => return None,
        })
    }
    /// Shifts, where only the lowest bits of the count matter. LLVM has no result for a count that is too large.
    fn shift(&mut self, op: Binary, s: Scalar, a: Value, count: Value) -> Value {
        let mask = self.scalar(s, s.bits() as u64 - 1);
        let count = self.bin(Binary::And, count, mask);
        self.bin(op, a, count)
    }
    /// The angle of the point `(x, y)`.
    fn angle(&mut self, s: Scalar, y: Value, x: Value) -> Value {
        let zero = self.real(s, 0.0);
        let v = self.div(s, y, x);
        let v = self.math(op::ATAN, &[v]);
        let [pi, minus_pi, up, down] = [PI, -PI, PI * 0.5, PI * -0.5].map(|c| self.real(s, c));
        let left = self.cmp(Pred::Olt, x, zero);
        let middle = self.cmp(Pred::Oeq, x, zero);
        let above = self.cmp(Pred::Oge, y, zero);
        let below = self.cmp(Pred::Olt, y, zero);
        let choose = |e: &mut Self, a, b, then: Value, v| {
            let c = e.bin(Binary::And, a, b);
            e.select(c, then, v)
        };
        let v_up = self.add(v, pi);
        let v_down = self.add(v, minus_pi);
        let r = choose(self, left, above, v_up, v);
        let r = choose(self, left, below, v_down, r);
        let r = choose(self, middle, below, down, r);
        choose(self, middle, above, up, r)
    }
    fn ternary(&mut self, op: Op, s: Scalar, a: Value, b: Value, c: Value) -> Option<Value> {
        Some(match op {
            Op::Clamp => {
                let v = self.min_max(s, true, a, b);
                self.min_max(s, false, v, c)
            }
            Op::Mad => self.mad(s, a, b, c),
            Op::Fma if s.is_float() => {
                // Only doubles have a product that is certain not to be rounded.
                let parts = [a, b, c].map(|v| self.convert(s, Scalar::F64, v));
                let v = self.math(op::FMA, &parts);
                self.convert(Scalar::F64, s, v)
            }
            Op::Lerp => {
                let d = self.sub(b, a);
                let d = self.mul(d, c);
                self.add(a, d)
            }
            Op::SmoothStep => {
                let (over, width) = (self.sub(c, a), self.sub(b, a));
                let t = self.div(s, over, width);
                let t = self.math(op::SATURATE, &[t]);
                let square = self.mul(t, t);
                let twice = self.add(t, t);
                let three = self.real(s, 3.0);
                let rest = self.sub(three, twice);
                self.mul(square, rest)
            }
            Op::BitFieldExtract => self.extract_bits(s, a, b, c),
            _ => return None,
        })
    }
    fn pair(&mut self, op: Op, s: Scalar, a: Value, b: Value) -> (Value, Value) {
        match op {
            Op::Modf => {
                let whole = self.math(op::ROUND_Z, &[a]);
                (self.sub(a, whole), whole)
            }
            Op::MulWide if s.bits() == 32 => {
                let op = if s.is_signed() { op::I_MUL } else { op::U_MUL };
                let both = self.math(op, &[a, b]);
                (self.extract(both, 1), self.extract(both, 0))
            }
            Op::MulWide => {
                self.unsupported(text!("the wide product of `{}` in DXIL", s.name()));
                (a, b)
            }
            _ => self.take_exponent(s, a),
        }
    }
    /// The number between a half and one, and the power of two that it has to be multiplied with.
    fn take_exponent(&mut self, s: Scalar, a: Value) -> (Value, Value) {
        if s == Scalar::F16 {
            // Every number is a normal one with 32 bits.
            let a = self.convert(s, Scalar::F32, a);
            let (m, e) = self.take_exponent(Scalar::F32, a);
            return (self.convert(Scalar::F32, s, m), e);
        }
        let int = self.t.int;
        let (low, high) = if s == Scalar::F64 {
            let [low, high] = self.split(s, a);
            (Some(low), high)
        } else {
            (None, self.cast(Cast::Bitcast, a, int))
        };
        // How many bits of the word belong to the fraction, and the exponent of numbers from a half to one.
        let (shift, bias) = if low.is_some() { (20, 1022) } else { (23, 126) };
        let field = if low.is_some() { 0x7ff } else { 0xff };
        let [shift, field, bias] = [shift, field, bias].map(|n: u32| self.int(n));
        let e = self.bin(Binary::LShr, high, shift);
        let e = self.bin(Binary::And, e, field);
        let e = self.sub(e, bias);
        let outside = self.bin(Binary::Shl, field, shift);
        let half = self.bin(Binary::Shl, bias, shift);
        let ones = self.int(u32::MAX);
        let outside = self.bin(Binary::Xor, outside, ones);
        let m = self.bin(Binary::And, high, outside);
        let m = self.bin(Binary::Or, m, half);
        let m = match low {
            Some(low) => self.join(s, low, m),
            None => self.cast(Cast::Bitcast, m, self.t.float),
        };
        // Zero has no such number, and neither has what is not finite.
        let zero = self.real(s, 0.0);
        let end = self.real(s, f64::INFINITY);
        let size = self.math(op::F_ABS, &[a]);
        let some = self.cmp(Pred::Ogt, size, zero);
        let finite = self.cmp(Pred::Olt, size, end);
        let good = self.bin(Binary::And, some, finite);
        let none = self.int(0);
        (self.select(good, m, a), self.select(good, e, none))
    }

    // Bit fields.

    /// How many bits of a field are inside of the number.
    fn field_size(&mut self, s: Scalar, offset: Value, count: Value) -> Value {
        let width = self.int(s.bits());
        let offset = self.min_max(Scalar::U32, false, offset, width);
        let room = self.sub(width, offset);
        self.min_max(Scalar::U32, false, count, room)
    }
    fn extract_bits(&mut self, s: Scalar, a: Value, offset: Value, count: Value) -> Value {
        let known = (self.out.as_int(offset), self.out.as_int(count));
        if let (Some(o), Some(n)) = known
            && s.bits() == 32
            && (1..32).contains(&n)
            && o + n <= 32
        {
            let op = if s.is_signed() { op::IBFE } else { op::UBFE };
            return self.math(op, &[count, offset, a]);
        }
        let n = self.field_size(s, offset, count);
        // The field goes to the highest bits and comes back, which fills the bits above it.
        let width = self.int(s.bits());
        let rest = self.sub(width, n);
        let [offset, rest] = [offset, rest].map(|v| self.convert(Scalar::U32, s, v));
        let v = self.shift(Binary::LShr, s, a, offset);
        let v = self.shift(Binary::Shl, s, v, rest);
        let back = if s.is_signed() {
            Binary::AShr
        } else {
            Binary::LShr
        };
        let v = self.shift(back, s, v, rest);
        let zero = self.int(0);
        let nothing = self.scalar(s, 0);
        let empty = self.cmp(Pred::Eq, n, zero);
        self.select(empty, nothing, v)
    }
    fn insert_bits(
        &mut self,
        s: Scalar,
        base: Value,
        new: Value,
        offset: Value,
        count: Value,
    ) -> Value {
        let known = (self.out.as_int(offset), self.out.as_int(count));
        if let (Some(o), Some(n)) = known
            && s.bits() == 32
            && (1..32).contains(&n)
            && o + n <= 32
        {
            return self.math(op::BFI, &[count, offset, new, base]);
        }
        let n = self.field_size(s, offset, count);
        let width = self.int(s.bits());
        let rest = self.sub(width, n);
        let [offset, rest] = [offset, rest].map(|v| self.convert(Scalar::U32, s, v));
        let ones = self.scalar(s, u64::MAX);
        let mask = self.shift(Binary::LShr, s, ones, rest);
        let mask = self.shift(Binary::Shl, s, mask, offset);
        let new = self.shift(Binary::Shl, s, new, offset);
        let new = self.bin(Binary::And, new, mask);
        let keep = self.bin(Binary::Xor, mask, ones);
        let old = self.bin(Binary::And, base, keep);
        let v = self.bin(Binary::Or, old, new);
        let zero = self.int(0);
        let empty = self.cmp(Pred::Eq, n, zero);
        self.select(empty, base, v)
    }

    // Conversions.

    /// Converts one number.
    pub fn convert(&mut self, from: Scalar, to: Scalar, v: Value) -> Value {
        if from == to {
            return v;
        }
        let ty = self.t.scalar(to);
        if to == Scalar::Bool {
            let zero = self.scalar(from, 0);
            return self.compare(Op::Ne, from, v, zero);
        }
        let op = match (from.is_float(), to.is_float()) {
            (true, true) => match from.bits() < to.bits() {
                true => Cast::FpExt,
                false => Cast::FpTrunc,
            },
            (true, false) if to.is_signed() => Cast::FpToSi,
            (true, false) => Cast::FpToUi,
            (false, true) if from.is_signed() => Cast::SiToFp,
            (false, true) => Cast::UiToFp,
            (false, false) if from == Scalar::Bool => Cast::ZExt,
            (false, false) => {
                if from.bits() == to.bits() {
                    return v;
                }
                match (from.bits() > to.bits(), from.is_signed()) {
                    (true, _) => Cast::Trunc,
                    (_, true) => Cast::SExt,
                    _ => Cast::ZExt,
                }
            }
        };
        self.cast(op, v, ty)
    }
    /// The same bits as numbers of another type and size.
    fn reinterpret(&mut self, from: Scalar, values: &[Value], to: Scalar) -> List<Value> {
        let (a, b) = (from.bits(), to.bits());
        let int = |bits: u32| match bits {
            16 => Scalar::U16,
            64 => Scalar::U64,
            _ => Scalar::U32,
        };
        if a == b && a != 64 {
            let ty = self.t.scalar(to);
            return values
                .iter()
                .map(|&v| self.cast(Cast::Bitcast, v, ty))
                .collect();
        }
        // Everything goes through integers of 32 bits, or of 16 if that is what there is.
        let mut words = List::new();
        for &v in values {
            match a {
                64 if from == to => words.push(v),
                64 => words.extend(self.split(from, v)),
                _ => {
                    let ty = self.t.scalar(int(a));
                    words.push(self.cast(Cast::Bitcast, v, ty));
                }
            }
        }
        if from == to {
            return words;
        }
        if a == 16 {
            words = words
                .chunks(2)
                .map(|p| {
                    let low = self.convert(Scalar::U16, Scalar::U32, p[0]);
                    let high = p.get(1).copied().unwrap_or(p[0]);
                    let high = self.convert(Scalar::U16, Scalar::U32, high);
                    let sixteen = self.int(16);
                    let high = self.bin(Binary::Shl, high, sixteen);
                    self.bin(Binary::Or, low, high)
                })
                .collect();
        }
        match b {
            64 => words
                .chunks(2)
                .map(|p| self.join(to, p[0], p.get(1).copied().unwrap_or(p[0])))
                .collect(),
            16 => {
                let mut out = List::new();
                let ty = self.t.scalar(to);
                for w in words {
                    let sixteen = self.int(16);
                    let high = self.bin(Binary::LShr, w, sixteen);
                    for half in [w, high] {
                        let v = self.convert(Scalar::U32, Scalar::U16, half);
                        out.push(self.cast(Cast::Bitcast, v, ty));
                    }
                }
                out
            }
            _ => {
                let ty = self.t.scalar(to);
                words
                    .iter()
                    .map(|&w| self.cast(Cast::Bitcast, w, ty))
                    .collect()
            }
        }
    }

    // Vectors and matrices as a whole.

    fn whole_vector(&mut self, i: &Inst, args: &[Val], s: Scalar) -> Option<List<Value>> {
        let a = self.leaves(args[0]);
        let n = a.len();
        let second = |e: &mut Self| match args.get(1) {
            Some(&b) => e.leaves(b),
            None => List::new(),
        };
        Some(match i.op {
            Op::BitCast => {
                let to = self.result_scalar(i);
                self.reinterpret(s, &a, to)
            }
            Op::Any | Op::All => {
                let op = if i.op == Op::Any {
                    Binary::Or
                } else {
                    Binary::And
                };
                let mut v = a[0];
                for &x in &a[1..] {
                    v = self.bin(op, v, x);
                }
                list![v]
            }
            Op::Pack => self.pack(Packing::from_bits(i.data), s, &a, self.result_scalar(i)),
            Op::Unpack => self.unpack(Packing::from_bits(i.data), a[0], s, self.result_scalar(i)),
            Op::Dot => {
                let b = second(self);
                list![self.dot(s, &a, &b)]
            }
            Op::Cross => {
                let b = second(self);
                let part = |e: &mut Self, i: usize, j: usize| {
                    let (x, y) = (e.mul(a[i], b[j]), e.mul(a[j], b[i]));
                    e.sub(x, y)
                };
                list![part(self, 1, 2), part(self, 2, 0), part(self, 0, 1)]
            }
            Op::Length => list![self.length_of(s, &a)],
            Op::Distance => {
                let b = second(self);
                let d: List<Value> = a.iter().zip(&b).map(|(&a, &b)| self.sub(a, b)).collect();
                list![self.length_of(s, &d)]
            }
            Op::Normalize if n == 1 => {
                let l = self.length_of(s, &a);
                list![self.div(s, a[0], l)]
            }
            Op::Normalize => {
                let d = self.dot(s, &a, &a);
                let l = self.math(op::RSQRT, &[d]);
                a.iter().map(|&x| self.mul(x, l)).collect()
            }
            Op::Reflect => {
                let b = second(self);
                let d = self.dot(s, &b, &a);
                let twice = self.add(d, d);
                a.iter()
                    .zip(&b)
                    .map(|(&i, &n)| {
                        let v = self.mul(twice, n);
                        self.sub(i, v)
                    })
                    .collect()
            }
            Op::Refract => {
                let b = second(self);
                let eta = self.leaf(args[2]);
                self.refract(s, &a, &b, eta)
            }
            Op::FaceForward => {
                let i = second(self);
                let ng = self.leaves(args[2]);
                let d = self.dot(s, &ng, &i);
                let zero = self.real(s, 0.0);
                let towards = self.cmp(Pred::Olt, d, zero);
                a.iter()
                    .map(|&x| {
                        let n = self.negate(s, x);
                        self.select(towards, x, n)
                    })
                    .collect()
            }
            Op::MatMul => {
                let b = second(self);
                let (left, right) = (self.ty(args[0]), self.ty(args[1]));
                self.product(s, (&a, left), (&b, right))
            }
            Op::Transpose => {
                let Type::Matrix { rows, cols, .. } = self.ty(args[0]) else {
                    return Some(a);
                };
                let (rows, cols) = (rows as usize, cols as usize);
                (0..rows * cols)
                    .map(|k| a[k % rows * cols + k / rows])
                    .collect()
            }
            Op::Determinant => {
                let n = (1..=4).find(|k| k * k == a.len()).unwrap_or(1);
                list![self.determinant(&a, n)]
            }
            _ => return None,
        })
    }
    pub fn dot(&mut self, s: Scalar, a: &[Value], b: &[Value]) -> Value {
        if matches!(s, Scalar::F16 | Scalar::F32) && (2..=4).contains(&a.len()) {
            let op = [op::DOT2, op::DOT3, op::DOT4][a.len() - 2];
            let args: List<Value> = a.iter().chain(b).copied().collect();
            return self.math(op, &args);
        }
        self.sum(s, a, b)
    }
    /// The sum of the products.
    fn sum(&mut self, s: Scalar, a: &[Value], b: &[Value]) -> Value {
        let mut v = self.mul(a[0], b[0]);
        for (&x, &y) in a.iter().zip(b).skip(1) {
            v = self.mad(s, x, y, v);
        }
        v
    }
    fn length_of(&mut self, s: Scalar, a: &[Value]) -> Value {
        if let [one] = *a {
            return self.math(op::F_ABS, &[one]);
        }
        let d = self.dot(s, a, a);
        self.math(op::SQRT, &[d])
    }
    fn refract(&mut self, s: Scalar, i: &[Value], n: &[Value], eta: Value) -> List<Value> {
        let (zero, one) = (self.real(s, 0.0), self.real(s, 1.0));
        let cos = self.dot(s, n, i);
        let square = self.mul(cos, cos);
        let rest = self.sub(one, square);
        let etas = self.mul(eta, eta);
        let rest = self.mul(etas, rest);
        let k = self.sub(one, rest);
        let through = self.cmp(Pred::Oge, k, zero);
        let along = self.mul(eta, cos);
        let root = self.math(op::SQRT, &[k]);
        let along = self.add(along, root);
        i.iter()
            .zip(n)
            .map(|(&i, &n)| {
                let (x, y) = (self.mul(eta, i), self.mul(along, n));
                let v = self.sub(x, y);
                self.select(through, v, zero)
            })
            .collect()
    }
    fn product(&mut self, s: Scalar, a: (&[Value], Type), b: (&[Value], Type)) -> List<Value> {
        let shape = |t: Type, n: usize, is_row: bool| match t {
            Type::Matrix { rows, cols, .. } => (rows as usize, cols as usize),
            _ if is_row => (1, n),
            _ => (n, 1),
        };
        let (rows, inner) = shape(a.1, a.0.len(), true);
        let (_, cols) = shape(b.1, b.0.len(), false);
        let mut out = List::new();
        for r in 0..rows {
            for c in 0..cols {
                let row = &a.0[r * inner..(r + 1) * inner];
                let col: List<Value> = (0..inner).map(|k| b.0[k * cols + c]).collect();
                out.push(self.sum(s, row, &col));
            }
        }
        out
    }
    /// Expands along the first row. The size is at most four, which bounds the recursion.
    fn determinant(&mut self, m: &[Value], n: usize) -> Value {
        if n == 1 {
            return m[0];
        }
        let mut sum = None;
        for c in 0..n {
            let minor: List<Value> = (n..n * n).filter(|k| k % n != c).map(|k| m[k]).collect();
            let d = self.determinant(&minor, n - 1);
            let part = self.mul(m[c], d);
            sum = Some(match sum {
                None => part,
                Some(s) if c % 2 == 1 => self.sub(s, part),
                Some(s) => self.add(s, part),
            });
        }
        sum.unwrap_or(m[0])
    }

    // Several numbers in one integer.

    fn pack(&mut self, p: Packing, s: Scalar, a: &[Value], to: Scalar) -> List<Value> {
        let bits = if a.len() == 2 { 16 } else { 8 };
        let mask = self.int((1 << bits) - 1);
        let mut sum = self.int(0);
        for (k, &v) in a.iter().enumerate() {
            let field = match p {
                Packing::Unorm4x8 | Packing::Unorm2x16 => {
                    let v = self.math(op::SATURATE, &[v]);
                    let v = self.times(s, v, ((1u32 << bits) - 1) as f64);
                    let v = self.math(op::ROUND_NE, &[v]);
                    self.convert(s, Scalar::U32, v)
                }
                Packing::Snorm4x8 | Packing::Snorm2x16 => {
                    let (low, high) = (self.real(s, -1.0), self.real(s, 1.0));
                    let v = self.min_max(s, true, v, low);
                    let v = self.min_max(s, false, v, high);
                    let v = self.times(s, v, ((1u32 << (bits - 1)) - 1) as f64);
                    let v = self.math(op::ROUND_NE, &[v]);
                    let v = self.convert(s, Scalar::I32, v);
                    self.bin(Binary::And, v, mask)
                }
                Packing::Half2x16 => {
                    let v = self.convert(s, Scalar::F32, v);
                    self.dx_call(op::LEGACY_F32_TO_F16, self.t.void, &[v])
                }
                Packing::Uint4x8 | Packing::Int4x8 => {
                    let v = self.convert(s, Scalar::U32, v);
                    self.bin(Binary::And, v, mask)
                }
                Packing::ClampU8 | Packing::ClampS8 => {
                    let (low, high) = if p == Packing::ClampU8 {
                        (0, 255)
                    } else {
                        (-128, 127)
                    };
                    let high = self.scalar(s, high);
                    let mut v = v;
                    if s.is_signed() {
                        let low = self.scalar(s, low as i64 as u64);
                        v = self.min_max(s, true, v, low);
                    }
                    let v = self.min_max(s, false, v, high);
                    let v = self.convert(s, Scalar::U32, v);
                    self.bin(Binary::And, v, mask)
                }
            };
            let shift = self.int(k as u32 * bits);
            let field = self.bin(Binary::Shl, field, shift);
            sum = self.bin(Binary::Or, sum, field);
        }
        list![self.convert(Scalar::U32, to, sum)]
    }
    fn unpack(&mut self, p: Packing, v: Value, s: Scalar, to: Scalar) -> List<Value> {
        let v = self.convert(s, Scalar::U32, v);
        let count = match p {
            Packing::Unorm2x16 | Packing::Snorm2x16 | Packing::Half2x16 => 2,
            _ => 4,
        };
        let bits = 32 / count;
        let mask = self.int(((1u64 << bits) - 1) as u32);
        let up = |k: u32| 32 - bits * (k + 1);
        (0..count)
            .map(|k| {
                let shift = self.int(k * bits);
                match p {
                    Packing::Unorm4x8
                    | Packing::Unorm2x16
                    | Packing::Half2x16
                    | Packing::Uint4x8
                    | Packing::ClampU8 => {
                        let field = self.bin(Binary::LShr, v, shift);
                        let field = self.bin(Binary::And, field, mask);
                        match p {
                            Packing::Half2x16 => {
                                let f = self.dx_call(op::LEGACY_F16_TO_F32, self.t.void, &[field]);
                                self.convert(Scalar::F32, to, f)
                            }
                            Packing::Uint4x8 | Packing::ClampU8 => {
                                self.convert(Scalar::U32, to, field)
                            }
                            _ => {
                                let f = self.convert(Scalar::U32, to, field);
                                let end = self.real(to, ((1u32 << bits) - 1) as f64);
                                self.div(to, f, end)
                            }
                        }
                    }
                    _ => {
                        // The field goes to the highest bits first, so that the shift back copies its sign.
                        let (left, right) = (self.int(up(k)), self.int(32 - bits));
                        let field = self.bin(Binary::Shl, v, left);
                        let field = self.bin(Binary::AShr, field, right);
                        if !matches!(p, Packing::Snorm4x8 | Packing::Snorm2x16) {
                            return self.convert(Scalar::I32, to, field);
                        }
                        let f = self.convert(Scalar::I32, to, field);
                        let end = self.real(to, ((1u32 << (bits - 1)) - 1) as f64);
                        let f = self.div(to, f, end);
                        let low = self.real(to, -1.0);
                        self.min_max(to, true, f, low)
                    }
                }
            })
            .collect()
    }
}
