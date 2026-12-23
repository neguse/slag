//! Reading, sampling and writing textures.

use super::emit::Emitter;
use super::ir::Value;
use super::resource::{Handle, kind};
use super::table::op;
use slag_base::{List, list, text};
use slag_ir::*;

/// The place of the status in what loads give.
const STATUS: u32 = 4;
/// Offsets in the first shader models have so many values on each side of zero.
const OFFSETS: core::ops::RangeInclusive<i32> = -8..=7;

/// The operands of a sample, by meaning.
struct Parts<'v> {
    coord: &'v Val,
    reference: Option<&'v Val>,
    level: Option<&'v Val>,
    gradient: Option<[&'v Val; 2]>,
    offsets: &'v [Val],
    min_level: Option<&'v Val>,
}

/// Finds out which operand is what. The first two are the texture and the sampler.
fn parts(s: Sample, args: &[Val]) -> Option<Parts<'_>> {
    let mut rest = args.get(2..)?.iter();
    let mut next = |present: bool| if present { rest.next() } else { None };
    let coord = next(true)?;
    let reference = next(s.compare);
    let level = next(matches!(s.level, Level::Bias | Level::Explicit));
    let (dx, dy) = (
        next(s.level == Level::Gradient),
        next(s.level == Level::Gradient),
    );
    let n = if s.offsets { 4 } else { s.offset as usize };
    let rest = rest.as_slice();
    Some(Parts {
        coord,
        reference,
        level,
        gradient: dx.zip(dy).map(|(x, y)| [x, y]),
        offsets: rest.get(..n)?,
        min_level: rest.get(n).filter(|_| s.min_level),
    })
}

