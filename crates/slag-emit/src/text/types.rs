//! The names of types.

use super::Emitter;
use super::memory::{Abi, Stored};
use slag_base::{Span, Text, text};
use slag_ir::*;

pub fn scalar_name(lang: Lang, s: Scalar) -> &'static str {
    match (lang, s) {
        (_, Scalar::Bool) => "bool",
        (Lang::Wgsl, Scalar::I32) => "i32",
        (Lang::Wgsl, Scalar::U32) => "u32",
        (Lang::Wgsl, Scalar::F32) => "f32",
        (Lang::Wgsl, Scalar::F16) => "f16",
        (Lang::Metal, Scalar::I8) => "char",
        (Lang::Metal, Scalar::I16) => "short",
        (Lang::Metal, Scalar::I64) => "long",
        (Lang::Metal, Scalar::U8) => "uchar",
        (Lang::Metal, Scalar::U16) => "ushort",
        (Lang::Metal, Scalar::U64) => "ulong",
        (Lang::Glsl, Scalar::F16) => "float16_t",
        (_, s) => s.name(),
    }
}

/// What messages call types that a language does not have.
pub fn kind_name(t: Type) -> &'static str {
    match t {
        Type::Ptr {
            space: Space::Device,
            ..
        } => "pointers to device memory",
        Type::Ptr { .. } => "pointers to variables",
        Type::Array { .. } | Type::LateArray { .. } => "arrays of arrays of resources",
        Type::RuntimeArray { .. } => "arrays of resources without a length",
        Type::StructuredBuffer { .. } => "structured buffers",
        Type::ByteBuffer { .. } => "raw buffers",
        Type::ConstantBuffer { .. } | Type::ParameterBlock { .. } => "constant buffers",
        Type::Sampler { .. } => "samplers",
        Type::AccelerationStructure => "acceleration structures",
        Type::RayQuery { .. } => "ray queries",
        Type::HitObject => "hit objects",
        Type::Node { .. } => "parts of a work graph",
        Type::String => "strings",
        _ => "such types",
    }
}

/// The type of vectors in GLSL without the number of components.
fn glsl_vector(s: Scalar) -> &'static str {
    match s {
        Scalar::Bool => "bvec",
        Scalar::I8 => "i8vec",
        Scalar::I16 => "i16vec",
        Scalar::I32 => "ivec",
        Scalar::I64 => "i64vec",
        Scalar::U8 => "u8vec",
        Scalar::U16 => "u16vec",
        Scalar::U32 => "uvec",
        Scalar::U64 => "u64vec",
        Scalar::F16 => "f16vec",
        Scalar::F32 => "vec",
        Scalar::F64 => "dvec",
        // `shape_name` says that GLSL does not have these.
        Scalar::E4M3 | Scalar::E5M2 | Scalar::BFloat16 => "vec",
    }
}

pub fn vector_name(lang: Lang, s: Scalar, n: u32) -> Text {
    let name = scalar_name(lang, s);
    match lang {
        _ if n == 1 => name.into(),
        Lang::Wgsl => text!("vec{n}<{name}>"),
        Lang::Glsl => text!("{}{n}", glsl_vector(s)),
        _ => text!("{name}{n}"),
    }
}

/// The type of a matrix.
///
/// MSL, WGSL and GLSL multiply from the other side, so the rows of the source are their columns.
/// A type with `rows` columns then keeps indexing and construction as they are.
fn matrix_name(lang: Lang, s: Scalar, rows: u8, cols: u8) -> Text {
    let name = scalar_name(lang, s);
    match lang {
        Lang::Metal => text!("matrix<{name},int({rows}),int({cols})>"),
        Lang::Wgsl => text!("mat{rows}x{cols}<{name}>"),
        Lang::Glsl => {
            let prefix = match s {
                Scalar::F16 => "f16",
                Scalar::F64 => "d",
                _ => "",
            };
            text!("{prefix}mat{rows}x{cols}")
        }
        _ => text!("{name}{rows}x{cols}"),
    }
}

