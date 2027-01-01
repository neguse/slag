//! Instructions that compute values from values, without control flow.

use crate::machine::{Code, Strand, World, var_pointer};
use crate::regions::on_stack;
use crate::scalar;
use crate::settled::settled;
use crate::{Event, Fault};
use slag_base::{Diag, List, Loc, Span, text};
use slag_ir::*;

/// Runs a block for each active thread.
macro_rules! each {
    ($s:ident, $t:ident, $body:block) => {
        for i in $s.active.start..$s.active.end {
            let $t = $s.lanes[i] as usize;
            $body
        }
    };
}
pub(crate) use each;

/// The rows and columns of a vector or matrix. A vector is one row, and a scalar is a vector of one component.
fn shape(t: Type) -> (usize, usize) {
    match t {
        Type::Matrix { rows, cols, .. } => (rows as usize, cols as usize),
        t => (1, t.width().unwrap_or(0) as usize),
    }
}

/// An instruction that the interpreter cannot run, at the place where the source asks for it.
pub fn unsupported(i: &Inst, what: &str) -> Fault {
    Diag::unsupported(
        Span::at(i.loc, 0),
        text!("{what} ('{}') on the CPU", i.op.name()),
        crate::ELSEWHERE,
    )
    .into()
}

impl Strand {
    /// Runs an instruction that has no regions and does not jump.
    pub fn compute<P: Expanded>(
        &mut self,
        w: &mut World<P>,
        c: Code<P>,
        id: InstId,
    ) -> Result<(), Fault> {
        let i = &c.body.insts[id];
        // All instructions that compare threads pass here, so none can do it in a group that has no fours.
        if w.compares(i) {
            w.need_fours(i)?;
            self.miss_neighbours(w, i);
        }
        let args = c.body.args(id);
        let out = i.results.first().map_or(0, |v| self.value_slot(c, v));
        let slots = i
            .results
            .first()
            .map_or(0, |v| c.program.values.slots[c.body.values[v]] as usize);
        // The type of the first operand decides what most instructions do.
        let first = args
            .first()
            .map_or(Type::Void, |&a| c.program.type_of(c.body, a));
        let s = first.scalar().unwrap_or(Scalar::U32);
        let arg = |k: usize| args.get(k).map_or(0, |&a| self.slot(c, a));
        let (a, b, d) = (arg(0), arg(1), arg(2));

        if let Some(f) = scalar::unary(i.op, s).filter(|_| args.len() == 1) {
            for k in 0..slots {
                each!(self, t, {
                    let v = f(s, self.get(a + k, t));
                    self.set(out + k, t, settled(s, v));
                });
            }
            return Ok(());
        }
        if let Some(f) = scalar::binary(i.op, s).filter(|_| args.len() == 2) {
            for k in 0..slots {
                each!(self, t, {
                    let v = f(s, self.get(a + k, t), self.get(b + k, t));
                    self.set(out + k, t, settled(s, v));
                });
            }
            if matches!(i.op, Op::Div | Op::Rem) && !s.is_float() {
                self.find_zeros(w, b, slots, i.loc);
                self.find_too_large(w, s, (a, b), slots, i.loc);
            }
            return Ok(());
        }
        if let Some(f) = scalar::ternary(i.op, s).filter(|_| args.len() == 3) {
            for k in 0..slots {
                each!(self, t, {
                    let v = f(
                        s,
                        self.get(a + k, t),
                        self.get(b + k, t),
                        self.get(d + k, t),
                    );
                    self.set(out + k, t, settled(s, v));
                });
            }
            if i.op == Op::Clamp {
                self.find_crossed(w, s, (b, d), slots, i.loc);
            }
            return Ok(());
        }
        if let Some(f) = scalar::pair(i.op, s) {
            let second = self.value_slot(c, i.results.at(1));
            for k in 0..slots {
                each!(self, t, {
                    let other = if args.len() > 1 {
                        self.get(b + k, t)
                    } else {
                        0
                    };
                    let (x, y) = f(s, self.get(a + k, t), other);
                    self.set(out + k, t, settled(s, x));
                    self.set(second + k, t, y);
                });
            }
            return Ok(());
        }

        let result = i
            .results
            .first()
            .map_or(Type::Void, |v| c.program.module.types.get(c.body.values[v]));
        let to = result.scalar().unwrap_or(Scalar::U32);
        match i.op {
            Op::Barrier => {}
            Op::Discard => {
                each!(self, t, {
                    self.helper[t] = true;
                    self.discarded[t] = true;
                });
            }
            // What reads a texture gives 1 when all texels were in memory. Everything else is the word of another device.
            Op::Resident => each!(self, t, {
                let status = self.get(self.slot(c, args[0]), t);
                self.set(out, t, (status == 1) as u64);
            }),
            // Both are the handle that the host has given. What is in a buffer of other elements lies as its own type says.
            Op::ResourceAs => {
                let from = self.slot(c, args[0]);
                let inside = |t: Type| match t {
                    Type::StructuredBuffer { elem, rules, .. } => Some((elem, rules)),
                    _ => None,
                };
                let is_other = inside(result).is_some()
                    && inside(result) != inside(c.program.type_of(c.body, args[0]));
                match is_other {
                    true => each!(self, t, {
                        let h = self.get(from, t);
                        self.set(out, t, h & u32::MAX as u64);
                    }),
                    false => self.copy(from, out, slots),
                }
            }
            Op::IsHelper => {
                each!(self, t, { self.set(out, t, self.helper[t] as u64) });
            }
            Op::Var => {
                let Type::Ptr { to, .. } = result else {
                    return Err(unsupported(i, "a variable without an address"));
                };
                let frame = *self.frames.last().expect("an instruction runs in a call");
                match c.info.exposed.get(&id) {
                    Some(&at) => each!(self, t, {
                        let own = t as u64 * c.info.exposed_bytes;
                        let at = frame.bytes as u64 + own + at;
                        self.set_pointer(out, t, on_stack(self.number, at));
                    }),
                    None => {
                        let p = var_pointer(&frame, c.info.vars[id]);
                        each!(self, t, { self.set_pointer(out, t, p) });
                    }
                }
                let leaves = c.program.leaves(to);
                let own = match c.info.exposed.contains_key(&id) {
                    true => {
                        let memory = &*c.program.memory;
                        c.program.alike(memory.leaves(memory.of_own(to)), leaves)?
                    }
                    false => &[],
                };
                self.forget(&mut w.regions, leaves, own, out);
            }

            Op::Make => {
                let mut to = out;
                for &v in args {
                    let n = c.program.slots_of(c.body, v);
                    self.copy(self.slot(c, v), to, n);
                    to += n;
                }
            }
            Op::Splat => {
                let n = c.program.slots_of(c.body, args[0]).max(1);
                for k in 0..slots {
                    self.copy(a + k % n, out + k, 1);
                }
            }
            Op::NonUniform => self.copy(a, out, slots),
            // The low half of a handle is the texture and the high half its sampler, like the two components of a descriptor's name.
            Op::Descriptor | Op::TexCombine => {
                let second = match i.op {
                    Op::Descriptor => a + 1,
                    _ => b,
                };
                each!(self, t, {
                    let first = self.get(a, t) & u64::from(u32::MAX);
                    self.set(out, t, first | self.get(second, t) << 32);
                });
            }
            Op::TexPart => each!(self, t, {
                let whole = self.get(a, t);
                let part = match result {
                    Type::Sampler { .. } => whole >> 32,
                    _ => whole & u64::from(u32::MAX),
                };
                self.set(out, t, part);
            }),
            Op::StringHash => {
                // In memory a text ends at the first zero, but the host hashes all of what the program wrote.
                let written = args[0].as_const();
                let written = written.map(|k| c.program.module.consts.get(k));
                each!(self, t, {
                    let hash = match written {
                        Some(&Const::String(text)) => string_hash(c.program.names.get(text)),
                        _ => string_hash(&w.regions.text(w.host, self.get(a, t))),
                    };
                    self.set(out, t, Scalar::I32.wrap(hash.into()));
                })
            }
            Op::Field => {
                let at = self.field_slot(c, first, i.data);
                self.copy(a + at, out, slots);
            }
            Op::WithField => {
                let at = self.field_slot(c, first, i.data);
                self.copy(a, out, slots);
                self.copy(b, out + at, c.program.slots_of(c.body, args[1]));
            }
            Op::Elem if matches!(first, Type::RuntimeArray { .. }) => return self.access(w, c, id),
            Op::Cast if matches!(result, Type::RuntimeArray { .. }) => {
                return self.access(w, c, id);
            }
            Op::Elem => {
                let all = c.program.slots_of(c.body, args[0]);
                each!(self, t, {
                    let index = self.get(b, t);
                    let inside = index < (all / slots.max(1)) as u64;
                    if !inside {
                        w.event(Event::ReadOutside, i.loc);
                    }
                    for k in 0..slots {
                        let v = if inside {
                            self.get(a + index as usize * slots + k, t)
                        } else {
                            0
                        };
                        self.set(out + k, t, v);
                    }
                });
            }
            Op::WithElem => {
                let n = c.program.slots_of(c.body, args[2]);
                self.copy(a, out, slots);
                each!(self, t, {
                    let index = self.get(b, t);
                    if index < (slots / n.max(1)) as u64 {
                        for k in 0..n {
                            let v = self.get(d + k, t);
                            self.set(out + index as usize * n + k, t, v);
                        }
                    } else {
                        w.event(Event::WriteOutside, i.loc);
                    }
                });
            }
            Op::Swizzle => {
                for (k, from) in Swizzle(i.data).iter().enumerate() {
                    self.copy(a + from as usize, out + k, 1);
                }
            }
            Op::WithSwizzle => {
                self.copy(a, out, slots);
                for (k, to) in Swizzle(i.data).iter().enumerate() {
                    self.copy(b + k, out + to as usize, 1);
                }
            }

            Op::Cast => {
                for k in 0..slots {
                    each!(self, t, {
                        let v = self.get(a + k, t);
                        if !scalar::is_cast_defined(s, to, v) {
                            w.event(Event::Undefined, i.loc);
                        }
                        self.set(out + k, t, scalar::cast(s, to, v));
                    });
                }
            }
            Op::BitCast => {
                let (from, into) = (s.bits() as usize, to.bits() as usize);
                each!(self, t, {
                    for k in 0..slots {
                        let v = if into <= from {
                            let bit = k * into;
                            self.get(a + bit / from, t) >> (bit % from)
                        } else {
                            (0..into / from).fold(0, |v, j| {
                                let part = self.get(a + k * into / from + j, t);
                                v | (part & (u64::MAX >> (64 - from))) << (j * from)
                            })
                        };
                        self.set(out + k, t, to.wrap(v));
                    }
                });
            }

            Op::Select => {
                let wide = c.program.slots_of(c.body, args[0]) > 1;
                for k in 0..slots {
                    let condition = a + if wide { k } else { 0 };
                    each!(self, t, {
                        let from = if self.get(condition, t) != 0 { b } else { d };
                        let v = self.get(from + k, t);
                        self.set(out + k, t, v);
                    });
                }
            }
            Op::Any | Op::All => {
                let n = c.program.slots_of(c.body, args[0]);
                each!(self, t, {
                    let mut flags = (0..n).map(|k| self.get(a + k, t) != 0);
                    let v = if i.op == Op::Any {
                        flags.any(|f| f)
                    } else {
                        flags.all(|f| f)
                    };
                    self.set(out, t, v as u64);
                });
            }
            Op::Ldexp => {
                let e = c
                    .program
                    .type_of(c.body, args[1])
                    .scalar()
                    .unwrap_or(Scalar::I32);
                for k in 0..slots {
                    each!(self, t, {
                        let v = scalar::ldexp(s, self.get(a + k, t), e, self.get(b + k, t));
                        self.set(out + k, t, settled(s, v));
                    });
                }
            }
            Op::CountBits | Op::FirstBitHigh | Op::FirstBitLow => {
                let Some(f) = scalar::bit_count(i.op, s) else {
                    return Err(unsupported(i, "an operation on this type"));
                };
                for k in 0..slots {
                    each!(self, t, {
                        let v = to.wrap(f(s, self.get(a + k, t)));
                        self.set(out + k, t, v);
                    });
                }
            }
            Op::BitFieldExtract => {
                for k in 0..slots {
                    each!(self, t, {
                        let v = scalar::bitfield_extract(
                            s,
                            self.get(a + k, t),
                            self.get(b, t),
                            self.get(d, t),
                        );
                        self.set(out + k, t, v);
                    });
                }
            }
            Op::BitFieldInsert => {
                let count = arg(3);
                for k in 0..slots {
                    each!(self, t, {
                        let (base, insert) = (self.get(a + k, t), self.get(b + k, t));
                        let v = scalar::bitfield_insert(
                            s,
                            base,
                            insert,
                            self.get(d, t),
                            self.get(count, t),
                        );
                        self.set(out + k, t, v);
                    });
                }
            }
            Op::F32ToF16 | Op::F16ToF32 => {
                let pack = i.op == Op::F32ToF16;
                for k in 0..slots {
                    each!(self, t, {
                        let v = self.get(a + k, t);
                        let v = match pack {
                            true => slag_base::float::f16_of_f32_bits(v as u32) as u64,
                            false => scalar::cast(Scalar::F16, Scalar::F32, v & 0xffff),
                        };
                        self.set(out + k, t, v);
                    });
                }
            }
            Op::Pack | Op::Unpack => self.packing(c, i, (a, s), (out, slots, to))?,

            Op::Dot
            | Op::Length
            | Op::Distance
            | Op::Normalize
            | Op::Reflect
            | Op::Refract
            | Op::FaceForward
            | Op::Cross => {
                if i.op != Op::Dot && !s.is_float() {
                    return Err(unsupported(i, "geometry with this type"));
                }
                let n = shape(first).1;
                each!(self, t, {
                    let read = |at: usize| {
                        [0, 1, 2, 3].map(|k| if k < n { self.get(at + k, t) } else { 0 })
                    };
                    let v = geometry(i.op, s, n, read(a), read(b), read(d));
                    for (k, v) in v.into_iter().enumerate().take(slots) {
                        self.set(out + k, t, v);
                    }
                });
            }
            Op::MatMul => {
                let second = c.program.type_of(c.body, args[1]);
                let (left, right) = (shape(first), shape(second));
                // A vector on the right is a column.
                let is_vector = !matches!(second, Type::Matrix { .. });
                let (inner, cols) = if is_vector { (right.1, 1) } else { right };
                each!(self, t, {
                    for r in 0..left.0 {
                        for k in 0..cols {
                            let mut sum = 0;
                            for j in 0..inner.min(left.1) {
                                let p = scalar::mul(
                                    s,
                                    self.get(a + r * left.1 + j, t),
                                    self.get(b + j * cols + k, t),
                                );
                                sum = if j == 0 { p } else { scalar::add(s, sum, p) };
                            }
                            self.set(out + r * cols + k, t, sum);
                        }
                    }
                });
            }
            Op::Transpose => {
                let (rows, cols) = shape(first);
                for r in 0..rows {
                    for k in 0..cols {
                        self.copy(a + r * cols + k, out + k * rows + r, 1);
                    }
                }
            }
            Op::Determinant | Op::Inverse => {
                let n = shape(first).0;
                each!(self, t, {
                    let m = Matrix::read(s, n, |k| self.get(a + k, t));
                    if i.op == Op::Determinant {
                        self.set(out, t, m.determinant());
                    } else {
                        let inverse = m.inverse();
                        for k in 0..n * n {
                            self.set(out + k, t, inverse[k]);
                        }
                    }
                });
            }

            Op::Ddx | Op::Ddy | Op::Fwidth => {
                if !s.is_float() {
                    return Err(unsupported(i, "a derivative of this type"));
                }
                let fine = Precision::from_bits(i.data) == Precision::Fine;
                for k in 0..slots {
                    each!(self, t, {
                        let x = self.difference(s, a + k, t, 1, fine);
                        let y = self.difference(s, a + k, t, 2, fine);
                        let v = match i.op {
                            Op::Ddx => x,
                            Op::Ddy => y,
                            _ => {
                                let size = |v| scalar::max(s, v, scalar::neg(s, v));
                                scalar::add(s, size(x), size(y))
                            }
                        };
                        self.set(out + k, t, v);
                    });
                }
            }
            Op::Wave => self.wave(w, c, id)?,
            Op::RayQuery | Op::RayQueryGet => self.query(w, c, id)?,
            // The number that a device has given out is the handle of the host.
            Op::ResourceAt if result != Type::AccelerationStructure => self.copy(a, out, 1),
            // Only the address that the host gives to a scene leads to one.
            Op::ResourceAt => each!(self, t, {
                let (low, high) = (self.get(a, t), self.get(a + 1, t));
                self.set(out, t, if low == 0 { high } else { 0 });
            }),
            Op::SystemValue => {
                let system = System::ALL[(i.data as usize).min(System::ALL.len() - 1)];
                for k in 0..slots {
                    each!(self, t, {
                        let Some(v) = w.system_value(self.first as usize + t, system, k, to) else {
                            return Err(unsupported(i, system.name()));
                        };
                        self.set(out + k, t, v);
                    });
                }
            }
            Op::Printf => self.print(w, c, id)?,
            // Threads run one after the other here, and no debugger waits.
            Op::Interlock | Op::DebugBreak => {}
            Op::Abort => {
                if self.active.len() > 0 {
                    let at = Span::at(i.loc, 1);
                    return Err(Diag::unsupported(
                        at,
                        "going on after abort()",
                        "end the thread there",
                    )
                    .into());
                }
            }
            // The clock counts the work that has been done, so that a program always gives the same.
            Op::Clock => {
                let now = w.meter.used();
                for k in 0..slots {
                    each!(self, t, { self.set(out + k, t, to.wrap(now >> (32 * k))) });
                }
            }
            Op::TexSample
            | Op::TexGather
            | Op::TexLoad
            | Op::TexStore
            | Op::TexSize
            | Op::TexLevels
            | Op::TexSamples
            | Op::TexSamplePosition
            | Op::SubpassLoad
            | Op::TexFeedback
            | Op::TexFootprint
            | Op::TexLod
            | Op::TexAtomic => {
                self.texture(w, c, id)?;
            }
            Op::CoopLoad | Op::CoopStore | Op::CoopMul | Op::CoopOuter | Op::CoopSum => {
                self.cooperate(w, c, id)?;
            }
            Op::CoopMatLength
            | Op::CoopMatPlace
            | Op::CoopMatElem
            | Op::CoopMatLoad
            | Op::CoopMatStore
            | Op::CoopMatTranspose
            | Op::CoopMatMulAdd => self.matrices(w, c, id)?,
            Op::TensorNew | Op::TensorSet | Op::TensorLoad | Op::TensorStore | Op::TensorPlace => {
                self.tensors(w, c, id)?;
            }
            _ => self.access(w, c, id)?,
        }
        Ok(())
    }

