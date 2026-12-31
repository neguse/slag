//! The rules for instructions on textures.

use super::Verifier;
use crate::body::*;
use crate::module::*;
use crate::op::*;
use crate::types::*;

impl<P: Expanded> Verifier<'_, P> {
    pub(super) fn texture(
        &mut self,
        i: &Inst,
        args: &[TypeId],
        results: &[TypeId],
    ) -> Option<bool> {
        let one = |n: usize| args.len() == n && results.len() == 1;
        let ty = |v: &Self, k: usize| args.get(k).map(|&t| v.m.ty(t));
        let [bool_, uint] = [Scalar::Bool, Scalar::U32].map(|s| self.m.types.scalar(s));
        let Type::Texture(t) = ty(self, 0)? else {
            return Some(false);
        };
        Some(match i.op {
            Op::TexSample | Op::TexGather => {
                let s = Sample::from_bits(i.data);
                let result = self.m.ty(*results.first()?);
                let fits = match (i.op, s.compare) {
                    (Op::TexGather, _) => result.width() == Some(4),
                    (_, true) => result.width() == Some(1),
                    _ => results[0] == t.elem,
                };
                self.sample(&t, s, args.get(1..)?, false)?.is_empty()
                    && self.has_status(s, results)
                    && fits
            }
            Op::TexFeedback => {
                let s = Sample::from_bits(i.data);
                let Type::Texture(paired) = ty(self, 1)? else {
                    return Some(false);
                };
                results.is_empty()
                    && t.access.is_feedback()
                    && self.sample(&paired, s, args.get(2..)?, true)?.is_empty()
            }
            Op::TexFootprint => {
                let s = Sample::from_bits(i.data);
                let place = self.m.types.vector(Scalar::U32, t.shape.coords());
                let mask = self.m.types.vector(Scalar::U32, 2);
                self.sample(&t, s, args.get(1..)?, false)? == [uint, bool_]
                    && results == [bool_, place, place, mask, uint, uint]
            }
            Op::TexLoad => {
                let s = Sample::from_bits(i.data);
                let has_level =
                    t.multisample || (t.access == Access::Read && t.shape != TexShape::Buffer);
                let rest = args.get(2..)?;
                let (level, rest) = rest.split_at_checked(has_level as usize)?;
                self.is_texel_place(&t, args[1])
                    && level.iter().all(|&l| self.is_index(l))
                    && self.is_offset(&t, s, rest)
                    && self.has_status(s, results)
                    && self.is_texel(&t, *results.first()?)
            }
            Op::TexStore => {
                let n = t.place_operands();
                args.len() == n + 1
                    && results.is_empty()
                    && t.access.writes()
                    && self.is_texel(&t, args[n])
                    && args[2..n].iter().all(|&s| self.is_index(s))
                    && self.is_texel_place(&t, args[1])
            }
            Op::TexAtomic => {
                let what = Atomic::from_bits(i.data);
                // What names the texel stands for the one address of other atomic instructions.
                let first = t.place_operands();
                let n = what.operands() + first - 1;
                let orders = args.get(n..)?;
                (orders.is_empty() || orders.len() == what.orders())
                    && orders.iter().all(|&t| self.is_index(t))
                    && self.is_texel_place(&t, args[1])
                    && args[2..first].iter().all(|&s| self.is_index(s))
                    && args[first..n].iter().all(|&a| a == t.elem)
                    && results == [t.elem]
            }
            Op::TexSize => {
                let r = self.m.types.vector(Scalar::U32, t.texel_coords());
                args.len() <= 2 && args[1..].iter().all(|&l| self.is_index(l)) && results == [r]
            }
            Op::TexLevels | Op::TexSamples => one(1) && results[0] == uint,
            Op::TexSamplePosition => {
                one(2)
                    && self.is_index(args[1])
                    && results[0] == self.m.types.vector(Scalar::F32, 2)
            }
            Op::SubpassLoad => {
                one(1 + t.multisample as usize)
                    && args[1..].iter().all(|&s| self.is_index(s))
                    && t.shape == TexShape::Subpass
                    && results[0] == t.elem
            }
            Op::TexLod => {
                let (samplers, rest) = args[1..].split_at_checked(usize::from(!t.combined))?;
                one(3 - t.combined as usize)
                    && samplers.iter().all(|&s| self.is_sampler(s))
                    // The layer makes no difference to the level, so it can be left out.
                    && (self.is_slope(&t, rest[0]) || self.is_sampled_place(&t, rest[0]))
                    && self.is_factor(results[0])
            }
            _ => false,
        })
    }
    /// The operands behind those that say what is sampled, where, and how. `None` when one of these is missing or of another type.
    fn sample<'a>(
        &self,
        t: &Texture,
        s: Sample,
        args: &'a [TypeId],
        is_feedback: bool,
    ) -> Option<&'a [TypeId]> {
        // A program can use one that compares without a comparison, and the other way round, but only some targets can say this.
        let (samplers, rest) = args.split_at_checked(usize::from(!t.combined))?;
        let (&coord, rest) = rest.split_first()?;
        let (reference, rest) = rest.split_at_checked(s.compare as usize)?;
        let numbers = matches!(s.level, Level::Bias | Level::Explicit) as usize;
        let slopes = if s.level == Level::Gradient { 2 } else { 0 };
        let (numbers, rest) = rest.split_at_checked(numbers)?;
        let (slopes, rest) = rest.split_at_checked(slopes)?;
        let (offsets, rest) = rest.split_at_checked(s.offset as usize + 4 * s.offsets as usize)?;
        let (least, rest) = rest.split_at_checked(s.min_level as usize)?;
        let fits = self.is_sampled_place(t, coord)
            && samplers.iter().all(|&s| self.is_sampler(s))
            // The functions for feedback take a slope that goes through the layers as well.
            && slopes.iter().all(|&s| self.is_slope(t, s) || is_feedback && self.is_sampled_place(t, s))
            && offsets.iter().all(|&o| self.is_move(t, o))
            && [reference, numbers, least]
                .iter()
                .all(|l| l.iter().all(|&n| self.is_factor(n)));
        fits.then_some(rest)
    }
    /// Whether an instruction gives a status exactly when it says so.
    fn has_status(&self, s: Sample, results: &[TypeId]) -> bool {
        match results {
            [_] => !s.status,
            [_, status] => {
                let status = self.m.ty(*status);
                let kinds = [Scalar::Bool, Scalar::U32].map(Type::Scalar);
                s.status && kinds.contains(&status)
            }
            _ => false,
        }
    }
    fn is_sampler(&self, t: TypeId) -> bool {
        matches!(self.m.ty(t), Type::Sampler { .. })
    }
    /// Whether it is one number with a fraction.
    fn is_factor(&self, t: TypeId) -> bool {
        matches!(self.m.ty(t), Type::Scalar(s) if s.is_float())
    }
    /// Whether it is a place where a texture can be sampled, with the number of the layer.
    fn is_sampled_place(&self, t: &Texture, ty: TypeId) -> bool {
        let ty = self.m.ty(ty);
        ty.is_float() && ty.width() == Some(t.coords())
    }
    /// Whether it is a place in one layer, or how a place changes.
    fn is_slope(&self, t: &Texture, ty: TypeId) -> bool {
        let ty = self.m.ty(ty);
        ty.is_float() && ty.width() == Some(t.shape.coords())
    }
    /// Whether it says by how many texels a place moves.
    fn is_move(&self, t: &Texture, ty: TypeId) -> bool {
        let ty = self.m.ty(ty);
        // The place moves on one side of a cube, and never to another one.
        let is_flat = t.shape == TexShape::Cube && ty.width() == Some(2);
        ty.scalar().is_some_and(Scalar::is_int) && (is_flat || ty.width() == Some(t.shape.coords()))
    }
    fn is_offset(&self, t: &Texture, s: Sample, rest: &[TypeId]) -> bool {
        rest.len() == s.offset as usize && rest.iter().all(|&o| self.is_move(t, o))
    }
    /// Whether it is the place of one texel.
    fn is_texel_place(&self, t: &Texture, ty: TypeId) -> bool {
        let ty = self.m.ty(ty);
        ty.scalar().is_some_and(Scalar::is_int) && ty.width().is_some_and(|n| t.is_place(n))
    }
    /// Whether a texel can be read or written as this type: as its element, or as four components when a shader can write to the texture.
    fn is_texel(&mut self, t: &Texture, ty: TypeId) -> bool {
        let scalar = self.m.ty(t.elem).scalar();
        let four = scalar.map(|s| self.m.types.vector(s, 4));
        ty == t.elem || t.is_storage() && Some(ty) == four
    }
}
