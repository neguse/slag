//! Types and constants.

use super::emit::Emitter;
use super::names::{capability, decoration, dim, fp_encoding, image_format, op, storage_class};
use slag_base::{List, text};
use slag_ir::*;

/// Types inside types deeper than this are refused, because each level needs a stack frame.
const MAX_DEPTH: u32 = 200;

/// A scalar for one component, a vector for more.
pub fn vector(s: Scalar, n: u32) -> Type {
    if n == 1 {
        Type::Scalar(s)
    } else {
        Type::Vector(s, n as u8)
    }
}

/// The type with the same shape and another scalar.
pub fn like(t: Type, scalar: Scalar) -> Type {
    match t {
        Type::Vector(_, n) => Type::Vector(scalar, n),
        Type::Matrix {
            rows, cols, major, ..
        } => Type::Matrix {
            scalar,
            rows,
            cols,
            major,
        },
        Type::CoopVec { len, .. } => Type::CoopVec { scalar, len },
        Type::CoopMat {
            rows,
            cols,
            usage,
            scope,
            ..
        } => Type::CoopMat {
            scalar,
            rows,
            cols,
            usage,
            scope,
        },
        _ => Type::Scalar(scalar),
    }
}

/// Whether a struct is the whole content of a buffer, which decides about its mark.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Content {
    /// It is only a part of something.
    Part,
    /// It gets the mark `Block`.
    Whole,
    /// It gets the mark `BufferBlock`, by which versions before 1.3 tell storage buffers from constant buffers.
    OldStorage,
}

/// A type whose declaration has decorations, so that the words alone do not identify it.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Marked {
    Struct(StructId, Content),
    /// The struct around the content of a buffer that is not a struct itself.
    Wrapper(u32, Content, &'static str),
    /// The element, the length (0 for unknown) and the stride.
    Array(u32, u32, u32),
    /// The same with the id of a length that the host decides.
    LateArray(u32, u32, u32),
    /// A pointer to elements that follow each other in memory.
    Pointer(u32, u32, u32),
    /// The struct around an address that is alone where it lies.
    Cell(u32),
    /// All descriptors of a type in a heap.
    Descriptors(u32),
    /// The text and the values that a program leaves when it ends itself.
    Message(List<u32>),
}