    fn find_zeros<P: Expanded>(&self, w: &mut World<P>, slot: usize, slots: usize, loc: Loc) {
        for k in 0..slots {
            each!(self, t, {
                if self.get(slot + k, t) == 0 {
                    w.event(Event::DivisionByZero, loc);
                }
            });
        }
    }

    /// The language leaves open what a quotient is that the type cannot hold, and the remainder that belongs to it.
    fn find_too_large<P: Expanded>(
        &self,
        w: &mut World<P>,
        s: Scalar,
        (dividend, divisor): (usize, usize),
        slots: usize,
        loc: Loc,
    ) {
        if !s.is_signed() {
            return;
        }
        let least = s.wrap(1 << (s.bits() - 1));
        for k in 0..slots {
            each!(self, t, {
                if self.get(dividend + k, t) == least
                    && self.get(divisor + k, t) == s.wrap(u64::MAX)
                {
                    w.event(Event::Undefined, loc);
                }
            });
        }
    }

    /// Vulkan and Metal do not say which limit wins when the lower one is above the upper one.
    fn find_crossed<P: Expanded>(
        &self,
        w: &mut World<P>,
        s: Scalar,
        (low, high): (usize, usize),
        slots: usize,
        loc: Loc,
    ) {
        for k in 0..slots {
            each!(self, t, {
                if scalar::less(s, self.get(high + k, t), self.get(low + k, t)) {
                    w.event(Event::Undefined, loc);
                }
            });
        }
    }

