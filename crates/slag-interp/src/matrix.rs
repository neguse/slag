//! Cooperative matrices, whose numbers are spread over the threads of a wave or a group.
//!
//! The numbers are counted row by row. Each thread holds as many of them as the others, one after the other, and lane 0 has the first ones.
//! The threads count in the order in which they run, which is that of their lanes. In a group of quads this is not the order of their numbers in the group.
//! Where the last threads have room for more than there are, their places hold ones, so that a loop over all places never divides by zero because of them.
//!
//! The language wants all threads of a matrix to run these instructions together. If some are missing, their numbers are what they were before.

use crate::compute::{each, unsupported};
use crate::layout::{Kind, Leaf};
use crate::machine::{Code, Strand, World};
use crate::memory::{Pointer, Tag};
use crate::{Event, Fault, limit, scalar, shapes};
use slag_base::{List, Loc, Span, text};
use slag_ir::*;

/// How the numbers of a matrix are spread over threads.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Spread {
    pub scalar: Scalar,
    pub rows: usize,
    pub columns: usize,
    /// How many threads have the matrix together.
    threads: usize,
    /// How many places each of them has.
    pub each: usize,
}

impl Spread {
    /// The matrix that a thread belongs to, among those of its group, and its place among the threads of it.
    fn place_of(&self, thread: usize) -> (usize, usize) {
        (thread / self.threads, thread % self.threads)
    }
    /// The row and the column of a number of a thread. The row is behind the last one if there is no such number.
    pub fn number_of(&self, thread: usize, index: usize) -> (usize, usize) {
        let n = self.place_of(thread).1 * self.each + index;
        (n / self.columns.max(1), n % self.columns.max(1))
    }
    fn len(&self) -> usize {
        self.rows * self.columns
    }
}

/// Memory for matrices, for one thread.
pub struct Elements {
    start: Pointer,
    /// The bytes from one element to the next.
    step: u64,
    /// The bytes of an element without what the layout puts behind it.
    size: u64,
}

impl Elements {
    pub fn at(&self, element: u64) -> Pointer {
        self.start.moved(element.wrapping_mul(self.step))
    }
}

/// Where the numbers of a matrix lie in memory, for one thread.
struct Lines {
    start: Pointer,
    stride: u64,
    by_columns: bool,
    /// The bytes of a number.
    size: u64,
}

impl Lines {
    fn at(&self, row: usize, column: usize) -> Pointer {
        let (line, k) = match self.by_columns {
            true => (column, row),
            false => (row, column),
        };
        let line = (line as u64).wrapping_mul(self.stride);
        self.start.moved(line.wrapping_add(k as u64 * self.size))
    }
}

pub fn number(s: Scalar) -> [Leaf; 1] {
    [Leaf::new(Kind::Scalar(s), 0)]
}

impl<P: Expanded> World<'_, P> {
    /// How a matrix is spread over the threads that run now.
    pub fn spread(&self, t: Type, i: &Inst) -> Result<Spread, Fault> {
        let Type::CoopMat {
            scalar,
            rows,
            cols,
            scope,
            ..
        } = t
        else {
            return Err(unsupported(i, "a cooperative matrix of this type"));
        };
        let span = Span::at(i.loc, 0);
        if !self.systems.is_empty() {
            return Err(unsupported(i, "a cooperative matrix outside of a group"));
        }
        let wave = self.wave() as usize;
        let threads = match scope {
            Scope::Invocation => 1,
            Scope::Workgroup => self.size,
            Scope::Subgroup if self.size > wave && !self.size.is_multiple_of(wave) => {
                let message = text!(
                    "a wave of {wave} threads has cooperative matrices, but the group has {} threads",
                    self.size
                );
                return Err(limit(span, message)
                    .help("give the group a multiple of the threads of a wave")
                    .into());
            }
            Scope::Subgroup => wave.min(self.size),
            _ => {
                return Err(unsupported(
                    i,
                    "a cooperative matrix that is larger than a group",
                ));
            }
        };
        let (rows, columns) = (rows as usize, cols as usize);
        let each = (rows * columns).div_ceil(threads.max(1));
        if each as u64 > self.program.room_of(t) {
            let message = text!("the program was prepared for waves with more than {wave} threads");
            return Err(limit(span, message)
                .help("prepare it for the waves that it runs with")
                .into());
        }
        Ok(Spread {
            scalar,
            rows,
            columns,
            threads: threads.max(1),
            each,
        })
    }
}

