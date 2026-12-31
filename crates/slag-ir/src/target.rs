//! What targets are, and what the IR of a target may contain.
//!
//! The passes turn a [`crate::Mono`] module into a [`crate::Target`] module for one [`Platform`].
//! An emitter then only writes down what it finds. It never has to look for a way to express something.
//!
//! # What holds for every target
//!
//! - Functions are reachable from an entry point and do not call themselves. Each comes after all that it calls.
//! - Every mutable local variable is a `var`, and a pointer passed to a function is a whole `var` or a parameter, never a part of one.
//! - A resource is used only as the result of a `load` from a global, or from an element of a global array: `@g`, `elem_ptr @g, i`.
//!   Resources are not stored in variables, not passed to functions, not chosen by `select`, and not carried by loops or `if`.
//!   Structs do not contain resources. A global that was such a struct has been split into one global for each resource.
//! - Every global of kind `Param` has its bindings. It is a resource, an array of resources, or a constant buffer.
//!   Only a resource that an exported function takes as a parameter has none. The parameter then names the global with [`crate::Param::holds`], and no other function does.
//! - The type inside a buffer describes memory: its structs have offsets and its arrays have strides.
//!   The type of the buffer names the rules by which these were chosen. They also say how far apart elements are that are bare vectors.
//!   It contains no `bool`, no matrix, no cooperative vector and nothing that is only a value. A `bool` is an unsigned integer of the size that layout gives it, which is one byte on Metal.
//!   A matrix is an array of its rows or columns, as its order says, and a cooperative vector is an array of its numbers.
//!   Loads and stores convert between such types and the types of values, one scalar or vector at a time.
//!   `buf_append` and `buf_consume` move a whole element, whose type is that of the memory.
//!   `buf_stride` is a constant.
//! - Jumps have a form that every structured language can express:
//!   `break` to a `block` or an `if` is the last instruction of a region of that very instruction.
//!   `break` to a `loop` or `switch` leaves the innermost of these, from inside any number of `if` and `block`.
//!   `continue` repeats the innermost `loop`, from inside any number of `if`, `block` and `switch`.
//!   The second region of a loop ends with `next` and has no other way out, not even `return`. There is no `fallthrough`.
//! - Structs have at least one field.
//! - `select` chooses between scalars, vectors and pointers. A choice between larger values is an `if`.
//! - A value that the hardware defines and that the program asks for with `system_value` is a varying like the others.
//!
//! # What depends on the target
//!
//! | | Varyings |
//! |---|---|
//! | SPIR-V, GLSL | Globals of kind `Input` and `Output`. An entry point has no parameters and no result |
//! | MSL, WGSL, HLSL, DXIL | Parameters and the result of the entry point. Each is a scalar or a vector with an [`crate::Io`], or a struct whose fields all are |
//!
//! Apart from Direct3D, instructions that work element by element do so only for vectors, not for matrices.
//! [`crate::Op::takes_whole_matrix`] says which instructions remain for matrices.
//!
//! On SPIR-V and WGSL, `elem` and `with_elem` take a variable index only for vectors. Arrays and matrices are put into a `var` first.
//!
//! Types and instructions that a target lacks are replaced before the emitter runs, or reported.
//! [`Platform::has_scalar`], [`Platform::has_matrix`], [`Platform::has_coop_vec`], [`Platform::has_coop_mat`] and [`Platform::has_tensors`] say which types exist.
//!
//! # How resources and hardware values are found
//!
//! - The elements of a structured buffer follow each other at the size of the element, rounded up to its alignment under the rules of the buffer.
//!   With `std140` the alignment is at least 16.
//! - The hidden counter of a structured buffer is at the second descriptor of the global. If there is only one, the counter has the number after it.
//! - A constant buffer with a binding of the class `push` is the push constants.
//!   On WGSL there are no arrays in it. What was a matrix is one there, whose rows are its lines in memory.
//! - `byte_load` and `byte_store` move one scalar or vector that is not a `bool`, and no struct, array or matrix.
//! - A specialization constant is one scalar and is only loaded. Direct3D has none, so there they are members of a constant buffer.
//!   A [`crate::Const::Calc`] is only found in the default value of such a constant, and only on MSL and WGSL.
//! - Apart from Direct3D, all clip distances that come into an entry point are one array of floats, and all that leave it are another.
//!   It holds those that the code never uses too, because the stages before and after count on the same places.
//!   The same holds for the cull distances.
//! - A global with [`crate::System::VertexId`] or [`crate::System::InstanceId`] counts from zero in each draw call, on every target.
//!   The Vulkan values count from the first vertex or instance of the call.
//!
//! # Argument buffers of Metal
//!
//! A `ParameterBlock` that contains resources is one struct in a buffer there.
//! Its members are numbers, resources and pointers to other buffers, and each has a byte offset.
//! A block inside a block is a pointer to another such struct.
//!
//! - A global for something in such a block has several bindings of the class `buffer`, one for each step of the way to it.
//!   The first has the set 0 and the number of the outermost block. The next ones have the sets 1, 2 and so on, and a byte offset as their number.
//!   `buffer 0 2, buffer 1 112, buffer 2 16` is what is at byte 16 of the struct that the pointer at byte 112 of buffer 2 leads to.
//! - The numbers of a block are a constant buffer. The way to it ends at the pointer to the struct, so for the outermost block it is only `buffer 0 2`.
//!   Its type has the offsets that the numbers have among the resources. A block without numbers has no such global.
//!   It is there whenever a global leads through the block, even if no code loads it.
//! - An array of resources in a block has a stride, which is the distance between its elements: 8 if they follow each other.
//!   With arrays around arrays, each has its own stride. Elsewhere a parameter is never an array of arrays.
//! - The name of a global is the way to it in the source, such as `material.layers..mask`.
//!   Every array around a struct on the way adds one more point behind its name, so the structs can be named like those of the source.

