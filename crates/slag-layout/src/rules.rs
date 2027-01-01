//! The rules by which types take up space.
//!
//! There is one calculation, in [`crate::types`]. What differs between targets is written here as data:
//! [`Style`] says how bytes are arranged, [`Resources`] says what a resource takes up,
//! and [`Family`] says which of them hold inside each kind of buffer.

use crate::size::Size;
use crate::{Class, Options};
use slag_ir::{BindClass, Lang, Rules, Scalar, Space};

/// How the bytes of values are arranged.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Style {
    pub bool_size: u8,
    pub vectors: Vectors,
    /// The smallest alignment that array elements get, and the rows or columns of matrices with them.
    pub array_align: u8,
    /// The smallest alignment of a struct.
    pub struct_align: u8,
    /// Whether an array ends at a multiple of its alignment. Without it, the next field may use the gap.
    pub pad_arrays: bool,
    pub pad_structs: bool,
    /// Whether a field that would cross a multiple of 16 bytes moves to that multiple.
    pub rows: bool,
    /// Whether an array without a length is a pointer and a count, not the elements themselves.
    pub fat_arrays: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Vectors {
    /// Aligned like a component.
    Packed,
    /// Aligned to the next power of two of the size.
    Aligned,
    /// Aligned the same way, and the size includes the padding, so nothing can follow a `float3` directly.
    Padded,
}

impl Style {
    pub const fn of(rules: Rules) -> Style {
        const SCALAR: Style = Style {
            bool_size: 4,
            vectors: Vectors::Packed,
            array_align: 1,
            struct_align: 1,
            pad_arrays: false,
            pad_structs: false,
            rows: false,
            fat_arrays: false,
        };
        const STD430: Style = Style {
            vectors: Vectors::Aligned,
            pad_arrays: true,
            pad_structs: true,
            ..SCALAR
        };
        const C: Style = Style {
            bool_size: 1,
            pad_structs: true,
            fat_arrays: true,
            ..SCALAR
        };
        match rules {
            // Layout replaces `Target` before it asks. Scalar rules are the ones that never put two fields in one place.
            Rules::Target | Rules::Scalar => SCALAR,
            // DXC decides where the code reads, and there the size of a struct is a multiple of its alignment.
            // The reflection of upstream leaves that out, so its hosts would write to other places.
            Rules::D3dStructured => Style {
                pad_structs: true,
                ..SCALAR
            },
            Rules::Std430 | Rules::Wgsl => STD430,
            Rules::Std140 => Style {
                array_align: 16,
                struct_align: 16,
                ..STD430
            },
            Rules::D3dConstant => Style {
                array_align: 16,
                struct_align: 16,
                rows: true,
                ..SCALAR
            },
            Rules::C => C,
            Rules::Metal => Style {
                vectors: Vectors::Padded,
                ..C
            },
        }
    }
    pub fn scalar(&self, s: Scalar) -> u32 {
        match s {
            Scalar::Bool => self.bool_size as u32,
            s => s.bits() / 8,
        }
    }
}

/// What scalars, vectors and matrices take up.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Values {
    Bytes(Rules),
    /// One number for each scalar or vector.
    Slots(Class),
    /// One number for each component.
    Components(Class),
}

/// The parameters that are not data.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Resource {
    ConstantBuffer,
    TextureBuffer,
    Block,
    StructuredBuffer,
    RwStructuredBuffer,
    /// Append and consume buffers, which need a counter.
    CountedBuffer,
    ByteBuffer,
    RwByteBuffer,
    Texture,
    RwTexture,
    /// A texture with its sampler.
    Combined,
    RwCombined,
    Sampler,
    AccelerationStructure,
    Subpass,
    /// The program chooses the type where it uses the resource.
    Untyped,
}

/// What resources take up.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Resources {
    /// Vulkan descriptors, or Direct3D registers where the host asked for shifted ones.
    Khronos,
    /// The buffer around push constants.
    Push,
    /// The buffer around the data of a shader record.
    Record,
    Wgsl,
    D3d,
    Metal,
    /// Members of an argument buffer, which are counted together with the values.
    MetalSlots,
    /// Members of an argument buffer as bytes: each is an address or a handle.
    MetalBytes,
    Cpu,
}