    fn field_slot<P: Expanded>(&self, c: Code<P>, t: Type, field: u32) -> usize {
        match t {
            Type::Struct(s) => c.program.values.fields[s][field as usize] as usize,
            _ => 0,
        }
    }

    /// Reports each thread that is compared with one that has not come to this instruction, because it went another way.
    ///
    /// No target says what comes out. Here it is the difference to what that thread has in the same place, which can be left over from somewhere else.
    fn miss_neighbours<P: Expanded>(&self, w: &mut World<P>, i: &Inst) {
        let here = &self.lanes[self.active.start..self.active.end];
        if here.len() == self.count {
            return;
        }
        let steps: &[usize] = match i.op {
            Op::Ddx => &[1],
            Op::Ddy => &[2],
            _ => &[1, 2],
        };
        let is_derivative = matches!(i.op, Op::Ddx | Op::Ddy | Op::Fwidth);
        let fine = is_derivative && Precision::from_bits(i.data) == Precision::Fine;
        for (k, &t) in here.iter().enumerate() {
            // The list is in order, forwards or backwards, so the others of a square stand close by.
            let near = &here[k.saturating_sub(3)..here.len().min(k + 4)];
            let is_alone = steps.iter().any(|&step| {
                let base = first_compared(t as usize, step, fine);
                [base, base + step]
                    .iter()
                    .any(|&other| !near.contains(&(other as u32)))
            });
            if is_alone {
                w.event(Event::Undefined, i.loc);
            }
        }
    }

