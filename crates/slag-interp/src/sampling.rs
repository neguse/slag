//! Texture instructions.

use crate::compute::{each, unsupported};
use crate::host::Handle;
use crate::machine::{Code, Strand, World};
use crate::memory;
use crate::scalar;
use crate::texture::{self, Class, Filter, Image, Lod, Lookup, Sampler, Texel};
use crate::{Event, Fault, limit};
use slag_base::{List, Span, text};
use slag_ir::*;

/// Whether numbers of a format can be read as a type of the shader.
fn fits(class: Class, s: Scalar) -> bool {
    matches!(class, Class::Uint | Class::Sint) != s.is_float()
}

/// A number of a texel as a type of the shader. Other signs of the same integers keep the bits.
fn from_texel(class: Class, s: Scalar, v: u64) -> u64 {
    match class {
        Class::Uint | Class::Sint => s.wrap(v),
        _ => scalar::cast(Scalar::F32, s, v),
    }
}

fn to_texel(class: Class, s: Scalar, v: u64) -> u64 {
    let shift = 64 - s.bits();
    match class {
        Class::Uint => v << shift >> shift,
        Class::Sint => ((v << shift) as i64 >> shift) as u64,
        _ => scalar::cast(s, Scalar::F32, v),
    }
}

/// A texture instruction and its types.
struct Use<'a> {
    i: &'a Inst,
    ty: Texture,
    /// What the texture holds, and what the instruction gives.
    elem: Scalar,
    to: Scalar,
    /// Whether the level depends on what the neighbours read.
    compares: bool,
    /// Components of the result, and of the last operand.
    count: usize,
    given: usize,
}

impl Use<'_> {
    fn number(&self, n: u32) -> u64 {
        scalar::cast(Scalar::U32, self.to, n as u64)
    }
}

/// The operands of a texture instruction after the texture and the sampler.
struct Operands<'a> {
    rest: &'a [(usize, Scalar)],
}

impl Operands<'_> {
    /// The first slot of the next operand and its type.
    fn next(&mut self) -> (usize, Scalar) {
        let (first, rest) = self.rest.split_first().unwrap_or((&(0, Scalar::U32), &[]));
        self.rest = rest;
        *first
    }
}