/// An amount of one class, with the alignment that matters when the class is bytes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Info {
    pub class: Class,
    pub size: Size,
    pub align: u32,
}

impl Info {
    pub const NONE: Info = Info {
        class: Class::Bytes,
        size: Size::ZERO,
        align: 1,
    };
    pub fn new(class: Class, count: u32) -> Info {
        Info {
            class,
            size: Size::from(count),
            align: 1,
        }
    }
    pub fn bytes(size: impl Into<Size>, align: u32) -> Info {
        Info {
            class: Class::Bytes,
            size: size.into(),
            align,
        }
    }
    /// The part that is data. Resources have none.
    pub fn data(self) -> Info {
        match self.class {
            Class::Bytes => self,
            _ => Info::NONE,
        }
    }
}

impl Resource {
    /// The Direct3D register class. Combined textures and blocks have none of their own.
    pub fn register(self) -> Option<BindClass> {
        use Resource::*;
        Some(match self {
            ConstantBuffer => BindClass::ConstantRegister,
            TextureBuffer | StructuredBuffer | ByteBuffer | Texture | AccelerationStructure => {
                BindClass::ResourceRegister
            }
            RwStructuredBuffer | CountedBuffer | RwByteBuffer | RwTexture => {
                BindClass::UnorderedRegister
            }
            Sampler => BindClass::SamplerRegister,
            Block | Combined | RwCombined | Subpass | Untyped => return None,
        })
    }
}

impl Resources {
    /// What the resource takes up. A texture with a sampler can take up two things.
    pub fn uses(self, r: Resource, options: &Options) -> (Info, Option<Info>) {
        use Resource::*;
        let bind = |c, n| Info::new(Class::Bind(c), n);
        let one = |c| (bind(c, 1), None);
        let address = Info::bytes(8u32, 8);
        let pair = Info::bytes(16u32, 8);
        match self {
            Resources::Khronos | Resources::Wgsl => {
                let first = match r {
                    Subpass => bind(BindClass::InputAttachment, 1),
                    Block => Info::new(Class::Set, 1),
                    r => match r.register() {
                        Some(c) if options.has_shift(c) => bind(c, 1),
                        _ => bind(BindClass::Descriptor, 1),
                    },
                };
                // WGSL has no combined textures, so the sampler needs a number of its own.
                let split = self == Resources::Wgsl && matches!(r, Combined | RwCombined);
                (first, split.then(|| bind(BindClass::Descriptor, 1)))
            }
            Resources::Push => one(BindClass::PushConstant),
            Resources::Record => one(BindClass::ShaderRecord),
            Resources::D3d => match r {
                Block => (Info::new(Class::Set, 1), None),
                Subpass => one(BindClass::InputAttachment),
                Combined => (
                    bind(BindClass::ResourceRegister, 1),
                    Some(bind(BindClass::SamplerRegister, 1)),
                ),
                RwCombined => (
                    bind(BindClass::UnorderedRegister, 1),
                    Some(bind(BindClass::SamplerRegister, 1)),
                ),
                r => one(r.register().unwrap_or(BindClass::ResourceRegister)),
            },
            Resources::Metal => match r {
                CountedBuffer => (bind(BindClass::MetalBuffer, 2), None),
                // Upstream counts a texture buffer as a texture and then writes code that no compiler takes.
                Texture | RwTexture => one(BindClass::MetalTexture),
                Sampler => one(BindClass::MetalSampler),
                Subpass => one(BindClass::InputAttachment),
                Combined | RwCombined => (
                    bind(BindClass::MetalTexture, 1),
                    Some(bind(BindClass::MetalSampler, 1)),
                ),
                _ => one(BindClass::MetalBuffer),
            },
            Resources::MetalSlots => {
                let two = matches!(r, Combined | RwCombined | CountedBuffer);
                (Info::new(Class::Slot, 1 + two as u32), None)
            }
            Resources::MetalBytes => match r {
                Subpass => one(BindClass::InputAttachment),
                Combined | RwCombined | CountedBuffer => (pair, None),
                _ => (address, None),
            },
            Resources::Cpu => match r {
                StructuredBuffer | RwStructuredBuffer | CountedBuffer | ByteBuffer
                | RwByteBuffer => (pair, None),
                Combined | RwCombined => (address, Some(address)),
                _ => (address, None),
            },
        }
    }
}