use crate::coop::MatrixPlace;
use crate::op::Op;
use crate::types::{Rules, Scalar, Type};
use slag_base::{Diag, Span, Text, text};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Lang {
    Spirv,
    Glsl,
    Hlsl,
    Dxil,
    Metal,
    Wgsl,
    /// The interpreter. It runs a [`crate::Mono`] module without any of the restrictions above.
    Interp,
}

impl Lang {
    pub const ALL: [Lang; 7] = [
        Lang::Spirv,
        Lang::Glsl,
        Lang::Hlsl,
        Lang::Dxil,
        Lang::Metal,
        Lang::Wgsl,
        Lang::Interp,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Lang::Spirv => "spirv",
            Lang::Glsl => "glsl",
            Lang::Hlsl => "hlsl",
            Lang::Dxil => "dxil",
            Lang::Metal => "metal",
            Lang::Wgsl => "wgsl",
            Lang::Interp => "interp",
        }
    }
    /// What people call it. [`Lang::name`] is for the command line and `__target_switch`.
    pub fn title(self) -> &'static str {
        match self {
            Lang::Spirv => "SPIR-V",
            Lang::Glsl => "GLSL",
            Lang::Hlsl => "HLSL",
            Lang::Dxil => "DXIL",
            Lang::Metal => "Metal",
            Lang::Wgsl => "WGSL",
            Lang::Interp => "the interpreter",
        }
    }
    /// What runs the output, and sets the limits for it.
    pub fn device(self) -> &'static str {
        match self {
            Lang::Spirv | Lang::Glsl => "Vulkan",
            Lang::Hlsl | Lang::Dxil => "Direct3D",
            Lang::Metal => "Metal",
            Lang::Wgsl => "WebGPU",
            Lang::Interp => "the interpreter",
        }
    }
    /// Whether varyings are globals, as opposed to parameters of the entry point.
    pub fn has_global_varyings(self) -> bool {
        matches!(self, Lang::Spirv | Lang::Glsl)
    }
    /// Whether bindings are pairs of a descriptor set and a number.
    pub fn is_khronos(self) -> bool {
        matches!(self, Lang::Spirv | Lang::Glsl)
    }
    /// Whether the output is the source of another compiler.
    pub fn is_text(self) -> bool {
        matches!(self, Lang::Hlsl | Lang::Glsl | Lang::Metal | Lang::Wgsl)
    }
    pub fn is_d3d(self) -> bool {
        matches!(self, Lang::Hlsl | Lang::Dxil)
    }
    /// Whether the language has names for the heaps of descriptors that the host binds as a whole.
    pub fn has_heaps(self) -> bool {
        self.is_d3d() || self == Lang::Spirv
    }
    /// Whether a shader can make a resource of this type from its address or from a number that the device knows.
    pub fn has_resource_at(self, t: Type) -> bool {
        match t {
            // The memory of Metal holds a number for every resource.
            _ if matches!(self, Lang::Metal | Lang::Interp) => true,
            Type::AccelerationStructure => self.is_khronos(),
            Type::Texture(_) | Type::Sampler { .. } => self == Lang::Spirv,
            _ => false,
        }
    }
    /// What the code for this language writes into the components that the type of a texture lacks.
    ///
    /// Slang does not say what they get, but pictures depend on it.
    /// So these are the values of upstream, and for Direct3D those of DXC.
    pub fn filler(self) -> Filler {
        match self {
            Lang::Wgsl => Filler::Opaque,
            Lang::Hlsl | Lang::Dxil => Filler::First,
            _ => Filler::Zeros,
        }
    }
}

