//! Textures and images.

use super::func::{Body, Handle, Value};
use super::names::{capability, image_format, image_operands, memory_semantics, op, storage_class};
use super::types::{like, vector};
use slag_base::{List, text};
use slag_ir::*;

/// The optional operands of an image instruction. The specification orders them by the bits of their mask.
#[derive(Default)]
struct Extras {
    mask: u32,
    ids: List<u32>,
}

impl Extras {
    fn add(&mut self, bit: u32, ids: &[u32]) {
        debug_assert!(bit > self.mask);
        self.mask |= bit;
        self.ids.extend_from_slice(ids);
    }
    fn append_to(&self, words: &mut List<u32>) {
        if self.mask != 0 {
            words.push(self.mask);
            words.extend_from_slice(&self.ids);
        }
    }
}

impl Body<'_, '_> {
    fn texture_of(&mut self, v: Val) -> Option<(u32, Texture)> {
        let Type::Texture(t) = self.type_of(v) else {
            self.e
                .internal(text!("a texture instruction has no texture"));
            return None;
        };
        Some((self.bound(v), t))
    }
    /// The id of a resource without a variable: what the program found by its address, or what `spirv_asm` has given.
    pub fn made(&self, v: Val) -> Option<u32> {
        match self.values[v.as_value()?] {
            Value::Id(id) if self.type_of(v).is_resource() => Some(id),
            _ => None,
        }
    }
    /// The resource for which the program has an address or a number of the device.
    pub fn resource_at(&mut self, i: &Inst, at: Val) -> u32 {
        let t = i.results.first().map(|r| self.type_of(Val::value(r)));
        let t = t.unwrap_or(Type::AccelerationStructure);
        let (convert, ty) = match &t {
            Type::Texture(x) => {
                let convert = match x.combined {
                    true => op::ConvertUToSampledImageNV,
                    false => op::ConvertUToImageNV,
                };
                (convert, self.e.texture_type(x, None))
            }
            Type::Sampler { .. } => (op::ConvertUToSamplerNV, self.e.ty(t)),
            _ => (op::ConvertUToAccelerationStructureKHR, self.e.ty(t)),
        };
        if t != Type::AccelerationStructure {
            self.e.capability(capability::BindlessTextureNV);
        }
        let at = self.id(at);
        let id = self.op_as(convert, ty, &[at]);
        if self.nonuniform.contains(&at) {
            self.mark_nonuniform(id);
        }
        id
    }
    /// Loads what the host has bound for a texture, a sampler or an acceleration structure.
    pub fn bound(&mut self, v: Val) -> u32 {
        if let Some(id) = self.made(v) {
            return id;
        }
        let Some(h) = self.handle(v) else { return 0 };
        let whole = self.bound_whole(&h);
        match self.type_of(v) {
            Type::Texture(t) if h.without_sampler => self.image_in(whole, &t, h.nonuniform),
            _ => whole,
        }
    }
    /// The type of the image that a value stands for.
    ///
    /// The type of a storage image says its format, and only the declaration of the image knows that.
    pub fn image_type_of(&mut self, v: Val, t: &Texture) -> u32 {
        let value = v.as_value().map(|v| &self.values[v]);
        let global = match value {
            Some(Value::Handle(h)) if t.is_storage() => h.global,
            _ => return self.e.image_type(t, None),
        };
        let stages = self.e.funcs[self.f].stages;
        self.e.slot(global, stages);
        self.e.bound_type(global)
    }
    fn image_in(&mut self, combined: u32, t: &Texture, nonuniform: bool) -> u32 {
        let ty = self.e.image_type(t, None);
        let id = self.op_as(op::Image, ty, &[combined]);
        if nonuniform {
            self.mark_nonuniform(id);
        }
        id
    }
    fn bound_whole(&mut self, h: &Handle) -> u32 {
        // The same place gives the same value anywhere in a block.
        let is_same =
            |l: &Handle| l.global == h.global && l.path == h.path && l.nonuniform == h.nonuniform;
        if let Some(l) = self.loaded.iter().find(|l| is_same(&l.0)) {
            return l.1;
        }
        let Some((p, ty)) = self.binding(h) else {
            return 0;
        };
        let id = self.op_as(op::Load, ty, &[p]);
        self.loaded.push((h.clone(), id));
        if h.nonuniform {
            self.mark_nonuniform(id);
        }
        id
    }
    /// The pointer to the place where a texture or a sampler is bound, and the type of what is there.
    fn binding(&mut self, h: &Handle) -> Option<(u32, u32)> {
        if let Some(p) = self.descriptor(h) {
            return Some((p, self.e.bound_type(h.global)));
        }
        let (id, class) = self.variable_of(h.global)?;
        let ty = self.e.bound_type(h.global);
        Some((self.chain(id, class, ty, &h.path, h.nonuniform), ty))
    }
    /// The image without the sampler that it may carry.
    pub fn image(&mut self, v: Val) -> Option<(u32, Texture)> {
        let (id, t) = self.texture_of(v)?;
        if !t.combined {
            return Some((id, t));
        }
        let differs = self.differs(v);
        Some((self.image_in(id, &t, differs), t))
    }
    fn float32(&mut self, v: Val) -> u32 {
        let t = self.type_of(v);
        let id = self.id(v);
        self.convert(id, t, like(t, Scalar::F32))
    }
    /// The four 32-bit numbers that image instructions work with, as the element type of the texture.
    fn texel_as(&mut self, v: u32, s: Scalar, n: u32, to: Type) -> u32 {
        let want = to.width().unwrap_or(1);
        let v = self.resize(v, vector(s, n), want);
        self.convert(v, vector(s, want), to)
    }
    /// Appends an instruction that may also tell whether the texels are in memory. Gives the texel.
    fn read(
        &mut self,
        i: &Inst,
        plain: u16,
        sparse: u16,
        ty: Type,
        words: &[u32],
        differs: bool,
    ) -> u32 {
        if !Sample::from_bits(i.data).status {
            let id = self.op(plain, ty, words);
            if differs {
                self.mark_nonuniform(id);
            }
            return id;
        }
        self.e.capability(capability::SparseResidency);
        let int = Type::Scalar(Scalar::I32);
        let parts = [self.e.ty(int), self.e.ty(ty)];
        let pair = self.e.w.declare(op::TypeStruct, None, &parts);
        let both = self.op_as(sparse, pair, words);
        let code = self.op(op::CompositeExtract, int, &[both, 0]);
        if let Some(v) = i.results.iter().nth(1) {
            let t = self.e.m.ty(self.b.values[v]);
            let status = if t.scalar() == Some(Scalar::Bool) {
                self.op(op::ImageSparseTexelsResident, t, &[code])
            } else {
                self.convert(code, int, t)
            };
            self.set(i, 1, status);
        }
        self.op(op::CompositeExtract, ty, &[both, 1])
    }