/// Which rules hold inside each kind of buffer. It stays the same however deep buffers are nested.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Family {
    Khronos,
    /// Vulkan in a buffer with C rules, which then hold in every buffer that this one has.
    KhronosC,
    Wgsl,
    D3d,
    Metal,
    Cpu,
}

/// All that has to be known to lay out a type.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct RuleSet {
    pub values: Values,
    pub resources: Resources,
    pub family: Family,
}

impl RuleSet {
    const fn new(rules: Rules, resources: Resources, family: Family) -> RuleSet {
        RuleSet {
            values: Values::Bytes(rules),
            resources,
            family,
        }
    }
    const fn khronos(rules: Rules) -> RuleSet {
        let family = match rules {
            Rules::C => Family::KhronosC,
            _ => Family::Khronos,
        };
        RuleSet::new(rules, Resources::Khronos, family)
    }
    const fn cpu(rules: Rules) -> RuleSet {
        RuleSet::new(rules, Resources::Cpu, Family::Cpu)
    }
    /// Members of a Metal argument buffer, in bytes.
    pub const ARGUMENT_BYTES: RuleSet =
        RuleSet::new(Rules::Metal, Resources::MetalBytes, Family::Metal);
    /// The bits of a value inside of one of an interface, for hosts that write them.
    pub const INSIDE: RuleSet = RuleSet::cpu(Rules::Scalar);
    /// The rules for the bytes, for whoever stores the type.
    pub fn rules(self) -> Rules {
        match self.values {
            Values::Bytes(r) => r,
            // Pointers in an argument buffer are the only bytes there.
            _ => Rules::Scalar,
        }
    }
}