impl Strand {
    /// Runs an instruction on whole matrices.
    pub fn matrices<P: Expanded>(
        &mut self,
        w: &mut World<P>,
        c: Code<P>,
        id: InstId,
    ) -> Result<(), Fault> {
        let i = &c.body.insts[id];
        let args = c.body.args(id);
        let first = self.first as usize;
        let given = |k: usize| c.program.type_of(c.body, args[k]);
        let out = i.results.first().map_or(0, |v| self.value_slot(c, v));
        let result = i.results.first();
        let result = result.map(|v| c.program.module.types.get(c.body.values[v]));
        let arg = |k: usize| self.slot(c, args[k]);
        match i.op {
            Op::CoopMatLength => {
                let each = w.spread(given(0), i)?.each as u64;
                each!(self, t, { self.set(out, t, each) });
            }
            Op::CoopMatPlace => {
                let (s, index) = (w.spread(given(0), i)?, arg(1));
                each!(self, t, {
                    let (row, column) = s.number_of(first + t, self.get(index, t) as usize);
                    self.set(out, t, row as u64);
                    self.set(out + 1, t, column as u64);
                });
            }
            Op::CoopMatElem => {
                // The threads that hold no number of the result have left the loop around this. Their numbers are older than the loop.
                let (s, m) = (w.spread(given(0), i)?, arg(0));
                let (row, column) = (arg(1), arg(2));
                each!(self, t, {
                    let [row, column] = [row, column].map(|k| self.get(k, t) as usize);
                    let unit = s.place_of(first + t).0;
                    let v = match row < s.rows && column < s.columns {
                        true => self.number_at(&s, m, unit, row * s.columns + column),
                        false => {
                            w.event(Event::ReadOutside, i.loc);
                            0
                        }
                    };
                    self.set(out, t, v);
                });
            }
            Op::CoopMatLoad => {
                let s = w.spread(result.unwrap_or(Type::Void), i)?;
                self.count_work(w, s.each)?;
                each!(self, t, {
                    let lines = self.lines(c, i, &s, t)?;
                    for k in 0..s.each {
                        let (row, column) = s.number_of(first + t, k);
                        let v = match row < s.rows {
                            true => self.read_number(w, lines.at(row, column), s.scalar, t, i.loc),
                            false => one(s.scalar),
                        };
                        self.set(out + k, t, v);
                    }
                });
            }
            Op::CoopMatStore => {
                let (s, from) = (w.spread(given(4), i)?, arg(4));
                self.count_work(w, s.each)?;
                each!(self, t, {
                    let lines = self.lines(c, i, &s, t)?;
                    for k in 0..s.each {
                        let (row, column) = s.number_of(first + t, k);
                        if row < s.rows {
                            let v = self.get(from + k, t);
                            let p = lines.at(row, column);
                            self.store(w, p, &number(s.scalar), t, i.loc, |_, _| Some(v));
                        }
                    }
                });
            }
            Op::CoopMatTranspose => {
                let from = w.spread(given(0), i)?;
                let to = w.spread(result.unwrap_or(Type::Void), i)?;
                let m = arg(0);
                self.count_work(w, to.each)?;
                each!(self, t, {
                    let unit = to.place_of(first + t).0;
                    self.expect_all(w, &from, unit, i.loc);
                    for k in 0..to.each {
                        let (row, column) = to.number_of(first + t, k);
                        let v = match row < to.rows {
                            true => self.number_at(&from, m, unit, column * from.columns + row),
                            false => one(to.scalar),
                        };
                        self.set(out + k, t, v);
                    }
                });
            }
            Op::CoopMatMulAdd => {
                let [a, b, sum] = [0, 1, 2].map(|k| w.spread(given(k), i));
                let to = w.spread(result.unwrap_or(Type::Void), i)?;
                let factors = [(a?, arg(0)), (b?, arg(1))];
                self.multiply_matrices(w, i, factors, (sum?, arg(2)), (to, out))?;
            }
            _ => return Err(unsupported(i, "this instruction")),
        }
        Ok(())
    }

