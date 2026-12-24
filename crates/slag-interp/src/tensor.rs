//! Tensors: arrays with several dimensions, from which cooperative matrices are loaded.
//!
//! A layout has five numbers for each dimension and the number to use outside: `[sizes, strides, spans, offsets, blocks, value]`.
//! A view has two for each and four for the clipping: `[sizes, strides, first row, rows, first column, columns]`.

use crate::compute::{each, unsupported};
use crate::machine::{Code, Strand, World};
use crate::matrix::{number, one};
use crate::{Event, Fault};
use slag_base::List;
use slag_ir::coop::TENSOR_DIMS;
use slag_ir::*;

/// How many numbers a layout or a view has.
pub fn slots_of(t: Type) -> Option<u64> {
    match t {
        Type::TensorLayout { dims, .. } => Some(5 * dims as u64 + 1),
        Type::TensorView { dims, .. } => Some(2 * dims as u64 + 4),
        _ => None,
    }
}

/// Where a part of a layout or a view with so many dimensions starts. Where a layout has its slices, a view has its clipping.
fn part_at(part: TensorPart, dims: usize) -> usize {
    dims * match part {
        TensorPart::Dimension => 0,
        TensorPart::Stride => 1,
        TensorPart::Slice | TensorPart::Clip => 2,
        TensorPart::BlockSize => 4,
        TensorPart::ClampValue => 5,
    }
}

/// The numbers of a layout or a view that nobody has set: blocks of one number, and nothing clipped.
fn first_numbers(t: Type) -> List<u64> {
    let mut all: List<u64> = (0..slots_of(t).unwrap_or(0)).map(|_| 0).collect();
    match t {
        Type::TensorLayout { dims, .. } => {
            let start = part_at(TensorPart::BlockSize, dims.into());
            all[start..start + dims as usize].fill(1);
        }
        Type::TensorView { dims, .. } => {
            let start = part_at(TensorPart::Clip, dims.into());
            for count in [start + 1, start + 3] {
                all[count] = u32::MAX.into();
            }
        }
        _ => {}
    }
    all
}

type Numbers = [u64; TENSOR_DIMS];

/// A layout and a view, for one thread. Numbers of dimensions that do not exist are zero.
struct Tensor {
    dims: usize,
    clamp: TensorClamp,
    sizes: Numbers,
    strides: Numbers,
    spans: Numbers,
    offsets: Numbers,
    blocks: Numbers,
    outside: u64,
    view: Option<View>,
}

struct View {
    /// The sizes and strides of the view if it has some. They count numbers of the part that the layout names.
    own: Option<[Numbers; 2]>,
    order: [u8; TENSOR_DIMS],
    dims: usize,
    /// The first row, the rows, the first column and the columns.
    clip: [u64; 4],
}

/// Where a number of a matrix is.
enum Spot {
    Block {
        /// How many blocks lie before it.
        at: u64,
        block: Numbers,
        within: Numbers,
    },
    /// Outside of the tensor, where there is no such number.
    Outside,
    /// The view leaves it out.
    Clipped,
}

impl Tensor {
    fn spot(&self, row: u64, column: u64, columns: u64) -> Spot {
        let mut index = row * columns + column;
        if let Some(v) = &self.view {
            let [first_row, rows, first_column, clipped] = v.clip;
            let (row, column) = (
                row.wrapping_sub(first_row),
                column.wrapping_sub(first_column),
            );
            if row >= rows || column >= clipped {
                return Spot::Clipped;
            }
            index = row * columns.min(clipped) + column;
            let [sizes, strides] = v
                .own
                .unwrap_or_else(|| [self.spans, packed(self.spans, self.dims)]);
            let mut at = [0; TENSOR_DIMS];
            for k in (0..v.dims).rev() {
                let d = v.order[k] as usize % TENSOR_DIMS;
                (at[d], index) = split(index, sizes[d]);
            }
            index = (0..v.dims).fold(0u64, |sum, d| {
                sum.wrapping_add(at[d].wrapping_mul(strides[d]))
            });
        }
        let (mut block, mut within) = ([0; TENSOR_DIMS], [0; TENSOR_DIMS]);
        let mut at = 0u64;
        for d in (0..self.dims).rev() {
            let place;
            (place, index) = split(index, self.spans[d]);
            // An offset can be negative, so that a part starts before the tensor.
            let place = place as i64 + self.offsets[d] as u32 as i32 as i64;
            let Some(place) = self.clamped(place, self.sizes[d] as i64) else {
                return Spot::Outside;
            };
            (within[d], block[d]) = split(place, self.blocks[d]);
            at = at.wrapping_add(block[d].wrapping_mul(self.strides[d]));
        }
        Spot::Block { at, block, within }
    }
    /// A place in a dimension, or nothing outside of it.
    fn clamped(&self, at: i64, size: i64) -> Option<u64> {
        if (0..size).contains(&at) {
            return Some(at as u64);
        }
        if size <= 0 {
            return None;
        }
        Some(match self.clamp {
            TensorClamp::Undefined | TensorClamp::Constant => return None,
            TensorClamp::Edge => at.clamp(0, size - 1),
            TensorClamp::Repeat => at.rem_euclid(size),
            TensorClamp::Mirror => {
                let round = (2 * size - 2).max(1);
                let at = at.rem_euclid(round);
                if at >= size { round - at } else { at }
            }
        } as u64)
    }
}