impl Emitter<'_> {
    /// Handles the instructions on textures. Tells whether it was one.
    pub fn texture_op(&mut self, i: &Inst, args: &[Val]) -> bool {
        if !matches!(
            i.op,
            Op::TexSample
                | Op::TexGather
                | Op::TexLoad
                | Op::TexStore
                | Op::TexSize
                | Op::TexLevels
                | Op::TexSamples
                | Op::TexLod
                | Op::TexAtomic
        ) {
            return false;
        }
        let Some(h) = self.handle_of(args.first()) else {
            return true;
        };
        let Type::Texture(t) = self.ty(args[0]) else {
            return true;
        };
        if t.combined {
            self.internal(text!(
                "a texture still has its sampler in a module for DXIL"
            ));
            return true;
        }
        if i.flags & flags::COHERENT != 0 {
            self.record_mut(&h).coherent = true;
        }
        let out = match i.op {
            Op::TexSample => self.sample(i, args, &t, &h),
            Op::TexGather => self.gather(i, args, &t, &h),
            Op::TexLoad => self.fetch(i, args, &t, &h),
            Op::TexStore => {
                self.write_texel(args, &t, &h);
                return true;
            }
            Op::TexSize | Op::TexLevels | Op::TexSamples => self.dimensions(i, args, &t, &h),
            Op::TexLod => self.level_of_detail(i, args, &t, &h),
            _ => {
                let mut at = self.leaves(args[1]);
                let none = self.undef(self.t.int);
                at.resize(3, none);
                let s = self.scalar_of(args[2]).unwrap_or(Scalar::U32);
                let value = self.leaf(args[2]);
                let compare = args.get(3).map(|&v| self.leaf(v));
                let op = Atomic::from_bits(i.data);
                Some(list![self.bound_atomic(
                    op,
                    s,
                    &h,
                    [at[0], at[1], at[2]],
                    value,
                    compare
                )])
            }
        };
        match out {
            Some(out) if !i.results.is_empty() => self.give(i, &out),
            Some(_) => {}
            None => self.internal(text!("`{}` lacks an operand", i.op.name())),
        }
        true
    }
    /// The first components of what an instruction gives, and whether all texels were there if somebody asks.
    fn texel(&mut self, i: &Inst, row: Value, from: Scalar, status: bool) -> List<Value> {
        let (n, to) = match self.result_type(i) {
            Type::Vector(s, n) => (n as u32, s),
            t => (1, t.scalar().unwrap_or(from)),
        };
        let mut out: List<Value> = (0..n)
            .map(|k| {
                let v = self.extract(row, k);
                self.convert(from, to, v)
            })
            .collect();
        if status {
            out.push(self.residency(i, row));
        }
        out
    }
    fn residency(&mut self, i: &Inst, row: Value) -> Value {
        let status = self.extract(row, STATUS);
        let v = self.dx_call(op::CHECK_ACCESS_FULLY_MAPPED, self.t.int, &[status]);
        let to = match i.results.len() {
            2 => self.m.ty(self.b.values[i.results.at(1)]).scalar(),
            _ => None,
        };
        self.convert(Scalar::Bool, to.unwrap_or(Scalar::Bool), v)
    }
    /// The scalars of an operand, filled up with undefined ones.
    fn padded(&mut self, v: &Val, n: usize, s: Scalar) -> List<Value> {
        let from = self.scalar_of(*v).unwrap_or(s);
        let mut l: List<Value> = self
            .leaves(*v)
            .iter()
            .map(|&x| self.convert(from, s, x))
            .collect();
        let none = self.undef(self.t.scalar(s));
        l.resize(n, none);
        l
    }
    /// The three offsets of a sample. A texture that can have one gets zeros where the source gives none, as DXC does it.
    fn offsets(&mut self, t: &Texture, given: Option<&Val>, zeros: bool) -> List<Value> {
        let n = match t.shape {
            TexShape::Cube | TexShape::Buffer => 0,
            s => s.coords() as usize,
        };
        let mut out = match given {
            Some(v) => {
                if n == 0 {
                    self.unsupported("an offset for a cube texture in DXIL");
                }
                self.padded(v, 3, Scalar::I32)
            }
            None if zeros => {
                let zero = self.int(0);
                (0..n).map(|_| zero).collect()
            }
            None => List::new(),
        };
        let none = self.undef(self.t.int);
        out.resize(3, none);
        for &v in &out[..n] {
            let fits = match self.out.as_int(v) {
                Some(o) => OFFSETS.contains(&(o as u32 as i32)),
                None => self.is_undef(v),
            };
            if !fits {
                self.need(7, "an offset that is not a constant from -8 to 7");
            }
        }
        out
    }
    fn texel_scalar(&mut self, t: &Texture) -> Scalar {
        self.m.ty(t.elem).scalar().unwrap_or(Scalar::F32)
    }
    fn check_sampled(&mut self, s: Scalar) {
        if s.is_int() {
            self.need(7, "a sample of a texture of integers");
        }
    }
    fn sample(&mut self, i: &Inst, args: &[Val], t: &Texture, h: &Handle) -> Option<List<Value>> {
        let s = Sample::from_bits(i.data);
        let p = parts(s, args)?;
        let sampler = self.handle_of(args.get(1))?;
        if t.shape == TexShape::D3 && s.compare {
            self.unsupported("a comparison with a 3D texture in DXIL");
        }
        let float = Scalar::F32;
        let mut list = list![h.value, sampler.value];
        list.append(&mut self.padded(p.coord, 4, float));
        list.append(&mut self.offsets(t, p.offsets.first(), true));
        if let Some(r) = p.reference {
            list.push(self.float_of(*r));
        }
        let clamp = match p.min_level {
            Some(&v) => self.float_of(v),
            None => self.undef(self.t.float),
        };
        let plain_level = |e: &mut Self| match p.level {
            Some(&v) => e.float_of(v),
            None => e.real(float, 0.0),
        };
        let op = match (s.compare, s.level) {
            (false, Level::Implicit) => {
                list.push(clamp);
                op::SAMPLE
            }
            (true, Level::Implicit) => {
                list.push(clamp);
                op::SAMPLE_CMP
            }
            (compare, Level::Bias) => {
                list.push(plain_level(self));
                list.push(clamp);
                if compare {
                    op::SAMPLE_CMP_BIAS
                } else {
                    op::SAMPLE_BIAS
                }
            }
            (false, Level::Explicit | Level::Zero) => {
                list.push(plain_level(self));
                op::SAMPLE_LEVEL
            }
            (true, Level::Zero) => op::SAMPLE_CMP_LEVEL_ZERO,
            (true, Level::Explicit) => {
                let level = plain_level(self);
                if level == self.real(float, 0.0) {
                    op::SAMPLE_CMP_LEVEL_ZERO
                } else {
                    list.push(level);
                    op::SAMPLE_CMP_LEVEL
                }
            }
            (compare, Level::Gradient) => {
                for g in p.gradient? {
                    list.append(&mut self.padded(g, 3, float));
                }
                list.push(clamp);
                if compare {
                    op::SAMPLE_CMP_GRAD
                } else {
                    op::SAMPLE_GRAD
                }
            }
        };
        if matches!(s.level, Level::Implicit | Level::Bias) {
            self.need_neighbours("a sample without a level");
        }
        let from = self.texel_scalar(t);
        self.check_sampled(from);
        let ty = self.t.scalar(from);
        let row = self.dx_call(op, ty, &list);
        Some(self.texel(i, row, from, s.status))
    }
    /// The only number of an operand as a `float`.
    fn float_of(&mut self, v: Val) -> Value {
        let s = self.scalar_of(v).unwrap_or(Scalar::F32);
        let x = self.leaf(v);
        self.convert(s, Scalar::F32, x)
    }
    fn gather(&mut self, i: &Inst, args: &[Val], t: &Texture, h: &Handle) -> Option<List<Value>> {
        let s = Sample::from_bits(i.data);
        let p = parts(s, args)?;
        let sampler = self.handle_of(args.get(1))?;
        if !matches!(t.shape, TexShape::D2 | TexShape::Cube) {
            self.unsupported("a gather from a texture of this shape in DXIL");
        }
        let coord = self.padded(p.coord, 4, Scalar::F32);
        let from = self.texel_scalar(t);
        let ty = self.t.scalar(from);
        let op = if s.compare {
            op::TEXTURE_GATHER_CMP
        } else {
            op::TEXTURE_GATHER
        };
        let mut rows = List::new();
        let given: List<Option<&Val>> = match p.offsets {
            [] => list![None],
            l => l.iter().map(Some).collect(),
        };
        for offset in given {
            let mut list = list![h.value, sampler.value];
            list.extend_from_slice(&coord);
            // Unlike a sample, a gather could always have offsets that are not constants.
            match offset {
                Some(o) => {
                    let o = self.padded(o, 2, Scalar::I32);
                    list.extend_from_slice(&o);
                }
                None => {
                    let zero = match t.shape {
                        TexShape::Cube => self.undef(self.t.int),
                        _ => self.int(0),
                    };
                    list.push(zero);
                    list.push(zero);
                }
            }
            list.push(self.int(s.component as u32));
            if let Some(&r) = p.reference {
                list.push(self.float_of(r));
            }
            rows.push(self.dx_call(op, ty, &list));
        }
        if let [row] = rows[..] {
            return Some(self.texel(i, row, from, s.status));
        }
        // With four offsets, each gather gives the component of its number.
        let to = self.result_scalar(i);
        let mut out = List::new();
        for (k, &row) in rows.iter().enumerate() {
            let v = self.extract(row, k as u32);
            out.push(self.convert(from, to, v));
        }
        if s.status {
            out.push(self.residency(i, rows[0]));
        }
        Some(out)
    }
    fn fetch(&mut self, i: &Inst, args: &[Val], t: &Texture, h: &Handle) -> Option<List<Value>> {
        let s = Sample::from_bits(i.data);
        let from = self.texel_scalar(t);
        // A texel of 64 bits comes as two integers.
        let is_wide = from.bits() == 64;
        let through = if is_wide { Scalar::U32 } else { from };
        let ty = self.t.scalar(through);
        let coord = self.padded(args.get(1)?, 3, Scalar::U32);
        let none = self.undef(self.t.int);
        let row = if t.shape == TexShape::Buffer {
            self.dx_call(op::BUFFER_LOAD, ty, &[h.value, coord[0], none])
        } else {
            let mut rest = args[2..].iter();
            let has_level = !t.is_storage() || t.multisample;
            let level = match rest.next().filter(|_| has_level) {
                Some(&v) => self.index(v),
                None if t.multisample => self.int(0),
                None => none,
            };
            let mut list = list![h.value, level];
            list.extend_from_slice(&coord);
            let offset = if s.offset { args.last() } else { None };
            list.append(&mut self.offsets(t, offset, false));
            self.dx_call(op::TEXTURE_LOAD, ty, &list)
        };
        if is_wide {
            let (low, high) = (self.extract(row, 0), self.extract(row, 1));
            let mut out = list![self.join(from, low, high)];
            if s.status {
                out.push(self.residency(i, row));
            }
            return Some(out);
        }
        Some(self.texel(i, row, from, s.status))
    }
    fn write_texel(&mut self, args: &[Val], t: &Texture, h: &Handle) {
        let to = self.texel_scalar(t);
        let from = self.scalar_of(args[2]).unwrap_or(to);
        let mut values: List<Value> = List::new();
        for v in self.leaves(args[2]) {
            let v = if self.is_undef(v) {
                self.scalar(from, 0)
            } else {
                v
            };
            values.push(self.convert(from, to, v));
        }
        let mut through = to;
        if to.bits() == 64 {
            values = values.iter().flat_map(|&v| self.split(to, v)).collect();
            through = Scalar::U32;
        }
        // The instruction writes all four components, whatever the texture has.
        let first = values[0];
        values.resize(4, first);
        let ty = self.t.scalar(through);
        let coord = self.padded(&args[1], 3, Scalar::U32);
        let mut list = list![h.value];
        let op = if t.shape == TexShape::Buffer {
            list.push(coord[0]);
            list.push(self.undef(self.t.int));
            op::BUFFER_STORE
        } else {
            list.extend_from_slice(&coord);
            op::TEXTURE_STORE
        };
        list.append(&mut values);
        list.push(self.byte(0xf));
        if t.multisample {
            list.push(self.int(0));
            self.dx_call(op::TEXTURE_STORE_SAMPLE, ty, &list);
        } else {
            self.dx_call(op, ty, &list);
        }
    }
    fn dimensions(
        &mut self,
        i: &Inst,
        args: &[Val],
        t: &Texture,
        h: &Handle,
    ) -> Option<List<Value>> {
        let has_levels = !matches!(
            self.record(h).kind,
            kind::TYPED_BUFFER | kind::TEXTURE_2DMS | kind::TEXTURE_2DMS_ARRAY
        );
        let level = match args.get(1) {
            Some(&v) if has_levels => self.index(v),
            _ if has_levels => self.int(0),
            _ => self.undef(self.t.int),
        };
        let all = self.dx_call(op::GET_DIMENSIONS, self.t.void, &[h.value, level]);
        let to = self.result_scalar(i);
        let fields = match i.op {
            Op::TexSize => 0..t.texel_coords(),
            // Levels and samples share the last place.
            _ => 3..4,
        };
        Some(
            fields
                .map(|k| {
                    let v = self.extract(all, k);
                    self.convert(Scalar::U32, to, v)
                })
                .collect(),
        )
    }
    fn level_of_detail(
        &mut self,
        i: &Inst,
        args: &[Val],
        t: &Texture,
        h: &Handle,
    ) -> Option<List<Value>> {
        let sampler = self.handle_of(args.get(1))?;
        self.need_neighbours("the level of a texture");
        // The array index does not take part.
        let n = t.shape.coords() as usize;
        let mut coord = self.padded(args.get(2)?, 4, Scalar::F32);
        coord.truncate(n);
        let none = self.undef(self.t.float);
        coord.resize(3, none);
        let mut list = list![h.value, sampler.value];
        list.append(&mut coord);
        list.push(self.bit(i.data == 0));
        let v = self.dx_call(op::CALCULATE_LOD, self.t.float, &list);
        let to = self.result_scalar(i);
        Some(list![self.convert(Scalar::F32, to, v)])
    }
}