    /// The difference to the neighbour in x (`step` 1) or in y (`step` 2) in the square of four pixels.
    pub fn difference(&self, s: Scalar, slot: usize, t: usize, step: usize, fine: bool) -> u64 {
        let base = first_compared(t, step, fine);
        if base + step >= self.width {
            return 0;
        }
        scalar::sub(s, self.get(slot, base + step), self.get(slot, base))
    }

    fn packing<P: Expanded>(
        &mut self,
        c: Code<P>,
        i: &Inst,
        (a, s): (usize, Scalar),
        (out, slots, to): (usize, usize, Scalar),
    ) -> Result<(), Fault> {
        let p = Packing::from_bits(i.data);
        let (count, bits) = scalar::packing_shape(p);
        let given = c.program.slots_of(c.body, c.body.args.slice(i.args)[0]);
        let unpack = i.op == Op::Unpack;
        let real = matches!(
            p,
            Packing::Unorm4x8
                | Packing::Snorm4x8
                | Packing::Unorm2x16
                | Packing::Snorm2x16
                | Packing::Half2x16
        );
        let (whole, parts, part_type) = if unpack {
            (given, slots, to)
        } else {
            (slots, given, s)
        };
        if whole != 1 || parts != count || part_type.is_float() != real {
            return Err(unsupported(i, "this packing of these types"));
        }
        each!(self, t, {
            if unpack {
                let v = self.get(a, t);
                for k in 0..count {
                    let field = v >> (k as u32 * bits) & ((1 << bits) - 1);
                    self.set(out + k, t, scalar::unpack(p, to, field));
                }
            } else {
                let v = (0..count).fold(0, |v, k| {
                    v | scalar::pack(p, s, self.get(a + k, t)) << (k as u32 * bits)
                });
                self.set(out, t, to.wrap(v));
            }
        });
        Ok(())
    }
}