/// What a write of a whole texel puts into the components that the type of the texture lacks.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Filler {
    Zeros,
    /// Zeros, but a one for the fourth component, as in a color that hides what is behind it.
    Opaque,
    /// The first component again.
    First,
}

/// One target of a request.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Platform {
    pub lang: Lang,
    /// The newest version the output may ask for: SPIR-V 1.0 to 1.6, MSL 2.0 and up, GLSL 450 as (4, 50), shader model 6.0 and up.
    /// A shader that needs more is an error, because the host has said what its devices can do.
    ///
    /// Zero means that nobody chose one. Then a shader may need any version, and SPIR-V, GLSL and DXIL name the oldest one that is enough.
    /// For Direct3D, resources then get their registers as before version 5.1, without spaces.
    pub version: (u8, u8),
    /// Layout rules that the host chose for constant buffers, instead of those of the target.
    pub constant_rules: Option<Rules>,
    /// The same for storage buffers. Without it, structured buffers have the rules of the target, and what is loaded from raw buffers has scalar ones.
    pub storage_rules: Option<Rules>,
}

/// What a structured language allows besides the jumps that all of them have.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Jumps {
    /// A `continue` may leave a `switch`.
    pub skips_switch: bool,
    /// The code that repeats a loop may end the shader. In SPIR-V every way through it has to lead to the next round.
    pub step_can_end: bool,
}

