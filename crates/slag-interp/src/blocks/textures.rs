//! Textures.

use super::*;
use Numbers::{Floats, Integers};

/// What can follow the place in a texture.
#[derive(Default)]
struct Extra {
    bias: Option<Typed>,
    lod: Option<Typed>,
    grad: Option<[Typed; 2]>,
    offset: Option<Typed>,
    sample: Option<Typed>,
    min_level: Option<Typed>,
}

impl<P: Expanded> Lines<'_, P> {
    fn extra(&mut self, parts: &[Part]) -> Option<Extra> {
        let mut e = Extra::default();
        let Some((mask, mut rest)) = parts.split_first() else {
            return Some(e);
        };
        let mask = self.number(mask)?;
        for bit in (0..32).filter(|b| mask >> b & 1 != 0) {
            // These say nothing about the result: private texels, and how integers grow, which the type says too.
            if matches!(bit, 10 | 12 | 13) {
                continue;
            }
            let (first, after) = rest.split_first()?;
            rest = after;
            let v = self.value(first)?;
            match bit {
                0 => e.bias = Some(v),
                1 => e.lod = Some(v),
                2 => {
                    let (second, after) = rest.split_first()?;
                    rest = after;
                    e.grad = Some([v, self.value(second)?]);
                }
                3 | 4 => e.offset = Some(v),
                6 => e.sample = Some(v),
                7 => e.min_level = Some(v),
                _ => return None,
            }
        }
        rest.is_empty().then_some(e)
    }
    /// A place in a texture. A longer vector is fine, and what is too much counts nothing.
    fn place_in(&mut self, v: Typed, as_: Numbers, wanted: u32) -> Option<Typed> {
        let v = self.take(v, as_)?;
        let (s, 0, n) = self.shape(v.ty)? else {
            return None;
        };
        if (n as u32) < wanted {
            return None;
        }
        let ty = self.m.types.vector(s, wanted);
        self.resize(v, ty)
    }
    fn image(&mut self, p: &Part) -> Option<(Typed, Texture)> {
        let v = self.value(p)?;
        match self.m.ty(v.ty) {
            Type::Texture(t) => Some((v, t)),
            _ => None,
        }
    }
    /// The four numbers of a texel in the type that the line names, from an element with fewer.
    fn texel(&mut self, v: Typed, ty: TypeId) -> Option<Typed> {
        let ((from, ..), (to, 0, 4)) = (self.shape(v.ty)?, self.shape(ty)?) else {
            return None;
        };
        let fits = from.is_float() == to.is_float() && from.is_int() == to.is_int();
        if !fits {
            return None;
        }
        self.resize(v, ty)
    }

    pub(super) fn texture(&mut self, name: &str, parts: &[Part], ty: TypeId) -> Option<Typed> {
        if name.starts_with("ImageSample") || name.ends_with("Gather") || name == "ImageQueryLod" {
            return self.sampled(name, parts, ty);
        }
        let (what, parts) = parts.split_first()?;
        if name == "Image" {
            if let Part::Id(id) = what
                && let Some(Known::Sampled(t, _)) = self.ids.get(id)
            {
                return Some(*t);
            }
            let (v, t) = self.image(what)?;
            let alone = Texture {
                combined: false,
                ..t
            };
            let alone = self.m.types.add(Type::Texture(alone));
            return t.combined.then(|| self.emit(Op::TexPart, 0, &[v], alone));
        }
        let (v, t) = self.image(what)?;
        if t.combined {
            return None;
        }
        let uint = self.m.types.scalar(Scalar::U32);
        match (name, parts) {
            ("ImageFetch" | "ImageRead", [at, extra @ ..]) => {
                let is_read = name == "ImageRead";
                if is_read != t.is_storage() {
                    return None;
                }
                let (at, e) = (self.value(at)?, self.extra(extra)?);
                if e.bias.is_some() || e.grad.is_some() || e.min_level.is_some() {
                    return None;
                }
                let mut args = List::from([v, self.place_in(at, Integers, t.texel_coords())?]);
                if t.multisample {
                    args.push(e.sample?);
                } else if t.access == Access::Read && t.shape != TexShape::Buffer {
                    args.push(match e.lod {
                        Some(l) => l,
                        None => self.uint(0),
                    });
                }
                args.extend(e.offset);
                let of = match t.is_storage() {
                    true => {
                        let (s, ..) = self.shape(t.elem)?;
                        self.m.types.vector(s, 4)
                    }
                    false => t.elem,
                };
                let how = Sample {
                    offset: e.offset.is_some(),
                    ..Sample::PLAIN
                };
                let v = self.emit(Op::TexLoad, how.to_bits(), &args, of);
                self.texel(v, ty)
            }
            ("ImageQuerySize" | "ImageQuerySizeLod", level) => {
                let mut args = List::from([v]);
                args.extend(self.values(level)?);
                let size = self.m.types.vector(Scalar::U32, t.texel_coords());
                (args.len() < 3).then(|| self.emit(Op::TexSize, 0, &args, size))
            }
            ("ImageQueryLevels", []) => Some(self.emit(Op::TexLevels, 0, &[v], uint)),
            ("ImageQuerySamples", []) => Some(self.emit(Op::TexSamples, 0, &[v], uint)),
            _ => None,
        }
    }

    /// Instructions that go through a sampler.
    fn sampled(&mut self, name: &str, parts: &[Part], ty: TypeId) -> Option<Typed> {
        let (what, parts) = parts.split_first()?;
        let mut args = match what {
            Part::Id(id) if let Some(Known::Sampled(t, s)) = self.ids.get(id) => {
                List::from([*t, *s])
            }
            what => List::from([self.value(what)?]),
        };
        let Type::Texture(t) = self.m.ty(args[0].ty) else {
            return None;
        };
        if t.combined != (args.len() == 1) {
            return None;
        }
        let (at, mut parts) = parts.split_first()?;
        let at = self.value(at)?;
        if name == "ImageQueryLod" {
            // Layers have no part in the choice of the level.
            args.push(self.place_in(at, Floats, t.shape.coords())?);
            let float = self.m.types.scalar(Scalar::F32);
            let levels = [0, 1].map(|k| self.emit(Op::TexLod, k, &args, float));
            let both = self.m.types.vector(Scalar::F32, 2);
            return Some(self.emit(Op::Make, 0, &levels, both));
        }
        args.push(self.place_in(at, Floats, t.coords())?);
        let mut how = Sample::PLAIN;
        let is_gather = name.ends_with("Gather");
        let has_reference = name.contains("Dref");
        if has_reference || is_gather {
            let (next, after) = parts.split_first()?;
            parts = after;
            if has_reference {
                how.compare = true;
                let r = self.value(next)?;
                args.push(self.take(r, Floats)?);
            } else {
                how.component = u8::try_from(self.number(next)?).ok().filter(|&c| c < 4)?;
            }
        }
        if name.contains("Proj") {
            return None;
        }
        let e = self.extra(parts)?;
        if e.sample.is_some() {
            return None;
        }
        how.level = match (e.bias, e.lod, e.grad) {
            (None, None, None) if is_gather || name.ends_with("ImplicitLod") => Level::Implicit,
            (Some(b), None, None) if name.ends_with("ImplicitLod") => {
                args.push(b);
                Level::Bias
            }
            (None, Some(l), None) if name.ends_with("ExplicitLod") => {
                args.push(l);
                Level::Explicit
            }
            (None, None, Some(g)) if name.ends_with("ExplicitLod") => {
                args.extend(g);
                Level::Gradient
            }
            _ => return None,
        };
        how.offset = e.offset.is_some();
        args.extend(e.offset);
        how.min_level = e.min_level.is_some();
        args.extend(e.min_level);
        let (s, ..) = self.shape(t.elem)?;
        let (op, of) = match (is_gather, how.compare) {
            (true, _) => (Op::TexGather, self.m.types.vector(s, 4)),
            (_, true) => (Op::TexSample, ty),
            _ => (Op::TexSample, t.elem),
        };
        if how.compare && !is_gather && !matches!(self.m.ty(ty), Type::Scalar(s) if s.is_float()) {
            return None;
        }
        let v = self.emit(op, how.to_bits(), &args, of);
        match how.compare && !is_gather {
            true => Some(v),
            false => self.texel(v, ty),
        }
    }

    pub(super) fn image_write(&mut self, parts: &[Part]) -> Option<()> {
        let [what, at, v, extra @ ..] = parts else {
            return None;
        };
        let (image, t) = self.image(what)?;
        // Every operand that can follow would say something about the place.
        let mask = extra.first().map_or(Some(0), |m| self.number(m))?;
        if !t.access.writes() || t.multisample || mask & !(1 << 10 | 3 << 12) != 0 {
            return None;
        }
        let at = self.value(at)?;
        let at = self.place_in(at, Integers, t.texel_coords())?;
        let v = self.value(v)?;
        let v = if v.ty == t.elem {
            v
        } else {
            let (s, ..) = self.shape(t.elem)?;
            let four = self.m.types.vector(s, 4);
            let v = self.texel(v, four)?;
            self.give(v, four)?
        };
        self.out.emit(Op::TexStore, 0, &[image.v, at.v, v.v], &[]);
        Some(())
    }
}