/// What a type adds up to with everything that it contains. What a pointer leads to is not part of it.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub struct Extent {
    /// How many types contain each other.
    levels: u32,
    /// How many vectors, matrices, numbers and structs there are, or the largest number if they are too many to count.
    pub parts: u32,
    /// Whether specialization constants give the length of an array in it.
    pub is_late: bool,
    /// Whether it has an address in the memory of the device.
    pub has_address: bool,
    /// Whether there is a cooperative matrix in it.
    pub has_matrix: bool,
    /// Whether it is an array or has one in it.
    pub has_list: bool,
}

impl Emitter<'_> {
    /// Finds the extent of every type, and reports one that is nested too deep.
    ///
    /// Everything that follows values into their parts does so by recursion and relies on this.
    pub fn find_extents(&mut self) -> bool {
        let m = self.m;
        self.extents.resize(m.types.len(), Extent::default());
        // A struct can stand before the types of its fields.
        // After each round one level more is right, so a type that is not settled at the end is too deep and has as many levels as rounds.
        for _ in 0..=super::MAX_DEPTH {
            let mut changed = false;
            for (id, t) in m.types.iter() {
                let mut is_late = matches!(t, Type::LateArray { .. });
                let mut has_list = is_late || matches!(t, Type::Array { .. });
                let mut has_address = matches!(
                    t,
                    Type::Ptr {
                        space: Space::Device,
                        ..
                    }
                );
                let mut has_matrix = matches!(t, Type::CoopMat { .. });
                let (levels, parts) = match t {
                    Type::Array { elem, len, .. } => {
                        let e = self.extents[elem];
                        is_late = e.is_late;
                        has_address = e.has_address;
                        has_matrix = e.has_matrix;
                        (e.levels, e.parts.saturating_mul(len))
                    }
                    Type::LateArray { elem, .. } => {
                        has_address = self.extents[elem].has_address;
                        has_matrix = self.extents[elem].has_matrix;
                        (self.extents[elem].levels, u32::MAX)
                    }
                    Type::RuntimeArray { elem, .. }
                    | Type::StructuredBuffer { elem, .. }
                    | Type::ConstantBuffer { elem, .. }
                    | Type::ParameterBlock { elem, .. } => (self.extents[elem].levels, 1),
                    Type::Struct(s) => m.structs[s].fields.iter().fold((0, 1), |(l, p), f| {
                        let e = self.extents[f.ty];
                        is_late |= e.is_late;
                        has_address |= e.has_address;
                        has_list |= e.has_list;
                        has_matrix |= e.has_matrix;
                        (e.levels.max(l), e.parts.saturating_add(p))
                    }),
                    _ => (0, 1),
                };
                let levels = levels.saturating_add(1);
                let new = Extent {
                    levels,
                    parts,
                    is_late,
                    has_address,
                    has_list,
                    has_matrix,
                };
                changed |= self.extents[id] != new;
                self.extents[id] = new;
            }
            if !changed {
                break;
            }
        }
        let deep = |(id, e): (TypeId, &Extent)| (e.levels > super::MAX_DEPTH).then_some(id);
        let Some(id) = self.extents.iter().find_map(deep) else {
            return true;
        };
        self.span = match m.ty(id) {
            Type::Struct(s) => m.structs[s].span,
            _ => Span::NONE,
        };
        self.unsupported(format_args!(
            "more than {} levels of types inside types",
            super::MAX_DEPTH
        ));
        false
    }
    /// Asks for what the output has to say at its top before it can use a scalar type.
    fn need_scalar(&mut self, s: Scalar) {
        match (self.lang, s) {
            (Lang::Wgsl, Scalar::F16) => self.head("enable f16;"),
            (Lang::Glsl, Scalar::I8 | Scalar::U8) => {
                self.extension("GL_EXT_shader_explicit_arithmetic_types_int8");
                self.extension("GL_EXT_shader_8bit_storage");
            }
            (Lang::Glsl, Scalar::I16 | Scalar::U16) => {
                self.extension("GL_EXT_shader_explicit_arithmetic_types_int16");
                self.extension("GL_EXT_shader_16bit_storage");
            }
            (Lang::Glsl, Scalar::F16) => {
                self.extension("GL_EXT_shader_explicit_arithmetic_types_float16");
                self.extension("GL_EXT_shader_16bit_storage");
            }
            (Lang::Glsl, Scalar::I64 | Scalar::U64) => {
                self.extension("GL_EXT_shader_explicit_arithmetic_types_int64");
            }
            _ => {}
        }
    }
    /// The name of a type as values have it.
    pub fn type_name(&mut self, t: TypeId) -> Text {
        self.type_as(t, Stored::default())
    }
    /// The name of a scalar, vector or matrix type.
    pub fn shape_name(&mut self, t: Type) -> Text {
        if let Some(s) = t.scalar() {
            self.need_scalar(s);
            // One report is enough, however often the type is used.
            if !self.platform.has_scalar(s) && self.missing.insert(s) {
                let short = self.lang == Lang::Wgsl && matches!(s, Scalar::I16 | Scalar::U16);
                let (code, message) = if short {
                    (56103, "16-bit integers not supported in WGSL".into())
                } else {
                    let name = s.name();
                    let message = text!("'{name}' is not a supported builtin type for the target");
                    (55200, message)
                };
                self.lacks(code, message, "use a type of 32 bits".into());
            }
        }
        match t {
            Type::Vector(s, n) => vector_name(self.lang, s, n as u32),
            // Only HLSL has vectors of any length. The passes have made arrays of them for the others.
            Type::CoopVec { scalar, len } if self.lang == Lang::Hlsl => {
                text!("vector<{}, {len}>", scalar_name(self.lang, scalar))
            }
            Type::CoopMat { .. } => self.matrix_type_name(t),
            Type::Matrix {
                scalar, rows, cols, ..
            } => {
                if !self.platform.has_matrix(scalar, rows, cols) {
                    self.unsupported(format_args!(
                        "matrices of {} rows and {} columns of {} in {}",
                        rows,
                        cols,
                        scalar.name(),
                        self.lang.title()
                    ));
                }
                matrix_name(self.lang, scalar, rows, cols)
            }
            t => scalar_name(self.lang, t.scalar().unwrap_or(Scalar::I32)).into(),
        }
    }
    /// The name of a type as it is stored in some place.
    pub fn type_as(&mut self, t: TypeId, how: Stored) -> Text {
        match self.m.ty(t) {
            Type::Void => "void".into(),
            Type::Scalar(_) if how.atomic => {
                let name = self.type_name(t);
                text!("atomic<{name}>")
            }
            Type::Vector(..) if how.packed => {
                let name = self.type_name(t);
                text!("packed_{name}")
            }
            shape @ (Type::Scalar(_)
            | Type::Vector(..)
            | Type::Matrix { .. }
            | Type::CoopVec { .. }
            | Type::CoopMat { .. }) => self.shape_name(shape),
            Type::Array { elem, len, .. }
                if self.lang == Lang::Metal && matches!(self.m.ty(elem), Type::RayQuery { .. }) =>
            {
                self.query_array(len)
            }
            Type::Array { elem, len, stride } => {
                let e = self.element(elem, stride, how);
                match self.lang {
                    Lang::Metal => text!("array<{}, int({len})>", e.name),
                    Lang::Wgsl => text!("array<{}, i32({len})>", e.name),
                    _ => {
                        // The size of the outer array comes first: `T[2][3]` has two elements.
                        let at = e.name.find('[').unwrap_or(e.name.len());
                        let (base, dims) = e.name.split_at(at);
                        // What others see says how its matrices lie.
                        let order = match self.m.ty(elem) {
                            Type::Matrix { major, .. }
                                if stride != 0 && self.lang == Lang::Hlsl =>
                            {
                                super::entry::order_hlsl(major)
                            }
                            _ => "",
                        };
                        text!("{order}{base}[{}]{dims}", self.array_len(len))
                    }
                }
            }
            Type::LateArray { elem, len, stride } => {
                let e = self.element(elem, stride, how);
                let len = self.late_length(len);
                match self.lang {
                    Lang::Wgsl => text!("array<{}, {len}>", e.name),
                    _ => {
                        let at = e.name.find('[').unwrap_or(e.name.len());
                        let (base, dims) = e.name.split_at(at);
                        text!("{base}[{len}]{dims}")
                    }
                }
            }
            Type::RuntimeArray { elem, stride } => {
                let e = self.element(elem, stride, how);
                match self.lang {
                    Lang::Wgsl => text!("array<{}>", e.name),
                    _ => {
                        let at = e.name.find('[').unwrap_or(e.name.len());
                        let (base, dims) = e.name.split_at(at);
                        text!("{base}[]{dims}")
                    }
                }
            }
            Type::Struct(s) => self.struct_name(s, how.abi),
            Type::Ptr { .. } if how.address => "ulong".into(),
            Type::Ptr {
                to,
                space: Space::Device,
            } if self.lang == Lang::Metal => {
                let how = self.device_target(to);
                let target = self.type_as(to, how);
                // The language has no arrays without a length. A pointer to the first element does the same.
                text!("{} device*", target.trim_end_matches("[]"))
            }
            Type::Ptr {
                to,
                space: Space::Shared,
            } if self.lang == Lang::Metal => text!("{} threadgroup*", self.type_name(to)),
            Type::Ptr {
                to,
                space: Space::Device,
            } if self.lang == Lang::Glsl => self.reference_name(to),
            Type::RayQuery { flags } if self.lang != Lang::Wgsl => self.query_type(flags),
            Type::HitObject if matches!(self.lang, Lang::Glsl | Lang::Hlsl) => self.hit_type(),
            Type::Node { of, kind } => self.node_type(of, kind),
            t if t.is_resource() => self.resource_type(t, None),
            t => {
                self.unsupported(format_args!(
                    "{} as values in {}",
                    kind_name(t),
                    self.lang.title()
                ));
                "int".into()
            }
        }
    }
    /// The length of an array as the languages with `[n]` write it.
    pub fn array_len(&self, len: u32) -> Text {
        if self.lang == Lang::Hlsl {
            text!("{len}L")
        } else {
            text!("{len}")
        }
    }
    /// `type name`, or `name : type` in WGSL, or `type name[n]` where arrays are written so.
    pub fn declare(&mut self, t: TypeId, name: &str, how: Stored) -> Text {
        let ty = self.type_as(t, how);
        self.declare_text(&ty, name)
    }
    pub fn declare_text(&self, ty: &str, name: &str) -> Text {
        match self.lang {
            Lang::Wgsl => text!("{name} : {ty}"),
            Lang::Metal => text!("{ty} {name}"),
            _ => {
                // An argument of a generic type can be an array itself.
                let own = ty.rfind('>').map_or(0, |at| at + 1);
                match ty[own..].find('[') {
                    Some(at) => text!("{} {name}{}", &ty[..own + at], &ty[own + at..]),
                    None => text!("{ty} {name}"),
                }
            }
        }
    }
    /// How the target of a 64-bit pointer is laid out.
    pub fn device_target(&self, to: TypeId) -> Stored {
        if self.lang == Lang::Glsl {
            return self.reference_target(to);
        }
        // Memory that a pointer leads to is only as aligned as the components.
        let packed = match self.m.ty(to) {
            Type::Vector(_, n) => n > 1,
            Type::Array { .. } | Type::RuntimeArray { .. } => {
                self.wants_packing(to, 0, 1, u32::MAX)
            }
            _ => false,
        };
        Stored {
            abi: Abi::Metal,
            is_bare: matches!(self.m.ty(to), Type::RuntimeArray { .. }),
            packed,
            address: self.leads_to_pointers(to),
            ..Stored::default()
        }
    }
}
