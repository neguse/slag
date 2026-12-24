//! Cooperative vectors and memory: loads, stores, and products with matrices.
//!
//! A product is what its definition says: every number is converted to the type of the result, and the rows add up from their first column on.
//! The orders that a device chooses for itself are those of rows here, because the host has no other way to write them.
//! What is added to memory is added number by number, so nothing is lost between threads that add to the same place.

use crate::compute::{each, unsupported};
use crate::layout::{Kind, Leaf};
use crate::machine::{Code, Strand, World};
use crate::memory::{Pointer, Tag};
use crate::program::Program;
use crate::{Fault, scalar};
use slag_base::{List, Loc};
use slag_ir::coop::{mul, outer};
use slag_ir::*;

/// A matrix in memory, for one thread.
struct Matrix {
    start: Pointer,
    kind: Component,
    /// Whether the numbers of a column are neighbours.
    by_columns: bool,
    stride: u64,
}

impl Matrix {
    /// Puts the lines next to each other when the device would have arranged them, because a stride means nothing then.
    fn arranged(mut self, order: MatrixOrder, rows: u64, columns: u64) -> Matrix {
        if matches!(order, MatrixOrder::Inference | MatrixOrder::Training) {
            let numbers = if self.by_columns { rows } else { columns };
            self.stride = numbers * bytes_of(self.kind.scalar());
        }
        self
    }
    fn at(&self, row: u64, column: u64) -> Pointer {
        let (line, k) = match self.by_columns {
            true => (column, row),
            false => (row, column),
        };
        let within = k * bytes_of(self.kind.scalar());
        self.start
            .moved(line.wrapping_mul(self.stride).wrapping_add(within))
    }
}

fn bytes_of(s: Scalar) -> u64 {
    s.bits().div_ceil(8) as u64
}

fn number(s: Scalar) -> [Leaf; 1] {
    [Leaf {
        kind: Kind::Scalar(s),
        offset: 0,
    }]
}

impl<P: Expanded> Program<'_, P> {
    /// The type and the length of a cooperative vector.
    fn vector(&self, body: &Body<P>, v: Val) -> (Scalar, u32) {
        match self.type_of(body, v) {
            Type::CoopVec { scalar, len } => (scalar, len),
            _ => (Scalar::U32, 0),
        }
    }
}

impl Strand {
    pub fn cooperate<P: Expanded>(
        &mut self,
        w: &mut World<P>,
        c: Code<P>,
        id: InstId,
    ) -> Result<(), Fault> {
        let i = &c.body.insts[id];
        let args = c.body.args(id);
        let vector = |v: Val| c.program.vector(c.body, v);
        match i.op {
            Op::CoopLoad => {
                let out = i.results.at(0);
                let Type::CoopVec { scalar, len } = c.program.module.types.get(c.body.values[out])
                else {
                    return Err(unsupported(i, "a load of this type"));
                };
                let (out, leaves) = (self.value_slot(c, out), numbers(scalar, len));
                each!(self, t, {
                    let p = self.place(c, args[0], args[1], t);
                    self.load_into(w, p, &leaves, t, i.loc, out);
                });
            }
            Op::CoopStore => {
                let (scalar, len) = vector(args[2]);
                let (from, leaves) = (self.slot(c, args[2]), numbers(scalar, len));
                each!(self, t, {
                    let p = self.place(c, args[0], args[1], t);
                    self.store(w, p, &leaves, t, i.loc, |s, k| Some(s.get(from + k, t)));
                });
            }
            Op::CoopMul => self.multiply(w, c, i, args)?,
            Op::CoopOuter => {
                let ((scalar, rows), (_, columns)) = (vector(args[2]), vector(args[3]));
                let (a, b) = (self.slot(c, args[2]), self.slot(c, args[3]));
                each!(self, t, {
                    let order = self.matrix_order(c, i, args[outer::ORDER], t)?;
                    let matrix = Matrix {
                        start: self.place(c, args[0], args[1], t),
                        kind: self.kind(c, i, args[outer::KIND], t)?,
                        by_columns: order == MatrixOrder::Columns,
                        stride: self.get(self.slot(c, args[outer::STRIDE]), t),
                    };
                    let matrix = matrix.arranged(order, rows.into(), columns.into());
                    let to = matrix.kind.scalar();
                    for row in 0..rows {
                        w.meter.work(columns as usize);
                        w.meter.check().map_err(Fault::Stop)?;
                        let x = self.get(a + row as usize, t);
                        for column in 0..columns {
                            let y = self.get(b + column as usize, t);
                            let more = scalar::cast(scalar, to, scalar::mul(scalar, x, y));
                            let p = matrix.at(row.into(), column.into());
                            self.add_to(w, p, to, more, t, i.loc);
                        }
                    }
                });
            }
            Op::CoopSum => {
                let (scalar, len) = vector(args[2]);
                let from = self.slot(c, args[2]);
                each!(self, t, {
                    let start = self.place(c, args[0], args[1], t);
                    for k in 0..len {
                        let p = start.moved(k as u64 * bytes_of(scalar));
                        let more = self.get(from + k as usize, t);
                        self.add_to(w, p, scalar, more, t, i.loc);
                    }
                });
            }
            _ => return Err(unsupported(i, "this instruction")),
        }
        Ok(())
    }

