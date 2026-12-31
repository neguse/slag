//! Types and constants after generics have been expanded.
//!
//! There are no type parameters, no enums, no optionals and no tuples here: expansion turns them into scalars and structs.
//! Vectors have 2 to 4 components, because a one-component vector becomes a scalar.

use crate::coop::{MatrixUse, TENSOR_DIMS, TensorClamp};
use crate::native::Header;
use crate::nodes::NodeKind;
use crate::note::NoteId;
use crate::op::{Op, Scope};
use crate::setup::Outlet;
use slag_base::float::{BFLOAT16, E4M3, E5M2, F16};
use slag_base::{Id, List, Loc, Name, Set, Shared, Span, Table, bytes_in, id, text};

id!(
    /// A type of one module. Equal types have equal ids.
    TypeId,
    /// A constant of one module. Equal constants have equal ids.
    ConstId,
    StructId,
    GlobalId,
    /// A declaration of the program.
    /// Nothing but whether two of them are the same means anything.
    DeclId
);

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Scalar {
    Bool,
    I8,
    I16,
    I32,
    I64,
    U8,
    U16,
    U32,
    U64,
    F16,
    F32,
    F64,
    /// Floats that nothing calculates with. They are only stored and converted.
    E4M3,
    E5M2,
    BFloat16,
}

impl Scalar {
    /// The types that the language calculates with.
    pub const ALL: [Scalar; 12] = [
        Scalar::Bool,
        Scalar::I8,
        Scalar::I16,
        Scalar::I32,
        Scalar::I64,
        Scalar::U8,
        Scalar::U16,
        Scalar::U32,
        Scalar::U64,
        Scalar::F16,
        Scalar::F32,
        Scalar::F64,
    ];
    pub const STORED: [Scalar; 3] = [Scalar::E4M3, Scalar::E5M2, Scalar::BFloat16];
    pub fn name(self) -> &'static str {
        match self {
            Scalar::Bool => "bool",
            Scalar::I8 => "int8_t",
            Scalar::I16 => "int16_t",
            Scalar::I32 => "int",
            Scalar::I64 => "int64_t",
            Scalar::U8 => "uint8_t",
            Scalar::U16 => "uint16_t",
            Scalar::U32 => "uint",
            Scalar::U64 => "uint64_t",
            Scalar::F16 => "half",
            Scalar::F32 => "float",
            Scalar::F64 => "double",
            Scalar::E4M3 => "FloatE4M3",
            Scalar::E5M2 => "FloatE5M2",
            Scalar::BFloat16 => "BFloat16",
        }
    }
    /// Width of a value. A `bool` has no width of its own; in memory it takes the space its layout gives it.
    pub fn bits(self) -> u32 {
        match self {
            Scalar::Bool => 1,
            Scalar::I8 | Scalar::U8 | Scalar::E4M3 | Scalar::E5M2 => 8,
            Scalar::I16 | Scalar::U16 | Scalar::F16 | Scalar::BFloat16 => 16,
            Scalar::I32 | Scalar::U32 | Scalar::F32 => 32,
            Scalar::I64 | Scalar::U64 | Scalar::F64 => 64,
        }
    }
    pub fn is_float(self) -> bool {
        matches!(self, Scalar::F16 | Scalar::F32 | Scalar::F64) || self.is_only_stored()
    }
    /// Whether nothing calculates with the type.
    pub fn is_only_stored(self) -> bool {
        Scalar::STORED.contains(&self)
    }
    /// The number that the bits of a float stand for, which is exact.
    pub fn float_value(self, bits: u64) -> f64 {
        match self {
            Scalar::F16 => F16.value_of(bits as u32),
            Scalar::E4M3 => E4M3.value_of(bits as u32),
            Scalar::E5M2 => E5M2.value_of(bits as u32),
            Scalar::BFloat16 => BFLOAT16.value_of(bits as u32),
            Scalar::F64 => f64::from_bits(bits),
            _ => f32::from_bits(bits as u32) as f64,
        }
    }
    /// The bits of the nearest number in a float type.
    pub fn float_bits(self, x: f64) -> u64 {
        match self {
            Scalar::F16 => F16.bits_of(x) as u64,
            Scalar::E4M3 => E4M3.bits_of(x) as u64,
            Scalar::E5M2 => E5M2.bits_of(x) as u64,
            Scalar::BFloat16 => BFLOAT16.bits_of(x) as u64,
            Scalar::F64 => x.to_bits(),
            _ => (x as f32).to_bits() as u64,
        }
    }
    pub fn is_signed(self) -> bool {
        matches!(self, Scalar::I8 | Scalar::I16 | Scalar::I32 | Scalar::I64)
    }
    pub fn is_unsigned(self) -> bool {
        matches!(self, Scalar::U8 | Scalar::U16 | Scalar::U32 | Scalar::U64)
    }
    pub fn is_int(self) -> bool {
        self.is_signed() || self.is_unsigned()
    }
    /// The unsigned integer of the same width.
    pub fn unsigned(self) -> Scalar {
        match self.bits() {
            8 => Scalar::U8,
            16 => Scalar::U16,
            64 => Scalar::U64,
            _ => Scalar::U32,
        }
    }
    /// The signed integer of the same width.
    pub fn signed(self) -> Scalar {
        match self.bits() {
            8 => Scalar::I8,
            16 => Scalar::I16,
            64 => Scalar::I64,
            _ => Scalar::I32,
        }
    }
    /// Cuts or sign-extends the bits of an integer so that each value has one representation in a constant.
    pub fn wrap(self, bits: u64) -> u64 {
        match self {
            Scalar::Bool => (bits != 0) as u64,
            Scalar::I8 => bits as i8 as i64 as u64,
            Scalar::I16 => bits as i16 as i64 as u64,
            Scalar::I32 => bits as i32 as i64 as u64,
            Scalar::U8 | Scalar::E4M3 | Scalar::E5M2 => bits as u8 as u64,
            Scalar::U16 | Scalar::F16 | Scalar::BFloat16 => bits as u16 as u64,
            Scalar::U32 | Scalar::F32 => bits as u32 as u64,
            Scalar::I64 | Scalar::U64 | Scalar::F64 => bits,
        }
    }
}