/// The rest and the quotient. A size of zero has nothing to count.
fn split(n: u64, by: u64) -> (u64, u64) {
    (n % by.max(1), n / by.max(1))
}

/// The strides of an array without gaps.
fn packed(sizes: Numbers, dims: usize) -> Numbers {
    let mut strides = [0; TENSOR_DIMS];
    let mut next = 1u64;
    for d in (0..dims).rev() {
        strides[d] = next;
        next = next.wrapping_mul(sizes[d]);
    }
    strides
}

impl Strand {
    /// The layout that an operand is, and the view behind it if there is one.
    fn tensor<P: Expanded>(&self, c: Code<P>, args: &[Val], t: usize) -> Tensor {
        let numbers = |v: Val, part: usize, dims: usize| {
            let slot = self.slot(c, v) + part * dims;
            let mut all = [0; TENSOR_DIMS];
            for (d, n) in all.iter_mut().enumerate().take(dims) {
                *n = self.get(slot + d, t);
            }
            all
        };
        let layout = args[0];
        let (dims, clamp) = match c.program.type_of(c.body, layout) {
            Type::TensorLayout { dims, clamp } => (dims as usize, clamp),
            _ => (0, TensorClamp::Undefined),
        };
        let view = args.get(1).and_then(|&v| {
            let Type::TensorView { dims, sized, order } = c.program.type_of(c.body, v) else {
                return None;
            };
            let dims = dims as usize;
            let clip = self.slot(c, v) + 2 * dims;
            Some(View {
                own: sized.then(|| [0, 1].map(|part| numbers(v, part, dims))),
                order,
                dims,
                clip: [0, 1, 2, 3].map(|k| self.get(clip + k, t)),
            })
        });
        Tensor {
            dims,
            clamp,
            sizes: numbers(layout, 0, dims),
            strides: numbers(layout, 1, dims),
            spans: numbers(layout, 2, dims),
            offsets: numbers(layout, 3, dims),
            blocks: numbers(layout, 4, dims),
            outside: self.get(self.slot(c, layout) + 5 * dims, t),
            view,
        }
    }

    pub fn tensors<P: Expanded>(
        &mut self,
        w: &mut World<P>,
        c: Code<P>,
        id: InstId,
    ) -> Result<(), Fault> {
        let i = &c.body.insts[id];
        let args = c.body.args(id);
        let first = self.first as usize;
        let out = i.results.first().map_or(0, |v| self.value_slot(c, v));
        let result = i.results.first();
        let result = result.map(|v| c.program.module.types.get(c.body.values[v]));
        match i.op {
            Op::TensorNew => {
                let all = first_numbers(result.unwrap_or(Type::Void));
                each!(self, t, {
                    for (k, &v) in all.iter().enumerate() {
                        self.set(out + k, t, v);
                    }
                });
            }
            Op::TensorSet => {
                self.set_part(c, args, TensorPart::from_bits(i.data), out);
            }
            Op::TensorLoad | Op::TensorStore => {
                let is_load = i.op == Op::TensorLoad;
                let s = w.spread(c.program.type_of(c.body, args[2]), i)?;
                let value = self.slot(c, args[2]);
                let size = s.scalar.bits().div_ceil(8) as u64;
                w.meter.work(self.active.len().saturating_mul(s.each));
                w.meter.check().map_err(Fault::Stop)?;
                each!(self, t, {
                    let (start, step) = self.start_of(c, i, args[0], size, t)?;
                    let element = self.get(self.slot(c, args[1]), t);
                    let start = start.moved(element.wrapping_mul(step));
                    let tensor = self.tensor(c, &args[3..], t);
                    for k in 0..s.each {
                        let (row, column) = s.number_of(first + t, k);
                        let old = self.get(value + k, t);
                        if row >= s.rows {
                            if is_load {
                                self.set(out + k, t, one(s.scalar));
                            }
                            continue;
                        }
                        let spot = tensor.spot(row as u64, column as u64, s.columns as u64);
                        match (spot, is_load) {
                            (Spot::Block { at, .. }, true) => {
                                let p = start.moved(at.wrapping_mul(size));
                                let v = self.read_number(w, p, s.scalar, t, i.loc);
                                self.set(out + k, t, v);
                            }
                            (Spot::Block { at, .. }, false) => {
                                let p = start.moved(at.wrapping_mul(size));
                                self.store(w, p, &number(s.scalar), t, i.loc, |_, _| Some(old));
                            }
                            (Spot::Outside, true) => {
                                if tensor.clamp != TensorClamp::Constant {
                                    w.event(Event::Undefined, i.loc);
                                }
                                self.set(out + k, t, s.scalar.wrap(tensor.outside));
                            }
                            (Spot::Clipped, true) => self.set(out + k, t, old),
                            (Spot::Outside | Spot::Clipped, false) => {}
                        }
                    }
                });
            }
            Op::TensorPlace => self.find_block(w, c, i, args)?,
            _ => return Err(unsupported(i, "this instruction")),
        }
        Ok(())
    }