/// The first of the two threads whose difference a thread gets. The other one is `step` further.
fn first_compared(t: usize, step: usize, fine: bool) -> usize {
    if fine { t & !step } else { t & !3 }
}

fn dot(s: Scalar, n: usize, a: [u64; 4], b: [u64; 4]) -> u64 {
    let mut sum = scalar::mul(s, a[0], b[0]);
    for k in 1..n {
        sum = scalar::add(s, sum, scalar::mul(s, a[k], b[k]));
    }
    sum
}

/// These are defined by simpler instructions of the same type, so a target that lacks one can be given its parts and still agree in every bit.
fn geometry(op: Op, s: Scalar, n: usize, a: [u64; 4], b: [u64; 4], d: [u64; 4]) -> [u64; 4] {
    use scalar::{add, div, mul, neg, sub};
    let sqrt = |x| scalar::unary(Op::Sqrt, s).map_or(0, |f| f(s, x));
    let real = |x| scalar::from_f64(s, x);
    let positive = |x| scalar::to_f64(s, x) >= 0.0;
    let length = |a: [u64; 4]| match n {
        1 => a[0] & !scalar::format(s).zero(true),
        _ => sqrt(dot(s, n, a, a)),
    };
    let each = |f: &dyn Fn(usize) -> u64| [0, 1, 2, 3].map(f);
    match op {
        Op::Dot => [dot(s, n, a, b), 0, 0, 0],
        Op::Length => [length(a), 0, 0, 0],
        Op::Distance => [length(each(&|k| sub(s, a[k], b[k]))), 0, 0, 0],
        Op::Normalize => {
            let l = length(a);
            each(&|k| div(s, a[k], l))
        }
        Op::Reflect => {
            let twice = mul(s, real(2.0), dot(s, n, b, a));
            each(&|k| sub(s, a[k], mul(s, twice, b[k])))
        }
        Op::Refract => {
            let (eta, one) = (d[0], real(1.0));
            let cos = dot(s, n, b, a);
            let rest = sub(s, one, mul(s, cos, cos));
            let k = sub(s, one, mul(s, mul(s, eta, eta), rest));
            if !positive(k) {
                return [0; 4];
            }
            let along = add(s, mul(s, eta, cos), sqrt(k));
            each(&|i| sub(s, mul(s, eta, a[i]), mul(s, along, b[i])))
        }
        Op::FaceForward => {
            let towards = scalar::to_f64(s, dot(s, n, d, b)) < 0.0;
            each(&|k| if towards { a[k] } else { neg(s, a[k]) })
        }
        _ => {
            let part = |i: usize, j: usize| sub(s, mul(s, a[i], b[j]), mul(s, a[j], b[i]));
            [part(1, 2), part(2, 0), part(0, 1), 0]
        }
    }
}