impl Family {
    pub fn of(lang: Lang) -> Family {
        match lang {
            Lang::Spirv | Lang::Glsl => Family::Khronos,
            Lang::Wgsl => Family::Wgsl,
            Lang::Hlsl | Lang::Dxil => Family::D3d,
            Lang::Metal => Family::Metal,
            Lang::Interp => Family::Cpu,
        }
    }
    /// The rules that the type of a buffer names itself. Only Vulkan and the interpreter can follow them, and there nothing overrides them.
    fn written(self, rules: Rules) -> Option<RuleSet> {
        match self {
            _ if rules == Rules::Target => None,
            Family::Khronos | Family::KhronosC => Some(RuleSet::khronos(rules)),
            Family::Cpu => Some(RuleSet::cpu(rules)),
            _ => None,
        }
    }
    /// The rules of families in which every buffer is alike.
    fn plain(self) -> Option<RuleSet> {
        Some(match self {
            Family::KhronosC => RuleSet::khronos(Rules::C),
            Family::Metal => RuleSet::new(Rules::Metal, Resources::Metal, Family::Metal),
            Family::D3d => RuleSet::new(Rules::D3dConstant, Resources::D3d, Family::D3d),
            Family::Cpu => RuleSet::cpu(Rules::C),
            Family::Khronos | Family::Wgsl => return None,
        })
    }
    /// Inside a constant buffer. `written` are the rules that its type names.
    pub fn constant(self, written: Rules, options: &Options) -> RuleSet {
        if let Some(r) = self.written(written).or(self.plain()) {
            return r;
        }
        let named = options.platform.constant_rules;
        match self {
            Family::Wgsl => RuleSet::new(Rules::Std140, Resources::Wgsl, Family::Wgsl),
            // What a host wants for constant buffers says nothing about the other buffers in this scope.
            _ => {
                let rules = named.unwrap_or(Rules::Std140);
                RuleSet::new(rules, Resources::Khronos, Family::Khronos)
            }
        }
    }
    pub fn block(self, options: &Options) -> RuleSet {
        match self {
            Family::Metal => RuleSet {
                values: Values::Slots(Class::Slot),
                resources: Resources::MetalSlots,
                family: Family::Metal,
            },
            f => f.constant(Rules::Target, options),
        }
    }
    /// Inside a structured buffer.
    ///
    /// The reflection of upstream ignores `written`, but its code follows it, and hosts have to write what the code reads.
    pub fn structured(self, written: Rules, options: &Options) -> RuleSet {
        if let Some(r) = self.written(written) {
            return r;
        }
        match self {
            Family::Khronos => {
                RuleSet::khronos(options.platform.storage_rules.unwrap_or(Rules::Std430))
            }
            Family::Wgsl => RuleSet::khronos(Rules::Std430),
            Family::D3d => RuleSet::new(Rules::D3dStructured, Resources::D3d, Family::D3d),
            // Packed vectors with one-byte `bool` are what a C compiler makes of the same struct.
            // The host writes the address or the number of a resource there, whatever registers upstream reports.
            Family::Metal => RuleSet::new(Rules::C, Resources::MetalBytes, Family::Metal),
            Family::KhronosC | Family::Cpu => self.constant(Rules::Target, options),
        }
    }
    /// What is loaded from a raw buffer or stored there.
    ///
    /// The code for Metal finds a resource by the number that the host has written, as in all of its memory.
    pub fn raw(self, rules: Rules, options: &Options) -> RuleSet {
        let set = self.constant(Rules::Target, options);
        RuleSet {
            values: Values::Bytes(rules),
            resources: match set.resources {
                Resources::Metal => Resources::MetalBytes,
                r => r,
            },
            ..set
        }
    }
    /// What a pointer points to. Its rules do not depend on where the pointer is stored.
    ///
    /// Metal and C++ have plain structs there, with one-byte `bool`.
    /// Elsewhere the numbers follow each other without gaps, unless the host wants its own structs in all memory.
    /// The type of a pointer can name other rules, and those hold everywhere.
    pub fn pointee(self, space: Space, options: &Options) -> RuleSet {
        let named = space.rules();
        if named != Rules::Target {
            return match self {
                Family::Metal => RuleSet::new(named, Resources::MetalBytes, Family::Metal),
                Family::Cpu => RuleSet::cpu(named),
                _ => RuleSet::khronos(named),
            };
        }
        match self {
            Family::Metal => RuleSet::new(Rules::C, Resources::MetalBytes, Family::Metal),
            Family::Cpu => RuleSet::cpu(Rules::C),
            Family::Khronos if options.platform.storage_rules == Some(Rules::C) => {
                RuleSet::khronos(Rules::C)
            }
            _ => RuleSet::khronos(Rules::Scalar),
        }
    }
    /// Around the parameters of a global marked as push constants.
    pub fn push(self, options: &Options) -> RuleSet {
        match self {
            Family::Khronos | Family::Wgsl => {
                RuleSet::new(Rules::Std430, Resources::Push, Family::Khronos)
            }
            f => f.constant(Rules::Target, options),
        }
    }
    pub fn record(self, options: &Options) -> RuleSet {
        match self {
            Family::Khronos | Family::Wgsl => {
                RuleSet::new(Rules::Std430, Resources::Record, Family::Khronos)
            }
            f => f.constant(Rules::Target, options),
        }
    }
    /// The parameters of an entry point, each on its own.
    pub fn entry_param(self, options: &Options) -> RuleSet {
        match self {
            Family::Khronos => {
                RuleSet::khronos(options.platform.storage_rules.unwrap_or(Rules::Std430))
            }
            f => f.constant(Rules::Target, options),
        }
    }
    /// The struct of all parameters of an entry point.
    pub fn entry_scope(self, options: &Options) -> RuleSet {
        match self {
            Family::Khronos | Family::Wgsl => RuleSet::khronos(Rules::Std140),
            f => f.constant(Rules::Target, options),
        }
    }
    /// Constants that the host sets when it creates a pipeline. Direct3D has none, so there they are data like any other.
    pub fn specialization(self, options: &Options) -> RuleSet {
        if self == Family::D3d {
            return self.constant(Rules::Target, options);
        }
        RuleSet {
            values: Values::Components(Class::Specialization),
            resources: Resources::Khronos,
            family: match self {
                Family::Wgsl => Family::Khronos,
                f => f,
            },
        }
    }
    /// Whether the counter of an append buffer is a second buffer that needs its own number.
    pub fn has_counter_buffer(self) -> bool {
        self != Family::D3d
    }
}