    fn set_part<P: Expanded>(&mut self, c: Code<P>, args: &[Val], part: TensorPart, out: usize) {
        let of = c.program.type_of(c.body, args[0]);
        let (Type::TensorLayout { dims, .. } | Type::TensorView { dims, .. }) = of else {
            return;
        };
        let dims = dims as usize;
        let slots = slots_of(of).unwrap_or(0) as usize;
        self.copy(self.slot(c, args[0]), out, slots);
        let given: List<usize> = args[1..].iter().map(|&v| self.slot(c, v)).collect();
        let is_layout = matches!(of, Type::TensorLayout { .. });
        let start = out + part_at(part, dims);
        each!(self, t, {
            let given = |s: &Strand, k: usize| s.get(given[k], t) & u32::MAX as u64;
            match part {
                TensorPart::Slice => {
                    for d in 0..dims {
                        // The offset adds up over several slices, and the span is the last one.
                        let (by, span) = (given(self, 2 * d), given(self, 2 * d + 1));
                        let offset = self.get(start + dims + d, t);
                        self.set(
                            start + dims + d,
                            t,
                            offset.wrapping_add(by) & u32::MAX as u64,
                        );
                        self.set(start + d, t, span);
                    }
                }
                TensorPart::Dimension => {
                    let mut stride = 1u64;
                    for d in (0..dims).rev() {
                        let size = given(self, d);
                        self.set(out + d, t, size);
                        self.set(out + dims + d, t, stride);
                        let mut blocks = size;
                        if is_layout {
                            self.set(out + 2 * dims + d, t, size);
                            self.set(out + 3 * dims + d, t, 0);
                            blocks = size.div_ceil(self.get(out + 4 * dims + d, t).max(1));
                        }
                        stride = stride.wrapping_mul(blocks) & u32::MAX as u64;
                    }
                }
                _ => {
                    for k in 0..part.count(dims as u8) {
                        let v = given(self, k);
                        self.set(start + k, t, v);
                    }
                }
            }
        });
    }

    /// The place of one number of a matrix, for code that reads it itself.
    fn find_block<P: Expanded>(
        &mut self,
        w: &mut World<P>,
        c: Code<P>,
        i: &Inst,
        args: &[Val],
    ) -> Result<(), Fault> {
        let results = i.results;
        if results.len() != 5 || args.len() < 4 {
            return Err(unsupported(i, "a place in such a tensor"));
        }
        let outs = [0, 1, 2, 3, 4].map(|k| self.value_slot(c, results.at(k)));
        let Type::Scalar(s) = c.program.type_of(c.body, Val::value(results.at(4))) else {
            return Err(unsupported(i, "a place in such a tensor"));
        };
        let (shape, last) = args.split_at(args.len() - 3);
        each!(self, t, {
            let tensor = self.tensor(c, shape, t);
            let [row, column, columns] = [0, 1, 2].map(|k| self.get(self.slot(c, last[k]), t));
            let nowhere = [0; TENSOR_DIMS];
            let (element, kind, block, within) = match tensor.spot(row, column, columns) {
                Spot::Block { at, block, within } => (at, 0, block, within),
                Spot::Outside => {
                    if tensor.clamp != TensorClamp::Constant {
                        w.event(Event::Undefined, i.loc);
                    }
                    (0, 1, nowhere, nowhere)
                }
                Spot::Clipped => (0, 2, nowhere, nowhere),
            };
            self.set(outs[0], t, element & u32::MAX as u64);
            self.set(outs[1], t, kind);
            self.set(outs[4], t, s.wrap(tensor.outside));
            for d in 0..tensor.dims {
                self.set(outs[2] + d, t, block[d]);
                self.set(outs[3] + d, t, within[d]);
            }
        });
        Ok(())
    }
}