impl Platform {
    pub fn new(lang: Lang) -> Platform {
        Platform {
            lang,
            version: (0, 0),
            constant_rules: None,
            storage_rules: None,
        }
    }
    /// Whether the output may use what this version of its language is the first to have.
    pub fn allows(&self, version: (u8, u8)) -> bool {
        self.version >= version || self.version == (0, 0)
    }
    /// Whether the text is for the compiler of the shader models before 6.0, which knows fewer functions and takes fewer forms.
    pub fn is_old_hlsl(&self) -> bool {
        self.lang == Lang::Hlsl && !self.allows((6, 0))
    }
    pub fn jumps(&self) -> Jumps {
        Jumps {
            skips_switch: !self.is_old_hlsl(),
            step_can_end: self.lang != Lang::Spirv,
        }
    }
    /// What has the versions, in words.
    pub fn family(&self) -> &'static str {
        match self.lang {
            Lang::Hlsl | Lang::Dxil => "shader model",
            lang => lang.title(),
        }
    }
    /// A version as people write it.
    pub fn written(&self, (major, minor): (u8, u8)) -> Text {
        match self.lang {
            Lang::Glsl => text!("{major}.{minor:02}"),
            _ => text!("{major}.{minor}"),
        }
    }
    /// What to say when a program needs a later version of the language than the host allows.
    pub fn too_old(&self, (major, minor): (u8, u8), what: &str, at: Span) -> Diag {
        let profile = match self.lang {
            Lang::Spirv => text!("spirv_{major}_{minor}"),
            Lang::Glsl => text!("glsl_{major}{minor:02}"),
            Lang::Metal => text!("metallib_{major}_{minor}"),
            _ => text!("sm_{major}_{minor}"),
        };
        let (name, new, old) = (
            self.family(),
            self.written((major, minor)),
            self.written(self.version),
        );
        let what = text!("{what} needs {name} {new}, but the target allows only {old}");
        Diag::error(41013, at, what)
            .help(text!("compile with the profile '{profile}' or a later one"))
    }
    /// Whether values of the scalar type exist. What is missing is reported, not imitated.
    pub fn has_scalar(&self, s: Scalar) -> bool {
        match self.lang {
            lang if s.is_only_stored() => matches!(lang, Lang::Spirv | Lang::Interp),
            Lang::Wgsl => matches!(
                s,
                Scalar::Bool | Scalar::I32 | Scalar::U32 | Scalar::F32 | Scalar::F16
            ),
            Lang::Metal => s != Scalar::F64,
            Lang::Hlsl | Lang::Dxil => !matches!(s, Scalar::I8 | Scalar::U8),
            _ => true,
        }
    }
    /// Whether a declaration or an access can say that threads of other groups see what is written, while the shader still runs.
    pub fn has_coherent_memory(&self) -> bool {
        match self.lang {
            Lang::Metal => self.allows((3, 2)),
            Lang::Wgsl => false,
            _ => true,
        }
    }
    /// Whether values can be cooperative vectors. Elsewhere they become arrays.
    pub fn has_coop_vec(&self) -> bool {
        match self.lang {
            Lang::Spirv | Lang::Interp => true,
            // These are its long vectors.
            Lang::Hlsl => self.allows((6, 9)),
            _ => false,
        }
    }
    /// Whether products of cooperative vectors with such matrices in memory are instructions. The core library calculates the others with loops.
    pub fn has_coop_products(&self, matrix: MatrixPlace) -> bool {
        match self.lang {
            Lang::Spirv | Lang::Interp => true,
            // Without a choice of the host, a program gets the lowest shader model that is enough, and loops need no special one.
            Lang::Dxil if self.version < (6, 10) => false,
            // Compilers from before 6.10 was finished had functions for 6.9, which no later one knows.
            Lang::Hlsl if !self.allows((6, 10)) => false,
            Lang::Hlsl | Lang::Dxil => {
                matches!(matrix, MatrixPlace::ReadOnly | MatrixPlace::Training)
            }
            _ => false,
        }
    }
    /// Whether an instruction exists for whole cooperative vectors. Others are done for each element.
    pub fn computes_coop_vec(&self, op: Op) -> bool {
        match self.lang {
            Lang::Spirv => matches!(
                op,
                Op::Neg
                    | Op::Add
                    | Op::Sub
                    | Op::Mul
                    | Op::Div
                    | Op::Cast
                    | Op::Min
                    | Op::Max
                    | Op::Clamp
                    | Op::Step
                    | Op::Exp
                    | Op::Log
                    | Op::Tanh
                    | Op::Atan
                    | Op::Fma
                    | Op::Splat
            ),
            _ => self.has_coop_vec(),
        }
    }
    /// Whether values can be cooperative matrices. Nothing else can stand for them, so elsewhere they are reported.
    pub fn has_coop_mat(&self) -> bool {
        match self.lang {
            Lang::Spirv | Lang::Metal | Lang::Interp => true,
            Lang::Hlsl | Lang::Dxil => self.allows((6, 10)),
            Lang::Glsl | Lang::Wgsl => false,
        }
    }
    /// Whether an instruction exists for whole cooperative matrices. The core library has loops for some of the others, and the rest is reported.
    pub fn computes_coop_mat(&self, op: Op) -> bool {
        let moves = matches!(
            op,
            Op::Splat | Op::CoopMatLoad | Op::CoopMatStore | Op::CoopMatMulAdd
        );
        match self.lang {
            Lang::Spirv => {
                moves
                    || matches!(
                        op,
                        Op::Neg
                            | Op::Add
                            | Op::Sub
                            | Op::Mul
                            | Op::Div
                            | Op::Cast
                            | Op::Elem
                            | Op::WithElem
                            | Op::CoopMatLength
                            | Op::CoopMatTranspose
                            | Op::CoopMatReduce
                            | Op::CoopMatMap
                            | Op::TensorLoad
                            | Op::TensorDecode
                            | Op::TensorStore
                    )
            }
            Lang::Hlsl | Lang::Dxil => {
                moves || matches!(op, Op::Cast | Op::Elem | Op::WithElem | Op::CoopMatLength)
            }
            Lang::Metal => moves,
            Lang::Interp => true,
            Lang::Glsl | Lang::Wgsl => false,
        }
    }
    /// Whether an instruction may have cooperative matrices among its operands and results. `first` is the type of its first operand.
    pub fn takes_coop_mat(&self, op: Op, first: Option<Type>) -> bool {
        // An array or a struct of such matrices is like any other.
        let is_part = match op {
            Op::Elem | Op::WithElem => matches!(first, Some(Type::CoopMat { .. })),
            op => op == Op::Splat,
        };
        op.takes_whole_matrix() && !is_part || self.computes_coop_mat(op)
    }
    /// Whether values can be tensor layouts and views.
    pub fn has_tensors(&self) -> bool {
        matches!(self.lang, Lang::Spirv | Lang::Interp)
    }
    /// Whether matrices of the scalar type exist. Others become arrays of their rows.
    pub fn has_matrix(&self, s: Scalar, rows: u8, cols: u8) -> bool {
        match self.lang {
            Lang::Interp | Lang::Hlsl | Lang::Dxil => true,
            Lang::Glsl | Lang::Spirv => {
                matches!(s, Scalar::F16 | Scalar::F32 | Scalar::F64) && rows > 1 && cols > 1
            }
            Lang::Metal | Lang::Wgsl => {
                matches!(s, Scalar::F16 | Scalar::F32) && rows > 1 && cols > 1
            }
        }
    }
}