    fn multiply<P: Expanded>(
        &mut self,
        w: &mut World<P>,
        c: Code<P>,
        i: &Inst,
        args: &[Val],
    ) -> Result<(), Fault> {
        let out = i.results.at(0);
        let Type::CoopVec { scalar, len: rows } = c.program.module.types.get(c.body.values[out])
        else {
            return Err(unsupported(i, "a product of this type"));
        };
        let out = self.value_slot(c, out);
        let (input_type, input_len) = c.program.vector(c.body, args[mul::INPUT]);
        let input = self.slot(c, args[mul::INPUT]);
        let mut line: List<u64> = List::new();
        each!(self, t, {
            let order = self.matrix_order(c, i, args[mul::ORDER], t)?;
            let transposed = self.get(self.slot(c, args[mul::TRANSPOSED]), t) != 0;
            let matrix = Matrix {
                start: self.place(c, args[mul::MATRIX], args[mul::MATRIX + 1], t),
                kind: self.kind(c, i, args[mul::MATRIX_KIND], t)?,
                by_columns: transposed != (order == MatrixOrder::Columns),
                stride: self.get(self.slot(c, args[mul::STRIDE]), t),
            };
            let kind = self.kind(c, i, args[mul::INPUT_KIND], t)?;
            let columns = self.get(self.slot(c, args[mul::COLUMNS]), t) as usize;
            let matrix = matrix.arranged(order, rows.into(), columns as u64);
            if columns > input_len as usize * kind.packed() as usize {
                return Err(unsupported(i, "more columns than the input has numbers"));
            }
            line.clear();
            line.extend((0..columns).map(|k| {
                if kind.packed() == 1 {
                    return scalar::cast(input_type, scalar, self.get(input + k, t));
                }
                let four = scalar::cast(input_type, Scalar::U32, self.get(input + k / 4, t));
                let part = kind.scalar();
                scalar::cast(part, scalar, part.wrap(four >> (8 * (k % 4)) & 0xff))
            }));
            let bias = match args.get(mul::BIAS) {
                Some(&bias) => Some((
                    self.place(c, bias, args[mul::BIAS + 1], t),
                    self.kind(c, i, args[mul::BIAS_KIND], t)?.scalar(),
                )),
                None => None,
            };
            for row in 0..rows as u64 {
                w.meter.work(columns);
                w.meter.check().map_err(Fault::Stop)?;
                let mut sum = scalar::cast(Scalar::U32, scalar, 0);
                for (column, &x) in line.iter().enumerate() {
                    let p = matrix.at(row, column as u64);
                    let n = self.read_as(w, p, matrix.kind.scalar(), scalar, t, i.loc);
                    sum = scalar::add(scalar, sum, scalar::mul(scalar, n, x));
                }
                if let Some((start, kind)) = bias {
                    let p = start.moved(row * bytes_of(kind));
                    let more = self.read_as(w, p, kind, scalar, t, i.loc);
                    sum = scalar::add(scalar, sum, more);
                }
                self.set(out + row as usize, t, sum);
            }
        });
        Ok(())
    }

    /// The memory that a buffer or an address names, from so many bytes on.
    fn place<P: Expanded>(&self, c: Code<P>, v: Val, offset: Val, t: usize) -> Pointer {
        let (slot, by) = (self.slot(c, v), self.get(self.slot(c, offset), t));
        match c.program.type_of(c.body, v) {
            Type::Ptr { .. } => self.pointer(slot, t).moved(by),
            _ => Pointer::new(Tag::Buffer, self.get(slot, t) as u32, by),
        }
    }
    fn kind<P: Expanded>(
        &self,
        c: Code<P>,
        i: &Inst,
        v: Val,
        t: usize,
    ) -> Result<Component, Fault> {
        let n = self.get(self.slot(c, v), t);
        let kind = Component::ALL.get(n as usize).copied();
        kind.ok_or_else(|| unsupported(i, "a component type with this number"))
    }
    fn matrix_order<P: Expanded>(
        &self,
        c: Code<P>,
        i: &Inst,
        v: Val,
        t: usize,
    ) -> Result<MatrixOrder, Fault> {
        let n = self.get(self.slot(c, v), t);
        let order = MatrixOrder::ALL.get(n as usize).copied();
        order.ok_or_else(|| unsupported(i, "a matrix layout with this number"))
    }

    fn read_as<P: Expanded>(
        &self,
        w: &mut World<P>,
        p: Pointer,
        from: Scalar,
        to: Scalar,
        t: usize,
        loc: Loc,
    ) -> u64 {
        let mut n = 0;
        if let Some(e) = self.load(w, p, &number(from), t, |_, v| n = v) {
            w.event(e, loc);
        }
        scalar::cast(from, to, n)
    }
    fn add_to<P: Expanded>(
        &mut self,
        w: &mut World<P>,
        p: Pointer,
        s: Scalar,
        more: u64,
        t: usize,
        loc: Loc,
    ) {
        let sum = scalar::add(s, self.read_as(w, p, s, s, t, loc), more);
        self.store(w, p, &number(s), t, loc, |_, _| Some(sum));
    }
}

/// The places of numbers that lie one after the other.
fn numbers(s: Scalar, count: u32) -> List<Leaf> {
    let leaf = |k: u32| Leaf {
        kind: Kind::Scalar(s),
        offset: k as u64 * bytes_of(s),
    };
    (0..count).map(leaf).collect()
}