    pub fn texture(&mut self, i: &Inst, args: &[Val]) {
        let t = i
            .results
            .first()
            .map_or(Type::Void, |v| self.e.m.ty(self.b.values[v]));
        let id = match i.op {
            Op::TexSample => self.sample(i, args, t),
            Op::TexGather => self.gather(i, args, t),
            Op::TexLoad => self.texel(i, args, t),
            Op::TexStore => {
                self.write_texel(i, args);
                return;
            }
            Op::TexSize => self.size(args, t),
            Op::TexLevels | Op::TexSamples => {
                self.e.capability(capability::ImageQuery);
                let Some((image, _)) = self.image(args[0]) else {
                    return;
                };
                let op = if i.op == Op::TexLevels {
                    op::ImageQueryLevels
                } else {
                    op::ImageQuerySamples
                };
                self.op(op, t, &[image])
            }
            Op::TexLod => self.level(i, args, t),
            Op::SubpassLoad => self.attachment(args, t),
            Op::Resident => {
                self.e.capability(capability::SparseResidency);
                let code = self.id(args[0]);
                self.op(op::ImageSparseTexelsResident, t, &[code])
            }
            Op::TexFootprint => {
                self.footprint(i, args);
                return;
            }
            Op::TexSamplePosition => {
                self.e.unsupported("the place of a sample in SPIR-V");
                return;
            }
            _ => self.texel_atomic(i, args, t),
        };
        self.set(i, 0, id);
    }
    /// The image together with its sampler, and how many operands they took.
    fn sampled(&mut self, args: &[Val]) -> Option<(u32, Texture, usize)> {
        let (image, t) = self.texture_of(args[0])?;
        if t.combined {
            return Some((image, t, 1));
        }
        let sampler = self.bound(args[1]);
        let ty = self.e.image_type(&t, None);
        let ty = self.e.w.declare(op::TypeSampledImage, None, &[ty]);
        let id = self.op_as(op::SampledImage, ty, &[image, sampler]);
        if self.differs(args[0]) || self.differs(args[1]) {
            self.mark_nonuniform(id);
        }
        Some((id, t, 2))
    }
    /// Whether the resource may be a different one for each thread.
    fn differs(&mut self, v: Val) -> bool {
        if let Some(id) = self.made(v) {
            return self.nonuniform.contains(&id);
        }
        self.handle(v).is_some_and(|h| h.nonuniform)
    }
    fn sample(&mut self, i: &Inst, args: &[Val], t: Type) -> u32 {
        let s = Sample::from_bits(i.data);
        let Some((image, tex, used)) = self.sampled(args) else {
            return 0;
        };
        let mut rest = args[used..].iter().copied();
        let mut next = || rest.next().unwrap_or(args[0]);
        let mut words = List::from([image, self.float32(next())]);
        if s.compare {
            words.push(self.float32(next()));
        }
        let mut x = Extras::default();
        match s.level {
            Level::Implicit => {}
            Level::Bias => x.add(image_operands::Bias, &[self.float32(next())]),
            Level::Explicit => x.add(image_operands::Lod, &[self.float32(next())]),
            Level::Gradient => {
                let (dx, dy) = (next(), next());
                let d = [self.float32(dx), self.float32(dy)];
                x.add(image_operands::Grad, &d);
            }
            Level::Zero => {
                let zero = self.e.float(Scalar::F32, 0.0);
                x.add(image_operands::Lod, &[zero]);
            }
        }
        if s.offset {
            let v = next();
            if !v.is_const() {
                self.e
                    .unsupported("an offset that is not a constant, when sampling in SPIR-V,");
            }
            x.add(image_operands::ConstOffset, &[self.id(v)]);
        }
        if s.min_level {
            self.e.capability(capability::MinLod);
            x.add(image_operands::MinLod, &[self.float32(next())]);
        }
        x.append_to(&mut words);
        let implicit = matches!(s.level, Level::Implicit | Level::Bias);
        let (plain, sparse) = match (s.compare, implicit) {
            (false, true) => (op::ImageSampleImplicitLod, op::ImageSparseSampleImplicitLod),
            (false, false) => (op::ImageSampleExplicitLod, op::ImageSparseSampleExplicitLod),
            (true, true) => (
                op::ImageSampleDrefImplicitLod,
                op::ImageSparseSampleDrefImplicitLod,
            ),
            (true, false) => (
                op::ImageSampleDrefExplicitLod,
                op::ImageSparseSampleDrefExplicitLod,
            ),
        };
        let scalar = self.e.texel_scalar(tex.elem);
        let n = if s.compare { 1 } else { 4 };
        let r = self.read(i, plain, sparse, vector(scalar, n), &words, false);
        self.texel_as(r, scalar, n, t)
    }
    fn gather(&mut self, i: &Inst, args: &[Val], t: Type) -> u32 {
        let s = Sample::from_bits(i.data);
        let Some((image, tex, used)) = self.sampled(args) else {
            return 0;
        };
        let mut rest = args[used..].iter().copied();
        let mut next = || rest.next().unwrap_or(args[0]);
        let mut words = List::from([image, self.float32(next())]);
        let (plain, sparse) = if s.compare {
            words.push(self.float32(next()));
            (op::ImageDrefGather, op::ImageSparseDrefGather)
        } else {
            words.push(self.e.int(s.component as i32));
            (op::ImageGather, op::ImageSparseGather)
        };
        let scalar = self.e.texel_scalar(tex.elem);
        let ty = vector(scalar, 4);
        let offset = |b: &mut Self, v: Val| {
            let mut x = Extras::default();
            if v.is_const() {
                x.add(image_operands::ConstOffset, &[b.id(v)]);
            } else {
                b.e.capability(capability::ImageGatherExtended);
                x.add(image_operands::Offset, &[b.id(v)]);
            }
            x
        };
        if s.offsets {
            let offsets = [next(), next(), next(), next()];
            if offsets.iter().all(|v| v.is_const()) {
                self.e.capability(capability::ImageGatherExtended);
                let ids = self.ids(&offsets);
                let elem = self.type_of(offsets[0]);
                let elem = self.e.ty(elem);
                let array = self.e.array(elem, 4, 0);
                let all = self.e.w.declare(op::ConstantComposite, Some(array), &ids);
                let mut x = Extras::default();
                x.add(image_operands::ConstOffsets, &[all]);
                x.append_to(&mut words);
                let r = self.read(i, plain, sparse, ty, &words, false);
                return self.texel_as(r, scalar, 4, t);
            }
            // Each offset has a gather of its own, of which the texel at the offset itself is the last one.
            let mut parts = List::new();
            for v in offsets {
                let mut words = words.clone();
                offset(self, v).append_to(&mut words);
                let r = self.read(i, plain, sparse, ty, &words, false);
                parts.push(self.op(op::CompositeExtract, vector(scalar, 1), &[r, 3]));
            }
            let r = self.op(op::CompositeConstruct, ty, &parts);
            return self.texel_as(r, scalar, 4, t);
        }
        if s.offset {
            offset(self, next()).append_to(&mut words);
        }
        let r = self.read(i, plain, sparse, ty, &words, false);
        self.texel_as(r, scalar, 4, t)
    }
    fn texel(&mut self, i: &Inst, args: &[Val], t: Type) -> u32 {
        let s = Sample::from_bits(i.data);
        let Some((image, tex)) = self.image(args[0]) else {
            return 0;
        };
        let storage = tex.is_storage();
        let mut at = self.id(args[1]);
        let mut rest = args[2..].iter().copied();
        let mut x = Extras::default();
        let level = (tex.multisample || !storage && tex.shape != TexShape::Buffer)
            .then(|| rest.next())
            .flatten();
        if s.offset
            && let Some(v) = rest.next()
        {
            // Not every instruction has an operand for it, but moving the coordinate does the same.
            let (ct, ot) = (self.type_of(args[1]), self.type_of(v));
            let o = self.id(v);
            let o = self.convert(o, ot, like(ot, ct.scalar().unwrap_or(Scalar::I32)));
            let o = self.resize(
                o,
                like(ot, ct.scalar().unwrap_or(Scalar::I32)),
                ct.width().unwrap_or(1),
            );
            at = self.op(op::IAdd, ct, &[at, o]);
        }
        if let Some(l) = level {
            let bit = if tex.multisample {
                image_operands::Sample
            } else {
                image_operands::Lod
            };
            x.add(bit, &[self.id(l)]);
        }
        if storage {
            self.shared_texel(i, &mut x, true);
        }
        let mut words = List::from([image, at]);
        x.append_to(&mut words);
        let scalar = self.e.texel_scalar(tex.elem);
        let (plain, sparse) = if storage {
            if !self.has_format(args[0], &tex) {
                self.e.capability(capability::StorageImageReadWithoutFormat);
            }
            (op::ImageRead, op::ImageSparseRead)
        } else {
            (op::ImageFetch, op::ImageSparseFetch)
        };
        let r = self.read(i, plain, sparse, vector(scalar, 4), &words, false);
        self.texel_as(r, scalar, 4, t)
    }
    /// Says in the memory model of Vulkan that other threads use the texels, which barriers would ignore otherwise.
    fn shared_texel(&mut self, i: &Inst, x: &mut Extras, is_load: bool) {
        if !self.e.has_vulkan_memory {
            return;
        }
        if i.flags & flags::COHERENT != 0 {
            let seen = match is_load {
                true => image_operands::MakeTexelVisible,
                false => image_operands::MakeTexelAvailable,
            };
            let scope = self.e.scope(Scope::QueueFamily);
            x.add(seen, &[scope]);
        }
        x.add(image_operands::NonPrivateTexel, &[]);
    }
    /// Asks which texels a sample would read.
    fn footprint(&mut self, i: &Inst, args: &[Val]) {
        let s = Sample::from_bits(i.data);
        let Some((image, _, used)) = self.sampled(args) else {
            return;
        };
        self.e.capability(capability::ImageFootprintNV);
        self.e.extension("SPV_NV_shader_image_footprint");
        let mut rest = args[used..].iter().copied();
        let mut next = || rest.next().unwrap_or(args[0]);
        let place = self.float32(next());
        let mut x = Extras::default();
        match s.level {
            Level::Bias => x.add(image_operands::Bias, &[self.float32(next())]),
            Level::Explicit => x.add(image_operands::Lod, &[self.float32(next())]),
            Level::Gradient => {
                let (dx, dy) = (next(), next());
                let d = [self.float32(dx), self.float32(dy)];
                x.add(image_operands::Grad, &d);
            }
            _ => {}
        }
        if s.min_level {
            self.e.capability(capability::MinLod);
            x.add(image_operands::MinLod, &[self.float32(next())]);
        }
        let (size, coarse) = (self.id(next()), self.id(next()));
        let mut words = List::from([image, place, size, coarse]);
        x.append_to(&mut words);
        let types: List<Type> = i
            .results
            .iter()
            .map(|v| self.e.m.ty(self.b.values[v]))
            .collect();
        let parts: List<u32> = types.iter().map(|&t| self.e.ty(t)).collect();
        let all = self.e.w.declare(op::TypeStruct, None, &parts);
        let all = self.op_as(op::ImageSampleFootprintNV, all, &words);
        for (k, &t) in types.iter().enumerate() {
            let part = self.op(op::CompositeExtract, t, &[all, k as u32]);
            self.set(i, k, part);
        }
    }
    /// Reads what an earlier subpass has written for this pixel. The coordinate counts from the pixel.
    fn attachment(&mut self, args: &[Val], t: Type) -> u32 {
        let Some((image, tex)) = self.image(args[0]) else {
            return 0;
        };
        let here = self.e.zero(Type::Vector(Scalar::I32, 2));
        let mut words = List::from([image, here]);
        let mut x = Extras::default();
        if let Some(&s) = args.get(1) {
            x.add(image_operands::Sample, &[self.id(s)]);
        }
        x.append_to(&mut words);
        let scalar = self.e.texel_scalar(tex.elem);
        let r = self.op(op::ImageRead, vector(scalar, 4), &words);
        self.texel_as(r, scalar, 4, t)
    }
    /// Whether the module names a format for the image although the source does not.
    pub fn has_format(&mut self, v: Val, t: &Texture) -> bool {
        has_word(self.e.m, t)
            || self.made(v).is_none() && self.handle(v).is_some_and(|h| self.e.has_format(h.global))
    }
    /// Whether the entry points also read from the image that they write.
    fn is_read(&mut self, v: Val) -> bool {
        self.made(v).is_none()
            && self
                .handle(v)
                .is_some_and(|h| self.e.read_images.contains(&h.global))
    }
    fn write_texel(&mut self, i: &Inst, args: &[Val]) {
        let Some((image, tex)) = self.image(args[0]) else {
            return;
        };
        if !self.has_format(args[0], &tex) {
            self.e
                .capability(capability::StorageImageWriteWithoutFormat);
        }
        let at = self.id(args[1]);
        let value = args[tex.place_operands()];
        let from = self.type_of(value);
        let scalar = self.e.texel_scalar(tex.elem);
        let v = self.id(value);
        let v = self.convert(v, from, like(from, scalar));
        // The texel must not have fewer components than the format, which the host may choose.
        let v = self.resize(v, like(from, scalar), 4);
        let mut words = List::from([image, at, v]);
        let mut x = Extras::default();
        if tex.multisample {
            x.add(image_operands::Sample, &[self.id(args[2])]);
        }
        if self.is_read(args[0]) {
            // Metal lets a write overtake an earlier read unless there is a fence between them.
            // SPIRV-Cross puts a fence in front of each read and nowhere else.
            // Drivers of Vulkan drop a read whose result nobody needs.
            let mut read = List::from([image, at]);
            x.append_to(&mut read);
            self.op(op::ImageRead, vector(scalar, 4), &read);
        }
        self.shared_texel(i, &mut x, false);
        x.append_to(&mut words);
        self.stmt(op::ImageWrite, &words);
    }
    fn size(&mut self, args: &[Val], t: Type) -> u32 {
        self.e.capability(capability::ImageQuery);
        let Some((image, tex)) = self.image(args[0]) else {
            return 0;
        };
        let has_levels = !tex.multisample && !tex.is_storage() && tex.shape != TexShape::Buffer;
        if !has_levels {
            return self.op(op::ImageQuerySize, t, &[image]);
        }
        let level = match args.get(1) {
            Some(&l) => self.id(l),
            None => self.e.uint(0),
        };
        self.op(op::ImageQuerySizeLod, t, &[image, level])
    }
    fn level(&mut self, i: &Inst, args: &[Val], t: Type) -> u32 {
        self.e.capability(capability::ImageQuery);
        let Some((image, tex, used)) = self.sampled(args) else {
            return 0;
        };
        // The array index does not matter for the level, and the instruction does not take it.
        let at = self.float32(args[used]);
        let have = self.type_of(args[used]).width().unwrap_or(1);
        let at = self.resize(at, vector(Scalar::F32, have), tex.shape.coords().min(have));
        let both = self.op(op::ImageQueryLod, vector(Scalar::F32, 2), &[image, at]);
        // The first number is limited to the levels that exist, the second is not.
        let one = Type::Scalar(Scalar::F32);
        let r = self.op(op::CompositeExtract, one, &[both, (i.data != 0) as u32]);
        self.convert(r, one, t)
    }
    fn texel_atomic(&mut self, i: &Inst, args: &[Val], t: Type) -> u32 {
        if self.made(args[0]).is_some() {
            // They need the address of a texel, which only a variable has.
            self.e.unsupported(
                "atomic instructions for a texture that a number names or that 'spirv_asm' has made",
            );
            return 0;
        }
        let h = self.handle(args[0]);
        let Some((p, image)) = h.as_ref().and_then(|h| self.binding(h)) else {
            return 0;
        };
        let differs = self.differs(args[0]);
        let at = self.id(args[1]);
        let first = match self.type_of(args[0]) {
            Type::Texture(t) => t.place_operands(),
            _ => 2,
        };
        let sample = match first {
            2 => self.e.uint(0),
            _ => self.id(args[2]),
        };
        let texel = if h.is_some_and(|h| self.e.is_native_heap(h.global)) {
            // The address in the heap has no type, so the instruction says which image is there.
            let ptr = self.e.untyped_pointer(storage_class::Image);
            let words = [image, p, at, sample];
            self.op_as(op::UntypedImageTexelPointerEXT, ptr, &words)
        } else {
            let elem = self.e.ty(t);
            let ptr = self.e.pointer(storage_class::Image, elem);
            self.op_as(op::ImageTexelPointer, ptr, &[p, at, sample])
        };
        if differs {
            self.mark_nonuniform(texel);
        }
        let values = self.ids(&args[first..]);
        let mut i = *i;
        if Atomic::from_bits(i.data) == Atomic::Store {
            // SPIRV-Cross mixes up the arguments of Metal's instruction for a store, but not those for an exchange.
            i.data = i.data & !0xff | Atomic::Exchange as u32;
        }
        self.atomic_op(&i, texel, t, memory_semantics::ImageMemory, &values)
    }
}

/// Whether an image has a format for which SPIR-V has a word.
pub fn has_word(m: &Module<Target>, t: &Texture) -> bool {
    let format = t.stored_format(m.ty(t.elem).width().unwrap_or(1));
    format.is_known() && format.name() != "bgra8"
}

/// The format that an image needs for atomic instructions on texels of the scalar.
pub fn atomic_format(s: Scalar) -> Option<u32> {
    match s {
        Scalar::U32 => Some(image_format::R32ui),
        Scalar::I32 => Some(image_format::R32i),
        Scalar::F32 => Some(image_format::R32f),
        Scalar::U64 => Some(image_format::R64ui),
        Scalar::I64 => Some(image_format::R64i),
        _ => None,
    }
}