impl Emitter<'_> {
    pub fn type_id(&mut self, t: TypeId) -> u32 {
        self.ty(self.m.ty(t))
    }
    pub fn scalar(&mut self, s: Scalar) -> u32 {
        self.ty(Type::Scalar(s))
    }
    pub fn ty(&mut self, t: Type) -> u32 {
        if let Some(&id) = self.types.get(&t) {
            return id;
        }
        self.depth += 1;
        let id = if self.depth > MAX_DEPTH {
            self.unsupported("types nested this deeply");
            0
        } else {
            self.new_type(t)
        };
        self.depth -= 1;
        self.types.insert(t, id);
        id
    }
    fn new_type(&mut self, t: Type) -> u32 {
        match t {
            Type::Void => self.w.declare(op::TypeVoid, None, &[]),
            Type::Scalar(s) => {
                let bits = s.bits();
                match s {
                    Scalar::Bool => return self.w.declare(op::TypeBool, None, &[]),
                    Scalar::I8 | Scalar::U8 => self.capability(capability::Int8),
                    Scalar::I16 | Scalar::U16 => self.capability(capability::Int16),
                    Scalar::I64 | Scalar::U64 => self.capability(capability::Int64),
                    Scalar::F16 => self.capability(capability::Float16),
                    Scalar::F64 => self.capability(capability::Float64),
                    _ => {}
                }
                let encoding = match s {
                    Scalar::BFloat16 => {
                        self.capability(capability::BFloat16TypeKHR);
                        Some(fp_encoding::BFloat16KHR)
                    }
                    Scalar::E4M3 | Scalar::E5M2 => {
                        self.capability(capability::Float8EXT);
                        Some(match s {
                            Scalar::E4M3 => fp_encoding::Float8E4M3EXT,
                            _ => fp_encoding::Float8E5M2EXT,
                        })
                    }
                    _ => None,
                };
                if let Some(e) = encoding {
                    self.w.declare(op::TypeFloat, None, &[bits, e])
                } else if s.is_float() {
                    self.w.declare(op::TypeFloat, None, &[bits])
                } else {
                    let signed = s.is_signed() as u32;
                    self.w.declare(op::TypeInt, None, &[bits, signed])
                }
            }
            Type::Vector(s, n) => {
                let s = self.scalar(s);
                self.w.declare(op::TypeVector, None, &[s, n as u32])
            }
            Type::CoopVec { scalar, len } => {
                self.capability(capability::CooperativeVectorNV);
                let (scalar, len) = (self.scalar(scalar), self.uint(len));
                self.w.declare(op::TypeVectorIdEXT, None, &[scalar, len])
            }
            Type::CoopMat { .. } | Type::TensorLayout { .. } | Type::TensorView { .. } => {
                self.matrix_or_tensor_type(t)
            }
            Type::Matrix {
                scalar, rows, cols, ..
            } => {
                if !scalar.is_float() || rows < 2 || cols < 2 {
                    return self.internal(text!(
                        "SPIR-V has no matrix type {}{rows}x{cols}",
                        scalar.name()
                    ));
                }
                // What the source calls a row is a column of the SPIR-V type, so that indexing gives the same part.
                let row = self.ty(vector(scalar, cols as u32));
                self.w.declare(op::TypeMatrix, None, &[row, rows as u32])
            }
            Type::Array { elem, len, stride } => {
                let elem = match self.has_cells(t) {
                    true => self.cell(elem),
                    false => self.type_id(elem),
                };
                self.array(elem, len, stride)
            }
            Type::LateArray { elem, len, stride } => {
                let elem = match self.has_cells(t) {
                    true => self.cell(elem),
                    false => self.type_id(elem),
                };
                self.late_array(elem, len, stride)
            }
            Type::RuntimeArray { elem, stride } => {
                let elem = self.type_id(elem);
                self.array(elem, 0, stride)
            }
            Type::Struct(s) => self.struct_type(s, Content::Part),
            Type::Ptr {
                to,
                space: Space::Device,
            } => self.device_pointer(to),
            Type::Sampler { .. } => self.w.declare(op::TypeSampler, None, &[]),
            Type::Texture(t) => self.texture_type(&t, None),
            Type::Outlet { .. } => {
                self.unsupported("a place for vertices as a value");
                0
            }
            Type::Node { .. } => self.internal(text!("SPIR-V has no work graphs")),
            Type::Untyped { .. } => self.internal(text!("a resource without a type")),
            Type::Ptr { .. } => self.internal(text!("a pointer to a variable is used as a value")),
            Type::AccelerationStructure => {
                self.w.declare(op::TypeAccelerationStructureKHR, None, &[])
            }
            Type::RayQuery { .. } => {
                self.capability(capability::RayQueryKHR);
                self.w.declare(op::TypeRayQueryKHR, None, &[])
            }
            Type::HitObject => self.hit_type(),
            Type::StructuredBuffer { .. }
            | Type::ByteBuffer { .. }
            | Type::ConstantBuffer { .. }
            | Type::ParameterBlock { .. } => self.internal(text!(
                "a buffer is used as a value instead of through a global"
            )),
            Type::String => self.internal(text!("text is used as a value")),
        }
    }
    /// An array of `len` elements, or of a number that only the host knows when `len` is 0.
    pub fn array(&mut self, elem: u32, len: u32, stride: u32) -> u32 {
        let declare = |e: &mut Self| {
            if len == 0 {
                return e.w.declare_new(op::TypeRuntimeArray, None, &[elem]);
            }
            let len = e.int(len as i32);
            e.w.declare_new(op::TypeArray, None, &[elem, len])
        };
        self.marked(Marked::Array(elem, len, stride), |e| {
            let id = declare(e);
            if stride != 0 {
                e.w.decorate(id, decoration::ArrayStride, &[stride]);
            }
            id
        })
    }
    /// An array whose length follows from specialization constants.
    pub fn late_array(&mut self, elem: u32, len: ConstId, stride: u32) -> u32 {
        let len = self.constant(len);
        self.marked(Marked::LateArray(elem, len, stride), |e| {
            let id = e.w.declare_new(op::TypeArray, None, &[elem, len]);
            if stride != 0 {
                e.w.decorate(id, decoration::ArrayStride, &[stride]);
            }
            id
        })
    }
    pub fn marked(&mut self, key: Marked, make: impl FnOnce(&mut Self) -> u32) -> u32 {
        if let Some(&id) = self.marked.get(&key) {
            return id;
        }
        let id = make(self);
        self.marked.insert(key, id);
        id
    }
    pub fn struct_type(&mut self, s: StructId, block: Content) -> u32 {
        let id = self.marked(Marked::Struct(s, block), |e| {
            let def = &e.m.structs[s];
            e.open_structs.push(s);
            let fields: List<u32> = def.fields.iter().map(|f| e.type_id(f.ty)).collect();
            e.open_structs.pop();
            let id = e.w.declare_new(op::TypeStruct, None, &fields);
            let name = text!("{}{}", e.names.get(def.name), def.suffix());
            e.w.name_struct(id, &name);
            for (i, f) in def.fields.iter().enumerate() {
                e.w.name_member(id, i as u32, e.names.get(f.name));
                if let Some(o) = f.offset {
                    e.w.decorate_member(id, i as u32, decoration::Offset, &[o]);
                }
                // Only a block can say something about the memory of its members.
                if block != Content::Part {
                    for d in e.memory_words(f.coherent, f.memory_words) {
                        e.w.decorate_member(id, i as u32, d, &[]);
                    }
                }
            }
            e.mark_block(id, block);
            id
        });
        if self.open_structs.is_empty() {
            self.finish_pointers();
        }
        id
    }
    fn mark_block(&mut self, id: u32, block: Content) {
        match block {
            Content::Part => {}
            Content::Whole => self.w.decorate(id, decoration::Block, &[]),
            Content::OldStorage => self.w.decorate(id, decoration::BufferBlock, &[]),
        }
    }
    /// The struct that a buffer needs around content of the type with the id `content`.
    pub fn wrapper(&mut self, content: u32, block: Content, name: &'static str) -> u32 {
        self.marked(Marked::Wrapper(content, block, name), |e| {
            let id = e.w.declare_new(op::TypeStruct, None, &[content]);
            e.w.name(id, name);
            e.w.name_member(id, 0, "__member0");
            e.w.decorate_member(id, 0, decoration::Offset, &[0]);
            e.mark_block(id, block);
            id
        })
    }
    pub fn pointer(&mut self, class: u32, to: u32) -> u32 {
        self.w.declare(op::TypePointer, None, &[class, to])
    }
    /// The type of addresses in the memory of the device. The same address type always has the same id, because its values meet in calls and jumps.
    pub fn device_pointer(&mut self, to: TypeId) -> u32 {
        self.capability(capability::PhysicalStorageBufferAddresses);
        let class = storage_class::PhysicalStorageBuffer;
        // Layout gives what a pointer points to the rules of the language, where a `float3` takes 12 bytes.
        let stride = self.stride(to, Rules::Scalar);
        // Drivers need something with a size to step over, and nothing can be read through such a pointer anyway.
        if self.m.ty(to) == Type::Void {
            let words = self.ty(Type::Scalar(Scalar::U32));
            return self.stepping_pointer(class, words, 4);
        }
        // A struct that contains a pointer to itself has to be declared after the pointer.
        let is_struct = matches!(self.m.ty(to), Type::Struct(_));
        if self.open_structs.is_empty() || !is_struct {
            let to = self.type_id(to);
            return self.stepping_pointer(class, to, stride);
        }
        let id = self.w.id();
        self.w.put(
            |s| &mut s.declarations,
            op::TypeForwardPointer,
            &[id, class],
        );
        self.waiting.push((id, to, stride));
        id
    }
    /// Whether the elements of an array are addresses, each of which lies in a struct of its own.
    ///
    /// SPIRV-Cross forgets the length of an array when its elements lead to numbers or vectors.
    /// The elements in buffers, which have a stride, get their structs before the code comes here.
    pub fn has_cells(&self, t: Type) -> bool {
        match t {
            Type::Array {
                elem, stride: 0, ..
            }
            | Type::LateArray {
                elem, stride: 0, ..
            } => self.is_address(elem),
            _ => false,
        }
    }
    /// Whether a type is the one of an address in the memory of the device.
    pub fn is_address(&self, t: TypeId) -> bool {
        matches!(self.m.ty(t), Type::Ptr { space, .. } if space == Space::Device)
    }
    /// Whether such an array is somewhere in the type, or in what it points to in the memory of a program.
    pub fn holds_cells(&self, t: Type) -> bool {
        let types = &self.m.types;
        let held = match t {
            Type::Ptr { to, space } if space != Space::Device => Some(to),
            _ => types.find(&t),
        };
        held.is_some_and(|t| contains(types, &self.m.structs, t, |t| self.has_cells(t)))
    }
    /// The struct around an address.
    pub fn cell(&mut self, address: TypeId) -> u32 {
        let address = self.type_id(address);
        self.marked(Marked::Cell(address), |e| {
            let id = e.w.declare_new(op::TypeStruct, None, &[address]);
            e.w.name_struct(id, "Pointer");
            e.w.name_member(id, 0, "data");
            id
        })
    }
    /// A pointer that says how far the next element is, so that an instruction can move it by whole elements.
    pub fn stepping_pointer(&mut self, class: u32, to: u32, stride: u32) -> u32 {
        self.marked(Marked::Pointer(class, to, stride), |e| {
            let id = e.w.declare_new(op::TypePointer, None, &[class, to]);
            e.w.decorate(id, decoration::ArrayStride, &[stride]);
            id
        })
    }
    fn finish_pointers(&mut self) {
        while let Some((id, to, stride)) = self.waiting.pop() {
            let class = storage_class::PhysicalStorageBuffer;
            let to = self.type_id(to);
            self.w.declare_as(id, op::TypePointer, None, &[class, to]);
            self.w.decorate(id, decoration::ArrayStride, &[stride]);
            self.marked.insert(Marked::Pointer(class, to, stride), id);
        }
    }
    /// The size and the alignment of a type that describes memory.
    fn size_align(&self, t: TypeId, rules: Rules) -> (u32, u32) {
        let base = |s: Scalar| (s.bits() / 8).max(1);
        match self.m.ty(t) {
            Type::Vector(s, n) => {
                let size = base(s) * n as u32;
                // Only the rules of GLSL and those made from them round the alignment of a vector up to its size.
                let padded = matches!(
                    rules,
                    Rules::Target | Rules::Std140 | Rules::Std430 | Rules::Metal | Rules::Wgsl
                );
                let parts = if n == 3 { 4 } else { n as u32 };
                (size, if padded { base(s) * parts } else { base(s) })
            }
            Type::Struct(s) => self.m.structs[s]
                .memory
                .map_or((0, 1), |m| (m.size, m.align)),
            Type::Array { elem, len, stride } => {
                (stride.saturating_mul(len), self.size_align(elem, rules).1)
            }
            Type::Ptr { .. } => (8, 8),
            t => t.scalar().map_or((4, 4), |s| (base(s), base(s))),
        }
    }
    /// The distance between elements of the type that follow each other in a buffer.
    pub fn stride(&self, t: TypeId, rules: Rules) -> u32 {
        let (size, align) = self.size_align(t, rules);
        let align = if rules == Rules::Std140 {
            align.max(16)
        } else {
            align.max(1)
        };
        size.max(1).div_ceil(align).saturating_mul(align)
    }
    /// What an address of the type is certain to be a multiple of.
    pub fn scalar_align(&self, t: TypeId) -> u32 {
        match self.m.ty(t) {
            Type::Struct(s) => self.m.structs[s].memory.map_or(1, |m| m.align),
            Type::Array { elem, .. }
            | Type::LateArray { elem, .. }
            | Type::RuntimeArray { elem, .. } => self.scalar_align(elem),
            Type::Ptr { .. } => 8,
            t => t.scalar().map_or(4, |s| (s.bits() / 8).max(1)),
        }
    }

    // Images.

    /// The scalar that texels of the type have in SPIR-V, which knows only 32-bit numbers and 64-bit integers there.
    pub fn texel_scalar(&mut self, elem: TypeId) -> Scalar {
        match self.m.ty(elem).scalar() {
            Some(Scalar::F16 | Scalar::F32) => Scalar::F32,
            Some(Scalar::I8 | Scalar::I16 | Scalar::I32) => Scalar::I32,
            Some(Scalar::U8 | Scalar::U16 | Scalar::U32) => Scalar::U32,
            Some(s @ (Scalar::I64 | Scalar::U64)) => {
                self.capability(capability::Int64ImageEXT);
                s
            }
            _ => {
                self.unsupported("textures of this type in SPIR-V");
                Scalar::F32
            }
        }
    }
    /// The type of an image. `format` replaces an unknown one.
    pub fn image_type(&mut self, t: &Texture, format: Option<u32>) -> u32 {
        let storage = t.is_storage();
        let elem = self.texel_scalar(t.elem);
        let elem = self.scalar(elem);
        let (dimension, needs) = match (t.shape, storage) {
            (TexShape::D1, false) => (dim::_1D, Some(capability::Sampled1D)),
            (TexShape::D1, true) => (dim::_1D, Some(capability::Image1D)),
            (TexShape::D2, _) => (dim::_2D, None),
            (TexShape::D3, _) => (dim::_3D, None),
            (TexShape::Cube, false) => (dim::Cube, t.array.then_some(capability::SampledCubeArray)),
            (TexShape::Cube, true) => (dim::Cube, t.array.then_some(capability::ImageCubeArray)),
            (TexShape::Buffer, false) => (dim::Buffer, Some(capability::SampledBuffer)),
            (TexShape::Buffer, true) => (dim::Buffer, Some(capability::ImageBuffer)),
            (TexShape::Subpass, _) => (dim::SubpassData, Some(capability::InputAttachment)),
        };
        if let Some(c) = needs {
            self.capability(c);
        }
        if t.multisample && storage {
            self.capability(capability::StorageImageMultisample);
            if t.array {
                self.capability(capability::ImageMSArray);
            }
        }
        let components = self.m.ty(t.elem).width().unwrap_or(1);
        let format = match (storage, t.stored_format(components)) {
            (false, _) => image_format::Unknown,
            (true, f) if f.is_known() => self.format(f),
            (true, _) => format.unwrap_or(image_format::Unknown),
        };
        // 2 says that nothing is known about comparisons, because a plain texture may be compared as well.
        let depth = if t.depth { 1 } else { 2 };
        let subpass = t.shape == TexShape::Subpass;
        let sampled = if storage || subpass { 2 } else { 1 };
        let words = [
            elem,
            dimension,
            depth,
            t.array as u32,
            t.multisample as u32,
            sampled,
            format,
        ];
        self.w.declare(op::TypeImage, None, &words)
    }
    /// The type of what is bound for a texture.
    pub fn texture_type(&mut self, t: &Texture, format: Option<u32>) -> u32 {
        let image = self.image_type(t, format);
        if t.combined {
            self.w.declare(op::TypeSampledImage, None, &[image])
        } else {
            image
        }
    }
    // The names are those of the specification.
    #[allow(non_upper_case_globals)]
    fn format(&mut self, f: Format) -> u32 {
        use image_format::*;
        let n = match f.name() {
            "rgba32f" => Rgba32f,
            "rgba16f" => Rgba16f,
            "rg32f" => Rg32f,
            "rg16f" => Rg16f,
            "r11f_g11f_b10f" => R11fG11fB10f,
            "r32f" => R32f,
            "r16f" => R16f,
            "rgba16" => Rgba16,
            "rgb10_a2" => Rgb10A2,
            "rgba8" => Rgba8,
            "rg16" => Rg16,
            "rg8" => Rg8,
            "r16" => R16,
            "r8" => R8,
            "rgba16_snorm" => Rgba16Snorm,
            "rgba8_snorm" => Rgba8Snorm,
            "rg16_snorm" => Rg16Snorm,
            "rg8_snorm" => Rg8Snorm,
            "r16_snorm" => R16Snorm,
            "r8_snorm" => R8Snorm,
            "rgba32i" => Rgba32i,
            "rgba16i" => Rgba16i,
            "rgba8i" => Rgba8i,
            "rg32i" => Rg32i,
            "rg16i" => Rg16i,
            "rg8i" => Rg8i,
            "r32i" => R32i,
            "r16i" => R16i,
            "r8i" => R8i,
            "rgba32ui" => Rgba32ui,
            "rgba16ui" => Rgba16ui,
            "rgb10_a2ui" => Rgb10a2ui,
            "rgba8ui" => Rgba8ui,
            "rg32ui" => Rg32ui,
            "rg16ui" => Rg16ui,
            "rg8ui" => Rg8ui,
            "r32ui" => R32ui,
            "r16ui" => R16ui,
            "r8ui" => R8ui,
            "r64ui" => R64ui,
            "r64i" => R64i,
            _ => Unknown,
        };
        let basic = matches!(
            n,
            Rgba32f
                | Rgba16f
                | R32f
                | Rgba8
                | Rgba8Snorm
                | Rgba32i
                | Rgba16i
                | Rgba8i
                | R32i
                | Rgba32ui
                | Rgba16ui
                | Rgba8ui
                | R32ui
                | Unknown
        );
        match n {
            R64ui | R64i => self.capability(capability::Int64ImageEXT),
            _ if !basic => self.capability(capability::StorageImageExtendedFormats),
            _ => {}
        }
        n
    }

    // Constants.

    pub fn int(&mut self, n: i32) -> u32 {
        self.number(Scalar::I32, n as i64 as u64)
    }
    pub fn uint(&mut self, n: u32) -> u32 {
        self.number(Scalar::U32, n as u64)
    }
    /// A scalar constant with the bits that [`Const::Scalar`] would have.
    pub fn number(&mut self, s: Scalar, bits: u64) -> u32 {
        let ty = Some(self.scalar(s));
        match s {
            Scalar::Bool if bits != 0 => self.w.declare(op::ConstantTrue, ty, &[]),
            Scalar::Bool => self.w.declare(op::ConstantFalse, ty, &[]),
            _ if s.bits() == 64 => {
                let words = [bits as u32, (bits >> 32) as u32];
                self.w.declare(op::Constant, ty, &words)
            }
            // Small signed numbers fill their word with the sign, which `wrap` has already done.
            _ => self.w.declare(op::Constant, ty, &[s.wrap(bits) as u32]),
        }
    }
    /// A float constant of any width.
    pub fn float(&mut self, s: Scalar, x: f64) -> u32 {
        self.number(s, s.float_bits(x))
    }
    /// A scalar or a vector with the same number in every component.
    pub fn repeat(&mut self, t: Type, bits: u64) -> u32 {
        let one = self.number(t.scalar().unwrap_or(Scalar::U32), bits);
        match t {
            Type::Vector(_, n) => {
                let ty = Some(self.ty(t));
                let parts = [one; 4];
                self.w
                    .declare(op::ConstantComposite, ty, &parts[..n as usize])
            }
            Type::CoopVec { len, .. } => {
                let ty = Some(self.ty(t));
                let mut parts = List::new();
                parts.resize(len as usize, one);
                self.w.declare(op::ConstantComposite, ty, &parts)
            }
            // One number stands for all.
            Type::CoopMat { .. } => {
                let ty = Some(self.ty(t));
                self.w.declare(op::ConstantComposite, ty, &[one])
            }
            _ => one,
        }
    }
    pub fn undefined(&mut self, t: Type) -> u32 {
        let ty = Some(self.ty(t));
        self.w.declare(op::Undef, ty, &[])
    }
    pub fn constant(&mut self, c: ConstId) -> u32 {
        if let Some(&id) = self.constants.get(&c) {
            return id;
        }
        self.depth += 1;
        let id = if self.depth > MAX_DEPTH {
            self.unsupported("constants nested this deeply");
            0
        } else {
            self.new_constant(c)
        };
        self.depth -= 1;
        self.constants.insert(c, id);
        id
    }
    pub fn zero(&mut self, t: Type) -> u32 {
        if let Type::Scalar(s) = t {
            return self.number(s, 0);
        }
        let ty = Some(self.ty(t));
        self.w.declare(op::ConstantNull, ty, &[])
    }
    /// Whether a value of a type has an address in the memory of the device in it.
    pub fn has_address(&self, t: TypeId) -> bool {
        contains(
            &self.m.types,
            &self.m.structs,
            t,
            |t| matches!(t, Type::Ptr { space, .. } if space == Space::Device),
        )
    }
    fn new_constant(&mut self, c: ConstId) -> u32 {
        let m = self.m;
        match m.consts.get(c) {
            Const::Scalar(s, bits) => self.number(*s, *bits),
            Const::Zero(t) => self.zero(m.ty(*t)),
            Const::Undef(t) => self.undefined(m.ty(*t)),
            Const::Composite(_, items) if self.is_too_long(items.len() as u32) => 0,
            Const::Composite(t, items) => {
                let ty = Some(self.type_id(*t));
                let items: List<u32> = items.iter().map(|&i| self.constant(i)).collect();
                self.w.declare(op::ConstantComposite, ty, &items)
            }
            Const::Calc { op, ty, args } => self.calculated(*op, m.ty(*ty), args),
            Const::Global(_) | Const::String(_) => {
                self.internal(text!("an address or a text is used as a value"))
            }
        }
    }
}