impl Strand {
    /// The image that a thread uses, after a check that the shader can read what the host bound.
    fn image<'w, P: Expanded>(
        &self,
        w: &'w World<P>,
        u: &Use,
        h: Handle,
    ) -> Result<Option<&'w Image>, Fault> {
        let Some(image) = w.host.image(h) else {
            return Ok(None);
        };
        let problem = if image.shape != u.ty.shape {
            text!(
                "a texture of shape '{}' is bound where the shader has '{}'",
                image.shape.name(),
                u.ty.shape.name()
            )
        } else if !fits(image.class(), u.elem) {
            text!(
                "a texture of format '{}' is bound where the shader reads '{}'",
                image.format.name(),
                u.elem.name()
            )
        } else {
            return Ok(Some(image));
        };
        Err(limit(Span::at(u.i.loc, 0), problem)
            .help("bind a texture of the kind that the shader declares")
            .into())
    }

    fn real(&self, (slot, s): (usize, Scalar), t: usize) -> f64 {
        scalar::to_f64(s, self.get(slot, t))
    }

    fn reals(&self, (slot, s): (usize, Scalar), t: usize, n: usize) -> [f64; 3] {
        [0, 1, 2].map(|k| {
            if k < n {
                self.real((slot + k, s), t)
            } else {
                0.0
            }
        })
    }

    fn whole(&self, (slot, _): (usize, Scalar), t: usize, axes: usize) -> [i64; 3] {
        [0, 1, 2].map(|k| {
            if k < axes {
                self.get(slot + k, t) as i64
            } else {
                0
            }
        })
    }

    /// How a coordinate moves to the next pixel, in x for `step` 1 and in y for `step` 2.
    fn moves(&self, (slot, s): (usize, Scalar), t: usize, step: usize, n: usize) -> [f64; 3] {
        [0, 1, 2].map(|k| match k < n {
            true => scalar::to_f64(s, self.difference(s, slot + k, t, step, false)),
            false => 0.0,
        })
    }

    pub fn texture<P: Expanded>(
        &mut self,
        w: &mut World<P>,
        c: Code<P>,
        id: InstId,
    ) -> Result<(), Fault> {
        let i = &c.body.insts[id];
        let args = c.body.args(id);
        let Type::Texture(ty) = c.program.type_of(c.body, args[0]) else {
            return Err(unsupported(i, "a texture of this type"));
        };
        let types = &c.program.module.types;
        let elem = types.get(ty.elem).scalar().unwrap_or(Scalar::F32);
        let slots: List<(usize, Scalar)> = args
            .iter()
            .map(|&a| {
                let s = c.program.type_of(c.body, a).scalar();
                (self.slot(c, a), s.unwrap_or(Scalar::U32))
            })
            .collect();
        let result = i.results.first().map(|v| c.body.values[v]);
        let u = Use {
            i,
            ty,
            elem,
            compares: w.compares(i),
            to: result
                .and_then(|r| types.get(r).scalar())
                .unwrap_or(Scalar::U32),
            count: result.map_or(0, |r| c.program.own.types[r].slots as usize),
            given: args.last().map_or(0, |&a| c.program.slots_of(c.body, a)),
        };
        let out = i.results.first().map_or(0, |v| self.value_slot(c, v));
        each!(self, t, {
            let mut ops = Operands { rest: &slots };
            let texture = Handle(self.get(ops.next().0, t));
            let found = match self.image(w, &u, texture)? {
                None => None,
                Some(image) => match i.op {
                    Op::TexSample | Op::TexGather | Op::TexLod => {
                        let sampler = match ty.combined {
                            true => Handle(texture.0 >> 32),
                            false => Handle(self.get(ops.next().0, t)),
                        };
                        match w.host.sampler(sampler) {
                            None => None,
                            Some(s) => Some(self.filtered(&u, image, s, ops, t)?),
                        }
                    }
                    Op::TexLoad | Op::TexStore | Op::TexAtomic => {
                        Some(self.texel(w, &u, texture, ops, t))
                    }
                    Op::TexSize => {
                        let level = match ops.rest.is_empty() {
                            true => 0,
                            false => self.get(ops.next().0, t),
                        };
                        Some(measure(&u, image, level))
                    }
                    Op::TexLevels => Some([u.number(image.levels); 4]),
                    Op::TexSamples => Some([u.number(image.samples); 4]),
                    _ => return Err(unsupported(i, "this instruction on a texture")),
                },
            };
            if found.is_none() {
                w.event(Event::MissingResource, i.loc);
            }
            for (k, v) in found
                .unwrap_or([0; 4])
                .into_iter()
                .enumerate()
                .take(u.count)
            {
                self.set(out + k, t, v);
            }
        });
        if let Some(status) = i.results.iter().nth(1) {
            // It says that all texels were in memory, which they always are here.
            let status = self.value_slot(c, status);
            each!(self, t, { self.set(status, t, 1) });
        }
        Ok(())
    }

    /// Reads through a sampler, or asks for the level that it would read.
    fn filtered(
        &self,
        u: &Use,
        image: &Image,
        sampler: &Sampler,
        mut ops: Operands,
        t: usize,
    ) -> Result<[u64; 4], Fault> {
        let info = Sample::from_bits(u.i.data);
        let coords = u.ty.shape.coords() as usize;
        let axes = u.ty.shape.texel_coords() as usize;
        let at = ops.next();
        let implicit = |bias| match u.compares {
            true => Lod::Moves(
                self.moves(at, t, 1, coords),
                self.moves(at, t, 2, coords),
                bias,
            ),
            // The bias counts from the largest level.
            false => Lod::Given(bias),
        };
        let mut l = Lookup {
            coord: self.reals(at, t, coords),
            layer: match u.ty.array {
                true => self.real((at.0 + coords, at.1), t),
                false => 0.0,
            },
            reference: None,
            lod: Lod::Given(0.0),
            offset: [0; 3],
            min_level: 0.0,
        };
        if u.i.op == Op::TexLod {
            l.lod = implicit(0.0);
            let (level, clamped) = texture::level_of_detail(image, sampler, &l);
            let level = if u.i.data == 0 { clamped } else { level };
            return Ok([scalar::from_f64(u.to, level); 4]);
        }
        if info.compare {
            l.reference = Some(self.real(ops.next(), t));
        }
        if u.i.op == Op::TexGather {
            let mut four = None;
            if info.offsets {
                four = Some([0; 4].map(|_| self.whole(ops.next(), t, axes)));
            } else if info.offset {
                l.offset = self.whole(ops.next(), t, axes);
            }
            let component = if info.compare {
                0
            } else {
                info.component as usize
            };
            let found = texture::gather(image, sampler, &l, component, four);
            return Ok(match image.class() {
                // Integers up to 32 bits survive the way through 64-bit floats.
                Class::Uint | Class::Sint => found.map(|v| u.to.wrap(v as i64 as u64)),
                _ => found.map(|v| scalar::from_f64(u.to, v)),
            });
        }
        let is_whole = matches!(image.class(), Class::Uint | Class::Sint);
        if is_whole && u.elem.bits() > 32 {
            return Err(unsupported(u.i, "sampling integers of 64 bits"));
        }
        // No API has a mean of integers, and devices read the nearest one whatever the sampler says.
        let nearest = Sampler {
            min: Filter::Nearest,
            mag: Filter::Nearest,
            mip: Filter::Nearest,
            max_anisotropy: 1,
            ..*sampler
        };
        let sampler = if is_whole { &nearest } else { sampler };
        l.lod = match info.level {
            Level::Implicit => implicit(0.0),
            Level::Bias => implicit(self.real(ops.next(), t)),
            Level::Explicit => Lod::Given(self.real(ops.next(), t)),
            Level::Zero => Lod::Given(0.0),
            Level::Gradient => {
                let (dx, dy) = (ops.next(), ops.next());
                Lod::Moves(self.reals(dx, t, coords), self.reals(dy, t, coords), 0.0)
            }
        };
        if info.offset {
            l.offset = self.whole(ops.next(), t, axes);
        }
        if info.min_level {
            l.min_level = self.real(ops.next(), t);
        }
        let found = texture::sample(image, sampler, &l);
        Ok(found.map(|v| match is_whole {
            true => u.to.wrap(v as i64 as u64),
            false => scalar::from_f64(u.to, v),
        }))
    }

    /// Reads or writes one texel. The result is what was there before.
    fn texel<P: Expanded>(
        &self,
        w: &mut World<P>,
        u: &Use,
        texture: Handle,
        mut ops: Operands,
        t: usize,
    ) -> [u64; 4] {
        let axes = u.ty.shape.texel_coords() as usize;
        let info = Sample::from_bits(u.i.data);
        let index = |v: u64| u32::try_from(v).unwrap_or(u32::MAX);
        let at = ops.next();
        let mut place = self.whole(at, t, axes);
        let mut texel = Texel::default();
        if u.ty.array || u.ty.shape == TexShape::Cube {
            texel.layer = index(self.get(at.0 + axes, t));
        }
        if u.ty.multisample {
            texel.sample = index(self.get(ops.next().0, t));
        }
        if u.i.op == Op::TexLoad {
            if !u.ty.multisample && !u.ty.is_storage() && u.ty.shape != TexShape::Buffer {
                texel.level = index(self.get(ops.next().0, t));
            }
            if info.offset {
                let by = self.whole(ops.next(), t, axes);
                place = [0, 1, 2].map(|k| place[k].saturating_add(by[k]));
            }
        }
        texel.at = place.map(|p| index(p as u64));
        let Some(image) = w.host.image_mut(texture) else {
            return [0; 4];
        };
        let class = image.class();
        let old = image.read(texel);
        let result = old.map_or([0; 4], |v| v.map(|v| from_texel(class, u.elem, v)));
        if u.i.op == Op::TexLoad {
            if old.is_none() {
                w.event(Event::ReadOutside, u.i.loc);
            }
            return result;
        }
        let value = ops.next().0;
        let new = if u.i.op == Op::TexStore {
            let filler = w.program.memory.filler;
            let is_part = u.i.flags & flags::PART != 0;
            Some([0, 1, 2, 3].map(|k| match k {
                k if k < u.given => self.get(value + k, t),
                _ if filler == Filler::First => self.get(value, t),
                _ if is_part => result[k],
                3 if filler == Filler::Opaque => scalar::cast(Scalar::U32, u.elem, 1),
                _ => 0,
            }))
        } else {
            let compare = self.get(ops.next().0, t);
            let what = Atomic::from_bits(u.i.data);
            memory::atomic(what, u.elem, result[0], self.get(value, t), compare)
                .map(|v| [v, 0, 0, 0])
        };
        if let Some(new) = new.filter(|_| !self.helper[t])
            && !image.write(texel, new.map(|v| to_texel(class, u.elem, v)))
        {
            w.event(Event::WriteOutside, u.i.loc);
        }
        result
    }
}

/// The size of a level, and the number of layers after it.
fn measure(u: &Use, image: &Image, level: u64) -> [u64; 4] {
    let axes = u.ty.shape.texel_coords() as usize;
    let cube = u.ty.shape == TexShape::Cube;
    let layers = image.layers / if cube { 6 } else { 1 };
    if level >= image.levels as u64 {
        return [0; 4];
    }
    let size = image.level_size(level as u32);
    [0, 1, 2, 3].map(|k| u.number(if k < axes { size[k] } else { layers }))
}