/// A square matrix of one thread.
struct Matrix {
    s: Scalar,
    n: usize,
    m: [[u64; 4]; 4],
}

impl Matrix {
    fn read(s: Scalar, n: usize, get: impl Fn(usize) -> u64) -> Matrix {
        let mut m = [[0; 4]; 4];
        for (r, row) in m.iter_mut().enumerate().take(n) {
            for (c, v) in row.iter_mut().enumerate().take(n) {
                *v = get(r * n + c);
            }
        }
        Matrix { s, n, m }
    }
    /// The matrix without one row and one column.
    fn minor(&self, row: usize, col: usize) -> Matrix {
        let mut m = [[0; 4]; 4];
        for (r, out) in (0..self.n).filter(|r| *r != row).zip(0..) {
            for (c, to) in (0..self.n).filter(|c| *c != col).zip(0..) {
                m[out][to] = self.m[r][c];
            }
        }
        Matrix {
            s: self.s,
            n: self.n - 1,
            m,
        }
    }
    /// Expands along the first row. The recursion ends after three steps.
    fn determinant(&self) -> u64 {
        let (s, m) = (self.s, &self.m);
        match self.n {
            0 => scalar::cast(Scalar::U32, s, 1),
            1 => m[0][0],
            2 => scalar::sub(
                s,
                scalar::mul(s, m[0][0], m[1][1]),
                scalar::mul(s, m[0][1], m[1][0]),
            ),
            n => (0..n).fold(0, |sum, c| {
                let part = scalar::mul(s, m[0][c], self.minor(0, c).determinant());
                match c {
                    0 => part,
                    c if c % 2 == 1 => scalar::sub(s, sum, part),
                    _ => scalar::add(s, sum, part),
                }
            }),
        }
    }
    /// The cofactors divided by the determinant.
    fn inverse(&self) -> List<u64> {
        let all = self.determinant();
        let mut out = List::new();
        for r in 0..self.n {
            for c in 0..self.n {
                let d = self.minor(c, r).determinant();
                let d = if (r + c) % 2 == 1 {
                    scalar::neg(self.s, d)
                } else {
                    d
                };
                out.push(scalar::div(self.s, d, all));
            }
        }
        out
    }
}