    fn multiply_matrices<P: Expanded>(
        &mut self,
        w: &mut World<P>,
        i: &Inst,
        [(a, a_slot), (b, b_slot)]: [(Spread, usize); 2],
        (sum, sum_slot): (Spread, usize),
        (to, out): (Spread, usize),
    ) -> Result<(), Fault> {
        let first = self.first as usize;
        let s = to.scalar;
        self.count_work(w, to.each.saturating_mul(a.columns))?;
        // The factors of one matrix after the other, in the type of the result.
        let mut factors: Option<(usize, [List<u64>; 2])> = None;
        each!(self, t, {
            let unit = to.place_of(first + t).0;
            if factors.as_ref().is_none_or(|f| f.0 != unit) {
                self.expect_all(w, &a, unit, i.loc);
                w.meter.work(a.len() + b.len());
                w.meter.check().map_err(Fault::Stop)?;
                let whole = [(a, a_slot), (b, b_slot)].map(|(m, slot)| {
                    let numbers = 0..m.len();
                    let one = |n| scalar::cast(m.scalar, s, self.number_at(&m, slot, unit, n));
                    numbers.map(one).collect()
                });
                factors = Some((unit, whole));
            }
            let Some((_, [left, right])) = &factors else {
                continue;
            };
            for k in 0..to.each {
                let (row, column) = to.number_of(first + t, k);
                if row >= to.rows {
                    self.set(out + k, t, one(s));
                    continue;
                }
                let more = scalar::cast(sum.scalar, s, self.get(sum_slot + k, t));
                let pairs = (0..a.columns)
                    .map(|n| (left[row * a.columns + n], right[n * b.columns + column]));
                let v = if i.data != 0 && s.is_int() {
                    let mut sum = Wide::default();
                    pairs.for_each(|(x, y)| sum.add_product(s, x, y));
                    sum.add_product(s, more, 1);
                    in_range(s, sum.value())
                } else {
                    let products = pairs.map(|(x, y)| scalar::mul(s, x, y));
                    let zero = scalar::cast(Scalar::U32, s, 0);
                    scalar::add(s, products.fold(zero, |x, y| scalar::add(s, x, y)), more)
                };
                self.set(out + k, t, v);
            }
        });
        Ok(())
    }

    /// A number of a whole matrix, wherever it is. `unit` says which of the matrices of the group is meant.
    fn number_at(&self, s: &Spread, slot: usize, unit: usize, n: usize) -> u64 {
        let thread = unit * s.threads + n / s.each;
        match thread.checked_sub(self.first as usize) {
            Some(t) if t < self.count => self.get(slot + n % s.each, t),
            _ => 0,
        }
    }
    /// Notes it if some of the threads of a matrix are missing.
    fn expect_all<P: Expanded>(&self, w: &mut World<P>, s: &Spread, unit: usize, loc: Loc) {
        let first = self.first as usize;
        let active = self.lanes[self.active.start..self.active.end].iter();
        let here = active.filter(|&&t| s.place_of(first + t as usize).0 == unit);
        if here.count() != s.threads {
            w.event(Event::Undefined, loc);
        }
    }
    fn count_work<P: Expanded>(&self, w: &mut World<P>, each: usize) -> Result<(), Fault> {
        w.meter.work(self.active.len().saturating_mul(each));
        w.meter.check().map_err(Fault::Stop)
    }