/// How the elements of a matrix follow each other in memory.
///
/// Values do not have an order. It matters only where the matrix is stored in memory that the host sees.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Major {
    /// The elements of a row are neighbours.
    Row,
    /// The elements of a column are neighbours.
    Column,
}

/// The memory a pointer points into.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Space {
    /// A variable of one function call.
    Local,
    /// A `static` variable, one per thread.
    Private,
    /// `groupshared` memory, one per thread group.
    Shared,
    /// Constant data that the host provides.
    Uniform,
    /// The elements of structured and raw buffers.
    Storage,
    /// Constant data that is part of the command, not of a buffer.
    Push,
    /// Values that a stage receives. Only target IR has these.
    Input,
    /// Values that a stage produces. Only target IR has these.
    Output,
    /// The place where a texture, sampler or buffer itself is bound, as opposed to its contents.
    Handle,
    /// Memory behind a 64-bit address, reached through `Ptr<T>`.
    Device,
    /// What an amplification shader gives to all mesh shaders that it starts. Only target IR has it.
    Payload,
    /// What a shader gives to those that a ray runs, and gets back from them. Only target IR has this and the following.
    RayPayload,
    /// The same memory as the shaders see it that the ray runs.
    RayPayloadIn,
    /// What a shader exchanges with a callable shader.
    CallableData,
    CallableDataIn,
    /// What an intersection shader says about a hit, or a triangle.
    HitAttribute,
    /// The same for a hit that a program keeps.
    HitObjectAttribute,
    /// The records that nodes of a work graph send to each other.
    Record,
    /// The memory of [`Space::Device`] for a pointer whose type names the rules by which things lie there. Target IR has the offsets instead.
    DeviceScalar,
    DeviceStd140,
    DeviceStd430,
    DeviceC,
}

// An instruction would mean another space than it says if the list had another order.
const _: () = {
    let mut k = 0;
    while k < Space::ALL.len() {
        assert!(Space::ALL[k] as usize == k);
        k += 1;
    }
};

impl Space {
    /// Whether an entry point gets its payload or data there. It belongs to the interface even if the shader ignores it.
    pub fn is_received(self) -> bool {
        matches!(self, Space::RayPayloadIn | Space::CallableDataIn)
    }
    /// Whether this is memory behind a 64-bit address, by whatever rules things lie there.
    pub fn is_device(self) -> bool {
        self == Space::Device || self.rules() != Rules::Target
    }
    /// The rules that a pointer names for what it points to.
    pub fn rules(self) -> Rules {
        match self {
            Space::DeviceScalar => Rules::Scalar,
            Space::DeviceStd140 => Rules::Std140,
            Space::DeviceStd430 => Rules::Std430,
            Space::DeviceC => Rules::C,
            _ => Rules::Target,
        }
    }
    /// The memory behind an address where things lie by these rules, if a pointer can name them.
    pub fn device(rules: Rules) -> Option<Space> {
        let all = Space::ALL.into_iter();
        let mut all = all.filter(|s| s.is_device());
        all.find(|s| s.rules() == rules)
    }
    /// In the order of the declaration, because [`Space::from_bits`] finds a space by its number.
    pub const ALL: [Space; 22] = [
        Space::Local,
        Space::Private,
        Space::Shared,
        Space::Uniform,
        Space::Storage,
        Space::Push,
        Space::Input,
        Space::Output,
        Space::Handle,
        Space::Device,
        Space::Payload,
        Space::RayPayload,
        Space::RayPayloadIn,
        Space::CallableData,
        Space::CallableDataIn,
        Space::HitAttribute,
        Space::HitObjectAttribute,
        Space::Record,
        Space::DeviceScalar,
        Space::DeviceStd140,
        Space::DeviceStd430,
        Space::DeviceC,
    ];
    pub fn from_name(s: &str) -> Option<Space> {
        Space::ALL.into_iter().find(|v| v.name() == s)
    }
    /// The space with this number, as an instruction has it in its `data`.
    pub fn from_bits(b: u32) -> Space {
        Space::ALL[(b as usize).min(Space::ALL.len() - 1)]
    }
    pub fn name(self) -> &'static str {
        match self {
            Space::Local => "local",
            Space::Private => "private",
            Space::Shared => "shared",
            Space::Uniform => "uniform",
            Space::Storage => "storage",
            Space::Push => "push",
            Space::Input => "input",
            Space::Output => "output",
            Space::Handle => "handle",
            Space::Device => "device",
            Space::DeviceScalar => "device_scalar",
            Space::DeviceStd140 => "device_std140",
            Space::DeviceStd430 => "device_std430",
            Space::DeviceC => "device_c",
            Space::Payload => "payload",
            Space::RayPayload => "ray_payload",
            Space::RayPayloadIn => "ray_payload_in",
            Space::CallableData => "callable_data",
            Space::CallableDataIn => "callable_data_in",
            Space::HitAttribute => "hit_attribute",
            Space::HitObjectAttribute => "hit_object_attribute",
            Space::Record => "record",
        }
    }
}

/// The rules that turn a type into offsets.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default)]
pub enum Rules {
    /// The rules that the target uses when the source does not name any.
    #[default]
    Target,
    /// Every element is aligned to its own size and nothing more.
    Scalar,
    Std140,
    Std430,
    /// The rules of a Direct3D constant buffer: a value does not cross a 16-byte boundary.
    D3dConstant,
    /// The rules of a Direct3D structured buffer.
    D3dStructured,
    Metal,
    Wgsl,
    /// The rules of a C compiler for a 64-bit machine. The interpreter uses them.
    C,
}

impl Rules {
    pub const ALL: [Rules; 9] = [
        Rules::Target,
        Rules::Scalar,
        Rules::Std140,
        Rules::Std430,
        Rules::D3dConstant,
        Rules::D3dStructured,
        Rules::Metal,
        Rules::Wgsl,
        Rules::C,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Rules::Target => "target",
            Rules::Scalar => "scalar",
            Rules::Std140 => "std140",
            Rules::Std430 => "std430",
            Rules::D3dConstant => "d3dcb",
            Rules::D3dStructured => "d3dsb",
            Rules::Metal => "metal",
            Rules::Wgsl => "wgsl",
            Rules::C => "c",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Access {
    Read,
    ReadWrite,
    Write,
    /// Read and write in the order of the primitives.
    Ordered,
    Append,
    Consume,
    /// A texture that notes the most detailed level that each region of another one needed.
    MinMip,
    /// A texture that notes which regions of which levels of another one were used.
    MipRegion,
}

impl Access {
    pub const ALL: [Access; 8] = [
        Access::Read,
        Access::ReadWrite,
        Access::Write,
        Access::Ordered,
        Access::Append,
        Access::Consume,
        Access::MinMip,
        Access::MipRegion,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Access::Read => "ro",
            Access::ReadWrite => "rw",
            Access::Write => "wo",
            Access::Ordered => "ordered",
            Access::Append => "append",
            Access::Consume => "consume",
            Access::MinMip => "min_mip",
            Access::MipRegion => "mip_region",
        }
    }
    /// Whether the texture notes how another one is sampled.
    pub fn is_feedback(self) -> bool {
        matches!(self, Access::MinMip | Access::MipRegion)
    }
    pub fn writes(self) -> bool {
        self != Access::Read
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum TexShape {
    D1,
    D2,
    D3,
    Cube,
    /// A typed buffer, which has no filtering and no mip levels.
    Buffer,
    /// What an earlier subpass has written for this pixel. Only `subpass_load` reads it, and it has no coordinate.
    Subpass,
}

impl TexShape {
    pub const ALL: [TexShape; 6] = [
        TexShape::D1,
        TexShape::D2,
        TexShape::D3,
        TexShape::Cube,
        TexShape::Buffer,
        TexShape::Subpass,
    ];
    pub fn name(self) -> &'static str {
        match self {
            TexShape::D1 => "1d",
            TexShape::D2 => "2d",
            TexShape::D3 => "3d",
            TexShape::Cube => "cube",
            TexShape::Buffer => "buffer",
            TexShape::Subpass => "subpass",
        }
    }
    /// Components of a sampling coordinate, without the array index.
    pub fn coords(self) -> u32 {
        match self {
            TexShape::D1 | TexShape::Buffer => 1,
            TexShape::D2 | TexShape::Subpass => 2,
            TexShape::D3 | TexShape::Cube => 3,
        }
    }
    /// Components of a size or an integer texel coordinate, without the array index.
    pub fn texel_coords(self) -> u32 {
        if self == TexShape::Cube {
            2
        } else {
            self.coords()
        }
    }
}

/// The storage format of an image that the shader writes to.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct Format(pub u8);

/// Format names, in the order of the numbers of [`Format`]. These are the names the source language uses.
const FORMATS: [&str; 43] = [
    "unknown",
    "rgba32f",
    "rgba16f",
    "rg32f",
    "rg16f",
    "r11f_g11f_b10f",
    "r32f",
    "r16f",
    "rgba16",
    "rgb10_a2",
    "rgba8",
    "rg16",
    "rg8",
    "r16",
    "r8",
    "rgba16_snorm",
    "rgba8_snorm",
    "rg16_snorm",
    "rg8_snorm",
    "r16_snorm",
    "r8_snorm",
    "rgba32i",
    "rgba16i",
    "rgba8i",
    "rg32i",
    "rg16i",
    "rg8i",
    "r32i",
    "r16i",
    "r8i",
    "rgba32ui",
    "rgba16ui",
    "rgb10_a2ui",
    "rgba8ui",
    "rg32ui",
    "rg16ui",
    "rg8ui",
    "r32ui",
    "r16ui",
    "r8ui",
    "r64ui",
    "r64i",
    "bgra8",
];

impl Format {
    /// Nothing says which format it is.
    pub const UNKNOWN: Format = Format(0);
    /// The source or the host says that no code may name a format. In the source it is called "unknown".
    pub const OPEN: Format = Format(u8::MAX);
    /// Whether it is a format, and not one of the reasons for having none.
    pub fn is_known(self) -> bool {
        self != Format::UNKNOWN && self != Format::OPEN
    }
    /// The only format whose texels are just these numbers, if there is one.
    ///
    /// Many formats give a shader 32-bit floating-point numbers, so nothing is certain about those.
    pub fn only_for(scalar: Scalar, components: u32) -> Format {
        let channels = match components {
            1 => "r",
            2 => "rg",
            4 => "rgba",
            _ => return Format::UNKNOWN,
        };
        let numbers = match scalar {
            Scalar::I8 => "8i",
            Scalar::I16 => "16i",
            Scalar::I32 => "32i",
            Scalar::I64 => "64i",
            Scalar::U8 => "8ui",
            Scalar::U16 => "16ui",
            Scalar::U32 => "32ui",
            Scalar::U64 => "64ui",
            Scalar::F16 => "16f",
            _ => return Format::UNKNOWN,
        };
        Format::from_name(&text!("{channels}{numbers}")).unwrap_or(Format::UNKNOWN)
    }
    pub fn name(self) -> &'static str {
        FORMATS.get(self.0 as usize).copied().unwrap_or("unknown")
    }
    pub fn from_name(name: &str) -> Option<Format> {
        // The compiler of Direct3D leaves the bars out, and so do shaders that were written for it.
        let is = |f: &str| match f {
            "r11f_g11f_b10f" => name == f || name == "r11g11b10f",
            _ => name == f || f.chars().filter(|c| *c != '_').eq(name.chars()),
        };
        Some(match FORMATS.iter().position(|f| is(f))? {
            0 => Format::OPEN,
            i => Format(i as u8),
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Texture {
    pub shape: TexShape,
    pub array: bool,
    pub multisample: bool,
    /// How many samples the source gives a multisampled texture. Zero when it does not say, or when the target has no word for it.
    pub samples: u8,
    /// Compared against a reference value when sampled.
    pub depth: bool,
    /// Carries its own sampler.
    pub combined: bool,
    pub access: Access,
    /// What a read gives: a scalar or a vector.
    pub elem: TypeId,
    pub format: Format,
    pub norm: Option<Norm>,
}

/// How a texture stores numbers from 0 to 1 or from -1 to 1: as integers that are fractions of the largest one.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Norm {
    Unorm,
    Snorm,
}

impl Norm {
    pub const ALL: [Norm; 2] = [Norm::Unorm, Norm::Snorm];
    pub fn name(self) -> &'static str {
        match self {
            Norm::Unorm => "unorm",
            Norm::Snorm => "snorm",
        }
    }
}

impl Texture {
    /// The format of a storage image whose texels have so many components, if its type or its declaration says one.
    ///
    /// Without another one, a normalized type stands for components of 8 bits.
    pub fn stored_format(&self, components: u32) -> Format {
        let k = (components.clamp(1, 3) - 1) as usize;
        let name = match self.norm {
            Some(Norm::Unorm) => ["r8", "rg8", "rgba8"][k],
            Some(Norm::Snorm) => ["r8_snorm", "rg8_snorm", "rgba8_snorm"][k],
            None => return self.format,
        };
        if self.format.is_known() {
            return self.format;
        }
        Format::from_name(name).unwrap_or(Format::UNKNOWN)
    }
    pub fn is_storage(&self) -> bool {
        self.access.writes()
    }
    /// How many operands name a texel of a storage texture: the texture, the coordinate, and the sample of a multisampled one.
    pub fn place_operands(&self) -> usize {
        2 + self.multisample as usize
    }
    /// Components of a sampling coordinate, with the array index.
    pub fn coords(&self) -> u32 {
        self.shape.coords() + self.array as u32
    }
    /// Components of a size, with the length of the array.
    pub fn texel_coords(&self) -> u32 {
        self.shape.texel_coords() + self.array as u32
    }
    /// Whether the place of one texel can have this many components, with the array index. In a cube the third one is the side.
    /// In a storage texture, the third one can also count the sides of all cubes of an array.
    pub fn is_place(&self, n: u32) -> bool {
        let is_cube = self.shape == TexShape::Cube;
        n == self.texel_coords() + is_cube as u32
            || is_cube && self.array && self.is_storage() && n == 3
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Type {
    Void,
    Scalar(Scalar),
    /// 2 to 4 components.
    Vector(Scalar, u8),
    /// `rows` rows of `cols` components, both 1 to 4. Indexing gives a row, as in the source language.
    Matrix {
        scalar: Scalar,
        rows: u8,
        cols: u8,
        major: Major,
    },
    /// A cooperative vector: any number of numbers that the hardware computes with at once.
    /// Only variables and values have this type. In memory it is an array.
    CoopVec {
        scalar: Scalar,
        len: u32,
    },
    /// A cooperative matrix, whose numbers are spread over the threads of `scope`. A value holds only those of one thread.
    /// The device decides which ones these are, and how many. Only variables and values have this type.
    CoopMat {
        scalar: Scalar,
        rows: u32,
        cols: u32,
        usage: MatrixUse,
        scope: Scope,
    },
    /// How a tensor of `dims` dimensions lies in memory, and the part of it that is read or written.
    /// It is a value like a number, but no memory that the host sees can hold it.
    TensorLayout {
        dims: u8,
        clamp: TensorClamp,
    },
    /// In which order the numbers of a tensor become those of a matrix: dimension `order[i]` is step `i` from the outermost one.
    /// With `sized` the view has dimensions of its own, otherwise those of the part that the layout names.
    TensorView {
        dims: u8,
        sized: bool,
        order: [u8; TENSOR_DIMS],
    },
    /// `stride` is the distance between elements in bytes, in types that describe memory. It is 0 in types of values.
    Array {
        elem: TypeId,
        len: u32,
        stride: u32,
    },
    /// An array whose length follows from specialization constants, so the host decides it when it makes a pipeline.
    ///
    /// It can be a value, and two of them have the same type when the calculations of their lengths are the same.
    /// Nothing can be done for each of its elements, because their number is not known here.
    LateArray {
        elem: TypeId,
        len: ConstId,
        stride: u32,
    },
    /// An array whose length only the host knows. It exists only behind pointers and as an array of bindings.
    RuntimeArray {
        elem: TypeId,
        stride: u32,
    },
    Struct(StructId),
    Ptr {
        to: TypeId,
        space: Space,
    },
    Texture(Texture),
    Sampler {
        compare: bool,
    },
    StructuredBuffer {
        elem: TypeId,
        access: Access,
        rules: Rules,
        /// The buffer is one element and not a list of them, as a `buffer` block of GLSL is.
        /// The element may then end with an array whose length only the host knows.
        single: bool,
    },
    ByteBuffer {
        access: Access,
    },
    ConstantBuffer {
        elem: TypeId,
        rules: Rules,
    },
    /// Like a constant buffer, but its resources are bound together with it.
    ParameterBlock {
        elem: TypeId,
        rules: Rules,
    },
    AccelerationStructure,
    /// A resource whose type the program chooses where it uses the resource, by [`Op::ResourceAs`].
    /// The host binds samplers in other places than everything else.
    Untyped {
        sampler: bool,
    },
    /// What a ray has hit, or that it has hit nothing. It exists only in the variable where it was made.
    HitObject,
    RayQuery {
        flags: u32,
    },
    /// Where a stage gives vertices or primitives. `of` is one vertex, or the array of all that a mesh has.
    /// It is a parameter that names the place and has no data.
    Outlet {
        of: TypeId,
        kind: Outlet,
    },
    /// Records of a work graph, or a node that gets some. `of` is one record, or `void` if records are empty.
    /// It is a value that stands for something the graph owns, and no memory can hold it.
    Node {
        of: TypeId,
        kind: NodeKind,
    },
    String,
}

impl Type {
    /// The type that this one is made of. A struct may be made of several, so it gives none.
    pub fn inner_mut(&mut self) -> Option<&mut TypeId> {
        match self {
            Type::Array { elem, .. }
            | Type::LateArray { elem, .. }
            | Type::RuntimeArray { elem, .. }
            | Type::Ptr { to: elem, .. }
            | Type::StructuredBuffer { elem, .. }
            | Type::ConstantBuffer { elem, .. }
            | Type::ParameterBlock { elem, .. }
            | Type::Outlet { of: elem, .. }
            | Type::Node { of: elem, .. }
            | Type::Texture(Texture { elem, .. }) => Some(elem),
            _ => None,
        }
    }
    /// Whether the source language has pointers of this type. The address of any other place is only a step in the IR.
    pub fn is_source_pointer(self) -> bool {
        matches!(self, Type::Ptr { space, .. } if space.is_device() || space == Space::Shared)
    }
    /// Whether the type is something the host binds, not data.
    pub fn is_resource(self) -> bool {
        matches!(
            self,
            Type::Texture(_)
                | Type::Sampler { .. }
                | Type::StructuredBuffer { .. }
                | Type::ByteBuffer { .. }
                | Type::ConstantBuffer { .. }
                | Type::ParameterBlock { .. }
                | Type::AccelerationStructure
                | Type::Untyped { .. }
        )
    }
    /// Whether the type stands for something that a shader works on, such as a search along a ray, and that has no bytes.
    ///
    /// Only variables of functions and parameters have such types, never memory that the host or other threads see.
    pub fn is_only_in_shader(self) -> bool {
        matches!(
            self,
            Type::HitObject | Type::RayQuery { .. } | Type::Outlet { .. } | Type::Node { .. }
        )
    }
    /// What a value of the type is in words, if it has no bytes that memory could hold.
    pub fn without_bytes(self) -> Option<&'static str> {
        Some(match self {
            Type::String => "a text",
            Type::RayQuery { .. } => "a ray query",
            Type::HitObject => "a hit object",
            Type::Outlet { .. } => "a place for vertices",
            Type::Node { .. } => "a part of a work graph",
            Type::Ptr { space, .. } if !space.is_device() => "the address of a variable",
            t if t.is_resource() => "a resource",
            _ => return None,
        })
    }
    pub fn scalar(self) -> Option<Scalar> {
        match self {
            Type::Scalar(s)
            | Type::Vector(s, _)
            | Type::Matrix { scalar: s, .. }
            | Type::CoopVec { scalar: s, .. }
            | Type::CoopMat { scalar: s, .. } => Some(s),
            _ => None,
        }
    }
    /// Whether it exists only as a value of its own kind: no buffer, no variable of a group and no exchange between stages has it.
    pub fn is_coop_matrix_or_tensor(self) -> bool {
        matches!(
            self,
            Type::CoopMat { .. } | Type::TensorLayout { .. } | Type::TensorView { .. }
        )
    }
    /// Components of a scalar (1) or a vector.
    pub fn width(self) -> Option<u32> {
        match self {
            Type::Scalar(_) => Some(1),
            Type::Vector(_, n) => Some(n as u32),
            _ => None,
        }
    }
    pub fn is_float(self) -> bool {
        self.scalar().is_some_and(Scalar::is_float)
    }
    /// Whether this is a vector of more than 128 bits, which does not fit into one location or register.
    pub fn is_long_vector(self) -> bool {
        matches!(self, Type::Vector(s, 3..) if s.bits() == 64)
    }
}

/// A value the stage exchanges with its neighbours or with the hardware.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct Io {
    /// The semantic as written, without its index: `TEXCOORD`, `SV_Position`.
    pub semantic: Name,
    pub index: u32,
    /// Set when the semantic names something the hardware defines.
    pub system: Option<System>,
    /// The attribute location, after layout has decided it.
    pub location: Option<u32>,
    /// The second color that the hardware blends with, at the location of the first one.
    pub second: bool,
    /// The same code gives the same value in every shader that has it.
    pub invariant: bool,
    pub interp: Interp,
}

/// How a value is computed between the vertices of a primitive.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct Interp {
    pub flat: bool,
    pub no_perspective: bool,
    pub centroid: bool,
    pub sample: bool,
    pub per_vertex: bool,
    /// Exists once for all vertices of a patch.
    pub per_patch: bool,
    /// Exists once for each primitive of a mesh.
    pub per_primitive: bool,
}

impl Interp {
    /// What holds for a member with these words, in a struct with others.
    pub fn below(self, outer: Interp) -> Interp {
        Interp {
            flat: self.flat || outer.flat,
            no_perspective: self.no_perspective || outer.no_perspective,
            centroid: self.centroid || outer.centroid,
            sample: self.sample || outer.sample,
            per_vertex: self.per_vertex || outer.per_vertex,
            per_patch: self.per_patch || outer.per_patch,
            per_primitive: self.per_primitive || outer.per_primitive,
        }
    }
}

macro_rules! system_values {
    ($($(#[$m:meta])* $id:ident $name:literal),* $(,)?) => {
        /// The values that the hardware defines, named by their HLSL semantic.
        #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
        #[repr(u8)]
        pub enum System { $($(#[$m])* $id),* }
        impl System {
            pub const ALL: &'static [System] = &[$(System::$id),*];
            pub fn name(self) -> &'static str {
                match self { $(System::$id => $name),* }
            }
        }
    };
}

system_values! {
    Position "SV_Position",
    Target "SV_Target",
    Depth "SV_Depth",
    DepthGreaterEqual "SV_DepthGreaterEqual",
    DepthLessEqual "SV_DepthLessEqual",
    Coverage "SV_Coverage",
    InnerCoverage "SV_InnerCoverage",
    StencilRef "SV_StencilRef",
    IsFrontFace "SV_IsFrontFace",
    SampleIndex "SV_SampleIndex",
    VertexId "SV_VertexID",
    InstanceId "SV_InstanceID",
    StartVertex "SV_StartVertexLocation",
    StartInstance "SV_StartInstanceLocation",
    /// The vertex number including the base vertex, as Vulkan counts it.
    VulkanVertexId "SV_VulkanVertexID",
    /// The instance number including the base instance, as Vulkan counts it.
    VulkanInstanceId "SV_VulkanInstanceID",
    DrawIndex "SV_DrawIndex",
    PrimitiveId "SV_PrimitiveID",
    Barycentrics "SV_Barycentrics",
    ViewId "SV_ViewID",
    ViewportArrayIndex "SV_ViewportArrayIndex",
    RenderTargetArrayIndex "SV_RenderTargetArrayIndex",
    ClipDistance "SV_ClipDistance",
    CullDistance "SV_CullDistance",
    PointSize "SV_PointSize",
    PointCoord "SV_PointCoord",
    ShadingRate "SV_ShadingRate",
    DispatchThreadId "SV_DispatchThreadID",
    GroupId "SV_GroupID",
    GroupThreadId "SV_GroupThreadID",
    GroupIndex "SV_GroupIndex",
    GsInstanceId "SV_GSInstanceID",
    OutputControlPointId "SV_OutputControlPointID",
    TessFactor "SV_TessFactor",
    InsideTessFactor "SV_InsideTessFactor",
    DomainLocation "SV_DomainLocation",
    CullPrimitive "SV_CullPrimitive",
    WaveLaneCount "SV_WaveLaneCount",
    WaveLaneIndex "SV_WaveLaneIndex",
    QuadLaneIndex "SV_QuadLaneIndex",
    /// Which of the waves of its group a thread is in.
    WaveIndex "SV_WaveIndex",
    DeviceIndex "SV_DeviceIndex",
    /// The pixels in each direction that one run of a fragment shader is for.
    FragSize "SV_FragSize",
    /// The most runs of a fragment shader for each pixel.
    FragInvocationCount "SV_FragInvocationCount",
    /// Where in the pixel the sample is, from 0 to 1.
    SamplePosition "SV_VulkanSamplePosition",
    /// The numbers of the vertices that make a primitive of a mesh. No semantic names this one and the next, but other words do.
    PrimitiveIndices "primitive_indices",
    /// What an amplification shader gives to the mesh shaders that it starts.
    MeshPayload "mesh_payload",
    /// The groups that the host runs. No semantic names this one and the next, only an instruction asks for them.
    GroupCount "group_count",
    /// The threads in a group in each direction.
    GroupSize "group_size",
    /// The waves in a group.
    WaveCount "wave_count",
}

impl System {
    /// Finds the system value that a semantic of the source names.
    pub fn from_semantic(s: &str) -> Option<System> {
        // The others have no name in the source, and all semantics of the hardware start like this.
        System::from_name(s).filter(|s| s.name().starts_with("SV_"))
    }
    /// Finds a system value. Semantics do not distinguish upper and lower case.
    pub fn from_name(s: &str) -> Option<System> {
        System::ALL
            .iter()
            .copied()
            .find(|v| v.name().eq_ignore_ascii_case(s))
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct Field {
    pub name: Name,
    pub ty: TypeId,
    pub io: Option<Io>,
    /// The byte offset, in structs that describe memory. `None` in structs that are only values.
    pub offset: Option<u32>,
    /// The format that a storage image is declared with.
    pub format: Format,
    /// Other threads see what the shader writes there, or to the resource, while it still runs.
    pub coherent: bool,
    pub memory_words: MemoryWords,
    /// Set when the struct is a payload whose declaration says who uses the field.
    pub access: Option<crate::PayloadAccess>,
    /// What the target calls it, when the program says so. The name is written as it is.
    pub native: Option<Name>,
    pub note: Option<NoteId>,
    /// The compiler made it, and the program declares no such field.
    pub made: bool,
    /// Where the program declares it.
    pub loc: Loc,
}

/// What a declaration tells a compiler that orders the accesses to memory.
///
/// Nothing in slag depends on it, because all accesses stay as they are written.
/// A driver that is not told may keep a value that has changed.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct MemoryWords {
    /// The content can change at any time, and every access has to happen.
    pub is_volatile: bool,
    /// Nothing else leads to the same memory.
    pub is_restrict: bool,
    /// The shader does not write there.
    pub is_read_only: bool,
    /// The shader does not read there.
    pub is_write_only: bool,
}

impl MemoryWords {
    pub const NAMES: [&'static str; 4] = ["volatile", "restrict", "readonly", "writeonly"];

    pub fn from_flags([is_volatile, is_restrict, is_read_only, is_write_only]: [bool; 4]) -> Self {
        MemoryWords {
            is_volatile,
            is_restrict,
            is_read_only,
            is_write_only,
        }
    }
    /// What is said of a part, together with what is said of the whole.
    pub fn and(self, other: Self) -> Self {
        MemoryWords {
            is_volatile: self.is_volatile || other.is_volatile,
            is_restrict: self.is_restrict || other.is_restrict,
            is_read_only: self.is_read_only || other.is_read_only,
            is_write_only: self.is_write_only || other.is_write_only,
        }
    }
    /// The words that stand in the declaration, as GLSL calls them.
    pub fn names(self) -> impl Iterator<Item = &'static str> {
        let all = [
            self.is_volatile,
            self.is_restrict,
            self.is_read_only,
            self.is_write_only,
        ];
        Self::NAMES
            .into_iter()
            .zip(all)
            .filter_map(|(name, is_said)| is_said.then_some(name))
    }
}

impl Field {
    /// A field that the compiler makes.
    pub fn new(name: Name, ty: TypeId) -> Field {
        Field {
            name,
            ty,
            io: None,
            offset: None,
            format: Format::UNKNOWN,
            coherent: false,
            memory_words: MemoryWords::default(),
            access: None,
            native: None,
            note: None,
            made: true,
            loc: Loc::NONE,
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct StructDef {
    pub name: Name,
    pub fields: List<Field>,
    /// Set when the struct describes memory: the rules its offsets follow, its size and its alignment.
    pub memory: Option<Memory>,
    /// Set when the program describes the type in the words of the target.
    pub outside: Option<Shared<Outside>>,
    /// The struct holds what a function keeps in memory for its reverse derivative.
    pub keeps: bool,
    /// The declaration that the struct comes from.
    /// A struct that the compiler made has none.
    ///
    /// One declaration can have become several structs: one for each list of generic arguments, and one for each way in which values lie in memory.
    pub declared: Option<DeclId>,
    pub note: Option<NoteId>,
    /// Where the struct is declared, for messages.
    pub span: Span,
}

impl StructDef {
    /// What tells the name of a struct that describes memory from that of the same struct as a value, or in memory of another kind.
    pub fn suffix(&self) -> &'static str {
        match self.memory.map(|m| m.rules) {
            Some(Rules::Std140) => "_std140",
            Some(Rules::Std430 | Rules::Wgsl) => "_std430",
            Some(Rules::Scalar | Rules::Metal) => "_natural",
            Some(Rules::C) => "_c",
            Some(Rules::Target | Rules::D3dConstant | Rules::D3dStructured) | None => "",
        }
    }
    /// Whether this is a payload that says which shaders use its fields.
    pub fn names_users(&self) -> bool {
        self.fields.iter().any(|f| f.access.is_some())
    }
}

/// What a program says about a type in the words of the target.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Outside {
    /// The target has the type already, under this name. Its members have the names that the program gives them.
    pub name: Option<Name>,
    /// What a file with the type needs before its code.
    pub headers: List<(Header, Name)>,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Memory {
    pub rules: Rules,
    pub size: u32,
    pub align: u32,
    /// Whether fields have other types here than in the values of the struct, such as numbers for truth values.
    pub differs: bool,
}

/// The interned types of a module.
#[derive(Clone, Default, Debug)]
pub struct Types(Set<Type>);

impl Types {
    pub fn add(&mut self, t: Type) -> TypeId {
        // Layout describes such a vector as an array and cannot add the type of its elements.
        if let Type::CoopVec { scalar, .. } | Type::CoopMat { scalar, .. } = t {
            self.0.intern(Type::Scalar(scalar));
        }
        TypeId(self.0.intern(t) as u32)
    }
    pub fn get(&self, id: TypeId) -> Type {
        *self.0.at(id.index())
    }
    /// Gives other meanings to some numbers. Every type that contains one of them changes with it.
    ///
    /// If a new type has a number already, the two numbers stay apart, although only one of them is found.
    pub fn replace(&mut self, new: &[(TypeId, Type)]) {
        let mut all: List<Type> = self.0.iter().copied().collect();
        for (id, t) in new {
            all[id.index()] = *t;
        }
        self.0 = Set::new();
        for t in all {
            self.0.push(t);
        }
    }
    pub fn find(&self, t: &Type) -> Option<TypeId> {
        self.0.index_of(t).map(TypeId::new)
    }
    /// How many locations or registers a value takes that goes from one stage to the next in one piece.
    ///
    /// One has room for 128 bits. If a longer vector counted as one, its second half would be where the next value is.
    pub fn locations(&self, t: TypeId) -> u32 {
        let line = |s, n| 1 + Type::Vector(s, n).is_long_vector() as u32;
        match self.get(t) {
            Type::Array { elem, len, .. } => len.saturating_mul(self.locations(elem)),
            Type::Vector(s, n) => line(s, n),
            Type::Matrix {
                scalar,
                rows,
                cols,
                major,
            } => match major {
                Major::Row => rows as u32 * line(scalar, cols),
                Major::Column => cols as u32 * line(scalar, rows),
            },
            _ => 1,
        }
    }
    /// The texture that a type is, or that the elements of an array are.
    pub fn texture(&self, mut t: TypeId) -> Option<Texture> {
        loop {
            match self.get(t) {
                Type::Array { elem, .. }
                | Type::LateArray { elem, .. }
                | Type::RuntimeArray { elem, .. } => t = elem,
                Type::Texture(t) => return Some(t),
                _ => return None,
            }
        }
    }
    pub fn len(&self) -> usize {
        self.0.len()
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    pub fn iter(&self) -> impl Iterator<Item = (TypeId, Type)> {
        self.0.iter().enumerate().map(|(i, t)| (TypeId::new(i), *t))
    }
    pub fn scalar(&mut self, s: Scalar) -> TypeId {
        self.add(Type::Scalar(s))
    }
    /// A scalar for one component, a vector for more.
    pub fn vector(&mut self, s: Scalar, n: u32) -> TypeId {
        self.add(if n == 1 {
            Type::Scalar(s)
        } else {
            Type::Vector(s, n as u8)
        })
    }
    /// An array of values, which has no stride.
    pub fn array(&mut self, elem: TypeId, len: u32) -> TypeId {
        self.add(Type::Array {
            elem,
            len,
            stride: 0,
        })
    }
    pub fn ptr(&mut self, to: TypeId, space: Space) -> TypeId {
        self.add(Type::Ptr { to, space })
    }
    /// The type with the same shape and another scalar.
    pub fn with_scalar(&mut self, t: TypeId, s: Scalar) -> TypeId {
        let t = match self.get(t) {
            Type::Vector(_, n) => Type::Vector(s, n),
            Type::Matrix {
                rows, cols, major, ..
            } => Type::Matrix {
                scalar: s,
                rows,
                cols,
                major,
            },
            Type::CoopVec { len, .. } => Type::CoopVec { scalar: s, len },
            Type::CoopMat {
                rows,
                cols,
                usage,
                scope,
                ..
            } => Type::CoopMat {
                scalar: s,
                rows,
                cols,
                usage,
                scope,
            },
            _ => Type::Scalar(s),
        };
        self.add(t)
    }
    pub fn bytes(&self) -> usize {
        self.0.bytes()
    }
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Const {
    /// A scalar. The bits are those of [`Scalar::wrap`]; floats keep their IEEE bits in the low end.
    Scalar(Scalar, u64),
    /// Components, elements or fields. A matrix lists its rows.
    Composite(TypeId, List<ConstId>),
    /// All bits zero.
    Zero(TypeId),
    /// Any value. Reading it is not an error, but the result may differ between targets.
    Undef(TypeId),
    /// The address of a global. For a resource this is the place where it is bound.
    Global(GlobalId),
    /// What an instruction gives for scalars that are not all known, because the host sets some when it makes the pipeline.
    ///
    /// The value of a specialization constant is a `load` from its address.
    Calc {
        op: Op,
        ty: TypeId,
        args: List<ConstId>,
    },
    /// Text for `printf`.
    String(Name),
}

/// The interned constants of a module.
#[derive(Clone, Default, Debug)]
pub struct Consts(Set<Const>);

impl Consts {
    pub fn add(&mut self, c: Const) -> ConstId {
        let c = match c {
            Const::Scalar(s, bits) => Const::Scalar(s, s.wrap(bits)),
            c => c,
        };
        ConstId(self.0.intern(c) as u32)
    }
    pub fn get(&self, id: ConstId) -> &Const {
        self.0.at(id.index())
    }
    pub fn len(&self) -> usize {
        self.0.len()
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    pub fn iter(&self) -> impl Iterator<Item = (ConstId, &Const)> {
        self.0.iter().enumerate().map(|(i, c)| (ConstId::new(i), c))
    }
    pub fn bytes(&self) -> usize {
        let lists = self.0.iter().filter_map(|c| match c {
            Const::Composite(_, l)
            | Const::Calc {
                op: _,
                ty: _,
                args: l,
            } => Some(l),
            _ => None,
        });
        self.0.bytes() + bytes_in(lists)
    }
}

/// Structs of a module.
pub type Structs = Table<StructId, StructDef>;