    /// Where the memory of a load or a store is.
    fn lines<P: Expanded>(
        &self,
        c: Code<P>,
        i: &Inst,
        s: &Spread,
        t: usize,
    ) -> Result<Lines, Fault> {
        let args = c.body.args.slice(i.args);
        let size = s.scalar.bits().div_ceil(8) as u64;
        let all = self.elements(c, i, args[0], size, t)?;
        let [element, stride, order] = [1, 2, 3].map(|k| self.get(self.slot(c, args[k]), t));
        Ok(Lines {
            start: all.at(element),
            // SPIR-V ignores the stride of the array here, so a line can begin where a layout with padding has no element.
            stride: stride.wrapping_mul(all.size),
            by_columns: order == MatrixOrder::Columns as u64,
            size,
        })
    }
    /// The elements of a place for matrices.
    /// `size` is that of a number, which raw buffers count.
    pub fn elements<P: Expanded>(
        &self,
        c: Code<P>,
        i: &Inst,
        place: Val,
        size: u64,
        t: usize,
    ) -> Result<Elements, Fault> {
        let slot = self.slot(c, place);
        let of = c.program.type_of(c.body, place);
        let memory = &*c.program.memory;
        let types = &c.program.module.types;
        // Without the padding that a layout puts behind an element.
        let packed = |t: TypeId| match types.get(t) {
            Type::Scalar(s) | Type::Vector(s, 1) => Ok(s.bits().div_ceil(8) as u64),
            Type::Vector(s, n) => Ok(s.bits().div_ceil(8) as u64 * n as u64),
            _ => Err(unsupported(
                i,
                "a cooperative matrix in elements of this type",
            )),
        };
        let buffer = |at| Pointer::new(Tag::Buffer, self.get(slot, t) as u32, 0).advanced(at, 0);
        let (start, step, size) = match of {
            Type::StructuredBuffer { elem, .. } => {
                let inside = shapes::inside(self.get(slot, t), memory.of_buffer(types, of));
                let (start, step) = c.program.elements_of(inside, c.program.open_member(of));
                (buffer(start), step, packed(elem)?)
            }
            Type::ByteBuffer { .. } => (buffer(0), size, size),
            Type::Ptr { to, .. } => {
                let p = self.pointer(slot, t);
                let shape = memory.at(p, memory.behind(of));
                let (step, size) = match types.get(to) {
                    Type::Array { elem, .. } | Type::RuntimeArray { elem, .. } => {
                        let step = memory.elements(shape).map_or(0, |e| e.bytes);
                        (step, packed(elem)?)
                    }
                    _ => (memory.step(shape), packed(to)?),
                };
                // A variable whose address goes to such an instruction lies in bytes.
                if matches!(p.tag, Tag::Local | Tag::Shared | Tag::Table) {
                    return Err(unsupported(i, "a cooperative matrix in this memory"));
                }
                (p, step, size)
            }
            _ => return Err(unsupported(i, "a cooperative matrix in this memory")),
        };
        Ok(Elements { start, step, size })
    }
    pub fn read_number<P: Expanded>(
        &self,
        w: &mut World<P>,
        p: Pointer,
        s: Scalar,
        t: usize,
        loc: Loc,
    ) -> u64 {
        let mut n = 0;
        if let Some(e) = self.load(w, p, &number(s), t, |_, v| n = v) {
            w.event(e, loc);
        }
        n
    }
}

/// What a place without a number holds.
pub fn one(s: Scalar) -> u64 {
    scalar::cast(Scalar::U32, s, 1)
}

/// An exact sum of products. The product of two numbers of 64 bits fills 128 bits, which leaves no room for a sum.
#[derive(Clone, Copy, Default)]
struct Wide {
    /// The bits above the lowest 64, with the sign.
    high: i128,
    /// The lowest 64 bits of all products.
    low: i128,
}

impl Wide {
    fn add_product(&mut self, s: Scalar, x: u64, y: u64) {
        let (high, low) = if s.is_signed() {
            let n = x as i64 as i128 * y as i64 as i128;
            (n >> 64, n as u64)
        } else {
            let n = x as u128 * y as u128;
            ((n >> 64) as i128, n as u64)
        };
        self.high += high;
        self.low += low as i128;
    }
    /// The sum, or a number beyond the range of every type if it is that large.
    fn value(self) -> i128 {
        let high = self.high + (self.low >> 64);
        match i64::try_from(high) {
            Ok(high) => (high as i128) << 64 | self.low as u64 as i128,
            Err(_) if high < 0 => i128::MIN,
            Err(_) => i128::MAX,
        }
    }
}

/// The integer of the type that is closest to a value.
fn in_range(s: Scalar, value: i128) -> u64 {
    let bits = s.bits() - s.is_signed() as u32;
    let most = (1i128 << bits) - 1;
    let least = if s.is_signed() { -most - 1 } else { 0 };
    s.wrap(value.clamp(least, most) as u64)
}
