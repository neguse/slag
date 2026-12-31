//! The instructions.
//!
//! The comment of an instruction is its definition. Emitters, the interpreter and the passes all follow it.
//! "Elementwise" means that scalars, vectors, matrices, cooperative vectors and cooperative matrices of one shape are allowed, and that all operands have the shape of the result.
//! Lowering repeats a scalar with `splat` where the source mixes a scalar with a vector.

use crate::types::{TexShape, Texture};

/// What an instruction does besides computing its results.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Effect {
    /// Nothing. It can be removed when unused, repeated and moved.
    Pure,
    /// Reads memory. It can be removed when unused, but not moved across a write.
    Reads,
    /// Writes memory or is visible in another way. It has to stay where it is.
    Writes,
    /// Depends on neighbouring threads, so it cannot move into or out of a branch.
    Cross,
    /// Contains regions or ends one.
    Control,
}

macro_rules! ops {
    ($($(#[$m:meta])* $id:ident $name:literal $effect:ident;)*) => {
        #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
        #[repr(u16)]
        pub enum Op { $($(#[$m])* $id),* }
        impl Op {
            pub const ALL: &'static [Op] = &[$(Op::$id),*];
            pub fn name(self) -> &'static str {
                match self { $(Op::$id => $name),* }
            }
            pub fn effect(self) -> Effect {
                match self { $(Op::$id => Effect::$effect),* }
            }
            pub fn from_name(name: &str) -> Option<Op> {
                match name { $($name => Some(Op::$id),)* _ => None }
            }
        }
    };
}

ops! {
    // Control. `data` of the four jumps is the instruction they leave or repeat.

    /// Runs its region once. `break` leaves it early and gives the results.
    Block "block" Control;
    /// Region 0 is the body, region 1 the part that runs before every repetition.
    /// The arguments are the first values of the parameters of region 0.
    /// `continue` goes to region 1 and gives its parameters. `next`, at the end of region 1, repeats with new parameters of region 0.
    /// Region 1 also sees the parameters of region 0, but nothing else from it.
    /// `break` in either region ends the loop and gives the results.
    /// `data` says how often it runs at most, as [`crate::flags::FORCE_UNROLL`] explains.
    Loop "loop" Control;
    /// Argument: a scalar `bool`. Region 0 runs when it is true, region 1 otherwise. `break` gives the results.
    If "if" Control;
    /// Argument: a scalar integer. `data` is the first entry in [`crate::Body::cases`]; there is one entry for each region.
    Switch "switch" Control;
    /// Leaves the block, loop, `if` or `switch` named by `data`. The arguments become its results.
    Break "break" Control;
    Continue "continue" Control;
    Next "next" Control;
    /// Ends a case and goes on with the next region of the same `switch`.
    Fallthrough "fallthrough" Control;
    /// Argument: the result of the function, if it has one.
    Return "return" Control;
    /// The end of a region that execution never reaches.
    Unreachable "unreachable" Control;
    /// Fragment shaders only. The pixel is not written, and later writes to memory do nothing. Execution goes on for derivatives.
    Discard "discard" Writes;
    /// `[] -> bool`. Whether the pixel only runs for the derivatives of its neighbours, because the primitive does not cover it or it was discarded before.
    IsHelper "is_helper" Reads;

    // Memory. The type of a pointer names its space.

    /// A variable with undefined content. Result: `ptr<local, T>`. `data` is the name of the source variable.
    Var "var" Writes;
    /// Memory for a new object of a class, with undefined content. Result: a pointer of the source, which never is null.
    /// Only a CPU has it.
    Alloc "alloc" Writes;
    /// `[ptr] -> T`. `data` is a [`MemoryUse`].
    Load "load" Reads;
    /// `[ptr, value]`. `data` is a [`MemoryUse`].
    Store "store" Writes;
    /// `[ptr to struct] -> ptr to field`. `data` is the field.
    FieldPtr "field_ptr" Pure;
    /// `[ptr to array, vector or matrix, index] -> ptr to element, component or row`
    ElemPtr "elem_ptr" Pure;
    /// `[ptr to vector, value]`. Writes only the components of the mask in `data`, in its order.
    StoreSwizzle "store_swizzle" Writes;

    // What a debugger shows. Only outputs that describe variables get these, from passes that turn a `var` with [`crate::flags::SHOWN`] into values.

    /// A variable of the source that has no memory of its own. The result stands for it in [`Op::Tell`] and has its type.
    /// `data` is the name, and the place of the instruction is that of the declaration.
    Shown "shown" Pure;
    /// `[shown, value or ptr, indices…]`. From here on the variable has this value, or lies in this local memory.
    /// The indices are constants that lead to the part that is meant, through fields, elements and rows.
    Tell "tell" Writes;

    // Building and taking apart.

    /// Struct: the fields. Array or cooperative vector: the elements. Matrix: the rows.
    /// Tuple or pack: the elements, where a pack among the operands stands for all of its elements.
    /// Vector: scalars and vectors whose components, in order, fill the result.
    Make "make" Pure;
    /// `[scalar] -> vector, matrix, cooperative vector or cooperative matrix`, or `[element] -> array`. Every element of the result is the operand.
    Splat "splat" Pure;
    /// `[struct] -> field`. `data` is the field. For a pack it is the entry of the type, which can be a pack itself.
    Field "field" Pure;
    /// `[array, vector, matrix, cooperative vector or cooperative matrix, index] -> element, component or row`. The index may be any integer value.
    /// An index out of range gives an undefined value. Of a cooperative matrix, only the numbers that this thread holds have one.
    Elem "elem" Pure;
    /// `[struct, value] -> struct` with field `data` replaced.
    WithField "with_field" Pure;
    /// `[array, vector or matrix, index, value] -> same type` with one element replaced.
    WithElem "with_elem" Pure;
    /// `[vector or scalar] -> vector or scalar`. `data` is a [`Swizzle`].
    Swizzle "swizzle" Pure;
    /// `[vector, value] -> vector` with the components of the mask in `data` replaced.
    WithSwizzle "with_swizzle" Pure;

    // Conversions.

    /// Converts numbers, elementwise. Integers are cut, or extended by the sign of the source type.
    /// Floats become integers by dropping the fraction. A number becomes `bool` by comparing with zero, and `bool` becomes 0 or 1.
    /// Between matrices that differ only in their order in memory it does nothing. Between cooperative matrices it can also change what they are for.
    /// In generic functions a vector can become a longer or shorter one. Expansion cuts it or fills it with zeros.
    /// A sampler can stand for one of the other kind until it is known which kind the program uses.
    Cast "cast" Pure;
    /// The same bits as another type of equal total size: scalars and vectors only.
    BitCast "bitcast" Pure;
    /// `[pointer of the source] -> uint64_t`. Such a pointer leads to the memory of the device or to `groupshared` variables.
    PtrToInt "ptr_to_int" Pure;
    /// `[uint64_t] -> pointer of the source`
    IntToPtr "int_to_ptr" Pure;
    /// `[ptr] -> pointer of the source`, to another type or to a place that had no such pointer so far.
    /// Only a CPU has an address for every place. On other targets a pass replaces what is not in the memory of the device.
    PtrCast "ptr_cast" Pure;
    /// `[pointer of the source, integer] -> the same pointer` moved by that many elements.
    PtrOffset "ptr_offset" Pure;

    // Values of interface types. Expansion replaces all of them, because only it knows which types there are.

    /// `[value] -> dyn I`. `data` is the proof that the type of the value conforms to `I`.
    MakeDyn "make_dyn" Pure;
    /// `[dyn I] -> opened`. The value inside, whose type is the [`crate::Term::Opened`] of the result.
    /// Everything whose type has this number uses the value that was opened last under it.
    OpenDyn "open_dyn" Pure;
    /// `[dyn I] -> bool`. Whether the value inside has the type `data`.
    IsDyn "is_dyn" Pure;
    /// `[value] -> T`. The same value, or the one inside a `dyn I`, for a type that is known to be `T`.
    AsType "as_type" Pure;
    /// `[integer, value] -> dyn I`. A value whose type has this number and whose bits are those of the operand.
    CreateDyn "create_dyn" Pure;
    /// `[value] -> T`. The bits of the value as another type, laid out like in a value of an interface. Bits that are missing are 0.
    Reinterpret "reinterpret" Pure;

    // Packs. Expansion replaces these as well. A pack is a struct with one field for each element, like a tuple.

    /// The type of the result is a pack. Runs its region for each element, in order, and `break` gives the element.
    Expand "expand" Control;
    /// `[pack or tuple] -> element`, the one for which the innermost `expand` around runs. With bit 0 of `data` it is the only element, and the pack must not have others. The next 15 bits say how many elements at the start do not count, and the upper half how many at the end.
    Each "each" Pure;
    /// `[pack or tuple] -> part`, the first or the last element for `data` 0 and 1, and a pack or tuple without it for 2 and 3.
    Take "take" Pure;

    // Arithmetic, elementwise. Integers wrap around.

    Neg "neg" Pure;
    Add "add" Pure;
    Sub "sub" Pure;
    Mul "mul" Pure;
    /// Integer division rounds towards zero. Division by zero is undefined for integers and follows IEEE 754 for floats.
    Div "div" Pure;
    /// The remainder with the sign of the first operand, for integers and floats.
    Rem "rem" Pure;
    BitNot "bitnot" Pure;
    BitAnd "bitand" Pure;
    BitOr "bitor" Pure;
    BitXor "bitxor" Pure;
    /// The second operand counts modulo the width.
    Shl "shl" Pure;
    /// Copies the sign for signed types and shifts in zeros for unsigned types.
    Shr "shr" Pure;
    /// Logical operations on `bool`, elementwise. Both operands are already computed.
    Not "not" Pure;
    And "and" Pure;
    Or "or" Pure;
    /// Comparisons give `bool` in the shape of the operands. A comparison with NaN is false, except `ne`.
    Eq "eq" Pure;
    Ne "ne" Pure;
    Lt "lt" Pure;
    Le "le" Pure;
    Gt "gt" Pure;
    Ge "ge" Pure;
    /// `[bool, a, b] -> a or b`. The condition is a scalar for any type, or a `bool` vector for vectors of its size.
    Select "select" Pure;
    /// `[bool vector] -> bool`
    Any "any" Pure;
    All "all" Pure;

    // Mathematics, elementwise on floats unless stated.

    /// Floats and signed integers.
    Abs "abs" Pure;
    /// Floats and signed integers. Gives -1, 0 or 1 in the type of the operand.
    Sign "sign" Pure;
    Floor "floor" Pure;
    Ceil "ceil" Pure;
    /// Halfway cases go to the even neighbour.
    Round "round" Pure;
    Trunc "trunc" Pure;
    /// `x - floor(x)`
    Frac "frac" Pure;
    Sqrt "sqrt" Pure;
    RSqrt "rsqrt" Pure;
    Rcp "rcp" Pure;
    Exp "exp" Pure;
    Exp2 "exp2" Pure;
    Exp10 "exp10" Pure;
    Log "log" Pure;
    Log2 "log2" Pure;
    Log10 "log10" Pure;
    Sin "sin" Pure;
    Cos "cos" Pure;
    Tan "tan" Pure;
    Asin "asin" Pure;
    Acos "acos" Pure;
    Atan "atan" Pure;
    Sinh "sinh" Pure;
    Cosh "cosh" Pure;
    Tanh "tanh" Pure;
    Asinh "asinh" Pure;
    Acosh "acosh" Pure;
    Atanh "atanh" Pure;
    /// `[x] -> 1 / cosh(x)^2`, the derivative of `tanh`, in code that has not got its arguments yet.
    /// The derivative of that quotient has no value where the square is too large for the type, so this has a rule of its own.
    TanhSlope "tanh_slope" Pure;
    Degrees "degrees" Pure;
    Radians "radians" Pure;
    /// Clamps to 0 and 1.
    Saturate "saturate" Pure;
    IsNan "isnan" Pure;
    IsInf "isinf" Pure;
    IsFinite "isfinite" Pure;
    Pow "pow" Pure;
    Atan2 "atan2" Pure;
    /// Floats and integers.
    Min "min" Pure;
    Max "max" Pure;
    /// `[edge, x]`: 0 when `x < edge`, otherwise 1.
    Step "step" Pure;
    /// `[x, e] -> x * 2^e`. The exponent is a float or an integer of the same shape.
    Ldexp "ldexp" Pure;
    /// `[x, low, high]`. Floats and integers.
    Clamp "clamp" Pure;
    /// `[a, b, c] -> a * b + c`, rounded once or twice as the target prefers. Floats and integers.
    Mad "mad" Pure;
    /// `[a, b, c] -> a * b + c`, rounded once.
    Fma "fma" Pure;
    /// `[a, b, t] -> a + (b - a) * t`
    Lerp "lerp" Pure;
    /// `[low, high, x]`
    SmoothStep "smoothstep" Pure;
    /// `[x] -> fraction, whole part`, both with the sign of `x`. Two results.
    Modf "modf" Pure;
    /// `[x] -> mantissa in [0.5, 1), exponent`. Two results, the second a signed 32-bit integer in the same shape.
    Frexp "frexp" Pure;

    // Geometry. Vectors of floats; a scalar counts as a vector of one component.

    /// Floats and integers. `[a, b] -> scalar`
    Dot "dot" Pure;
    Cross "cross" Pure;
    Length "length" Pure;
    Distance "distance" Pure;
    Normalize "normalize" Pure;
    /// `[incident, normal]`
    Reflect "reflect" Pure;
    /// `[incident, normal, eta]`, eta a scalar.
    Refract "refract" Pure;
    /// `[n, i, ng]`
    FaceForward "faceforward" Pure;
    /// Products of matrices and vectors as the source language defines them.
    /// `[matrix R x C, vector C] -> vector R`, `[vector R, matrix R x C] -> vector C`, `[matrix R x K, matrix K x C] -> matrix R x C`.
    MatMul "matmul" Pure;
    /// `[matrix R x C] -> matrix C x R`
    Transpose "transpose" Pure;
    Determinant "determinant" Pure;
    Inverse "inverse" Pure;

    // Bits, elementwise on integers.

    CountBits "countbits" Pure;
    ReverseBits "reversebits" Pure;
    /// Position of the highest set bit, or for negative signed values of the highest clear bit, counted from the lowest. All ones if there is none.
    FirstBitHigh "firstbithigh" Pure;
    /// Position of the lowest set bit. All ones if there is none.
    FirstBitLow "firstbitlow" Pure;
    /// `[value, offset, count]`. Signed types extend the sign.
    BitFieldExtract "bitfield_extract" Pure;
    /// `[base, insert, offset, count]`
    BitFieldInsert "bitfield_insert" Pure;
    /// `[float] -> uint` holding a 16-bit float in the low half.
    F32ToF16 "f32tof16" Pure;
    F16ToF32 "f16tof32" Pure;
    /// `[a, b] -> low half, high half` of the product. Two results.
    MulWide "mul_wide" Pure;
    /// Packing of small vectors into one integer. `data` is a [`Packing`].
    Pack "pack" Pure;
    Unpack "unpack" Pure;

    // Differences between neighbouring pixels, elementwise. `data` is a [`Precision`].

    Ddx "ddx" Cross;
    Ddy "ddy" Cross;
    Fwidth "fwidth" Cross;

    // Textures. A coordinate is a scalar or a vector and ends with the array index, as a float, when the texture is an array.

    /// `[texture, sampler, coordinate, reference, bias | level | dx, dy, offset, min level]` in this order, each only when present.
    /// A combined texture has no sampler. `data` is a [`Sample`]. With `status` there is a second result.
    TexSample "tex_sample" Cross;
    /// `[texture, sampler, coordinate, reference, offset]`, each only when present, or four offsets. `data` is a [`Sample`]. Gives four components.
    TexGather "tex_gather" Reads;
    /// `[texture, integer coordinate, level or sample, offset]`. `data` is a [`Sample`].
    /// The level is present for textures with mip levels, the sample for multisampled ones, neither for storage images and buffers.
    /// The result is the element of the texture. For a storage texture it can also be all four components of the texel.
    TexLoad "tex_load" Reads;
    /// `[storage texture, integer coordinate, sample, value]`, where the value is an element or all four components of the texel.
    /// Only a multisampled texture has a sample.
    TexStore "tex_store" Writes;
    /// `[texture, level] -> uint size, one component for each dimension, then the number of layers`. The level is optional.
    TexSize "tex_size" Pure;
    TexLevels "tex_levels" Pure;
    TexSamples "tex_samples" Pure;
    /// `[texture, sample] -> float2`, the place of a sample seen from the middle of the pixel. Only Direct3D has it.
    TexSamplePosition "tex_sample_position" Pure;
    /// `[subpass input, sample]`, where the sample is there only when each pixel has several.
    SubpassLoad "subpass_load" Pure;
    /// `[status]` of a load or sample: whether all of its texels were in memory.
    Resident "resident" Pure;
    /// `[buffer, index]` gives an element and its status. The index counts bytes for a raw buffer.
    BufLoadStatus "buf_load_status" Reads;
    /// Notes in `[feedback texture, texture, sampler, coord, …]` what a sample would read. [`Sample`] says what follows, as for `tex_sample`.
    TexFeedback "tex_feedback" Writes;
    /// The texels that a sample would read: `[texture, sampler, coord, …, granularity, coarse]`.
    /// The results are whether they are in one level, the anchor, the offset, the mask, the level and the granularity.
    TexFootprint "tex_footprint" Cross;
    /// `[texture, sampler, coordinate] -> float`. `data` 0 clamps the level to those that exist, 1 does not.
    TexLod "tex_lod" Cross;
    /// `[storage texture, integer coordinate, sample, value, compare] -> old value`. `data` is an [`Atomic`], and the sample is there as for `tex_store`.
    TexAtomic "tex_atomic" Writes;
    /// `[texture, sampler] -> texture that brings its own sampler`
    TexCombine "tex_combine" Pure;
    /// `[texture with its own sampler] -> texture` or the sampler, as the type of the result says.
    TexPart "tex_part" Pure;
    /// `[uint2] -> acceleration structure` whose address in the memory of the device has these halves, the lower one first.
    /// `[uint64] -> any other resource` for which the device itself has given out this number.
    ResourceAt "resource_at" Pure;
    /// `[untyped resource] -> resource` of the type that the program says.
    ResourceAs "resource_as" Pure;

    /// `[uint2] -> resource` that a number of the host names. The second component is that of the sampler if the resource has one of its own.
    /// Such a resource can already be a struct of its parts.
    Descriptor "descriptor" Reads;
    /// `[constant uint] -> array of resources without a length`, all descriptors of a type that have this binding.
    /// Here, too, a resource can already be a struct of its parts.
    DescriptorHeap "descriptor_heap" Pure;

    // Buffers.

    /// `[constant buffer or parameter block] -> ptr<uniform, T>`, `[structured buffer with a single element] -> ptr<storage, T>`
    ConstPtr "const_ptr" Pure;
    /// `[structured buffer, index] -> ptr<storage, T>`
    BufPtr "buf_ptr" Pure;
    /// `[structured buffer] -> uint` number of elements, `[raw buffer] -> uint` number of bytes.
    BufLen "buf_len" Pure;
    /// `[structured buffer] -> uint` number of bytes from one element to the next.
    BufStride "buf_stride" Pure;
    /// `[structured buffer] -> uint`. Adds `data`, as a signed number, to the hidden counter.
    /// Gives the value before an increment and the value after a decrement.
    BufCount "buf_count" Writes;
    /// `[append buffer, value]`
    BufAppend "buf_append" Writes;
    /// `[consume buffer] -> value`
    BufConsume "buf_consume" Writes;
    /// `[raw buffer, byte offset] -> T`. `data` is the alignment that the source promises, or 0.
    ByteLoad "byte_load" Reads;
    /// `[raw buffer, byte offset, value]`
    ByteStore "byte_store" Writes;
    /// `[raw buffer, byte offset] -> ptr<storage, T>` for atomics on raw buffers. T is a 32- or 64-bit scalar.
    BytePtr "byte_ptr" Pure;

    // Cooperative vectors and memory. A place is a raw or structured buffer or an address, and an offset counts bytes from there.
    // The numbers lie next to each other. What the elements of a buffer are does not matter.

    /// `[place, offset] -> coopvec<T, N>`. `data` is a [`MemoryUse`].
    CoopLoad "coop_load" Reads;
    /// `[place, offset, vector]`. `data` is a [`MemoryUse`].
    CoopStore "coop_store" Writes;
    /// The product of a matrix in memory and a vector:
    /// `[input, kind of the input, matrix, offset, kind, columns, order, transposed, stride] -> coopvec<T, rows>`, and
    /// `[bias, offset, kind]` for a vector in memory that is added to the product.
    /// A kind is a [`crate::Component`] and the order a [`crate::MatrixOrder`]. They have to be constants, like the columns and whether the matrix is transposed.
    /// [`crate::coop::mul`] has the numbers of the operands.
    CoopMul "coop_mul" Reads;
    /// `[matrix, offset, a, b, kind, order, stride]` adds the products of the elements of `a` (rows) and `b` (columns) to a matrix in memory.
    CoopOuter "coop_outer_product" Writes;
    /// `[place, offset, vector]` adds each element to the number in memory.
    CoopSum "coop_reduce_sum" Writes;

    // Cooperative matrices. All threads of the scope of a matrix run these instructions together, with the same places and numbers.
    // An `element` and a `stride` count elements of the place, or numbers of the matrix where the place is a raw buffer.
    // The passes for Direct3D let them count numbers of the matrix everywhere.
    // An `order` is a [`crate::MatrixOrder`], of which only the first two are possible, and has to be a constant.

    /// `[place, element, stride, order] -> coopmat`. `data` is a [`MemoryUse`].
    CoopMatLoad "coop_mat_load" Cross;
    /// `[place, element, stride, order, coopmat]`. `data` is a [`MemoryUse`].
    CoopMatStore "coop_mat_store" Writes;
    /// `[left, right, sum] -> left * right + sum`. With 1 in `data`, integers stop at the ends of the range of the result.
    CoopMatMulAdd "coop_mat_mul_add" Cross;
    /// `[coopmat] -> uint`. How many numbers of such a matrix each thread holds. The value does not matter.
    CoopMatLength "coop_mat_length" Pure;
    /// `[coopmat] -> coopmat` with rows and columns exchanged, for the second factor of a product.
    CoopMatTranspose "coop_mat_transpose" Cross;
    /// `[coopmat, what is combined]`. `data` is a function of two numbers, and the constant says which of them it combines: [`crate::coop::reduce`].
    /// The result has the same number everywhere where the same ones are combined.
    CoopMatReduce "coop_mat_reduce" Cross;
    /// `[coopmat, others] -> coopmat`. `data` is a function, which gets the row, the column and the number of the matrix there.
    /// Of another matrix with the same rows and columns it gets the number there too, and of any other operand the whole value.
    CoopMatMap "coop_mat_map" Writes;
    /// `[coopmat, row, column] -> number`, whichever thread holds it. Only the interpreter has this.
    CoopMatElem "coop_mat_elem" Cross;
    /// `[coopmat, index] -> uint2`: the row and column of a number that this thread holds. Only the interpreter has this.
    CoopMatPlace "coop_mat_place" Pure;
    /// `[] -> tensor layout or view`, with blocks of one element, nothing clipped, and 0 for everything else.
    TensorNew "tensor_new" Pure;
    /// `[tensor layout or view, numbers] -> the same with other numbers`. `data` is a [`crate::TensorPart`].
    TensorSet "tensor_set" Pure;
    /// `[place, element, coopmat, layout] -> coopmat`, and a view after the layout if there is one.
    /// The operand has the numbers that the view leaves out.
    TensorLoad "tensor_load" Cross;
    /// The same, where `data` is a function that makes each number.
    /// It gets a pointer to the block, the number of the block in each dimension, and the place within the block.
    TensorDecode "tensor_decode" Writes;
    /// `[place, element, coopmat, layout]`, and a view after the layout if there is one.
    TensorStore "tensor_store" Writes;
    /// `[layout, row, column, columns] -> element, kind, block, place in the block, outside` for one number of a matrix. A view can follow the layout.
    /// With the kind 0 the block starts at the element, with 1 `outside` is the number to use, and with 2 the view leaves the number out. Only the interpreter has this.
    TensorPlace "tensor_place" Pure;

    // Threads.

    /// `[ptr, value, compare] -> old value`. `data` is an [`Atomic`]. The compare value is present only for compare-exchange.
    Atomic "atomic" Writes;
    /// `data` is a [`Barrier`].
    Barrier "barrier" Writes;
    /// Operations over the threads of a wave or a quad. `data` is a [`Wave`].
    Wave "wave" Cross;
    /// A value that the hardware defines and that is not a parameter of the entry point. `data` is a [`crate::System`].
    SystemValue "system_value" Pure;
    /// An input of a fragment shader, computed for another place than the pixel: `[value, place]`. `data` is an [`Attribute`].
    /// The value has to be an input itself. Targets that keep inputs in globals take the address of the global in its place.
    Attribute "attribute" Pure;
    /// The samples that each pixel of the render target has.
    TargetSamples "target_samples" Pure;
    /// `[index of a sample] -> float2`, counted from the centre of the pixel.
    SamplePosition "sample_position" Pure;
    /// Time that goes on while threads run: two halves of 32 bits, or one number of 64. `data` is the [`Scope`] in which all threads see the same clock.
    Clock "clock" Writes;
    /// The start (`data` 0) and the end (1) of the code that threads of the same pixel run one after the other.
    Interlock "interlock" Writes;
    /// The stage gives a vertex: `[outlet, value]`. Where outputs are globals, the program has stored them before, and there are no operands.
    EmitVertex "emit_vertex" Writes;
    /// The next vertex starts a new strip: `[outlet]`, or nothing where outputs are globals.
    EndStrip "end_strip" Writes;
    /// `[outlet, index] -> address` of a vertex or a primitive of a mesh.
    OutletPtr "outlet_ptr" Pure;
    /// `[outlet, index, value]` gives a vertex or primitive of a mesh as a whole, where it has no address.
    OutletSet "outlet_set" Writes;
    /// `[vertices, primitives]` that the mesh has.
    MeshCounts "mesh_counts" Writes;
    /// `[x, y, z, address of the payload]` starts groups of mesh shaders and ends the program.
    DispatchMesh "dispatch_mesh" Writes;
    /// Rounds the factors of tessellation as the hardware does. `data` is a [`TessFactors`].
    TessFactors "tess_factors" Pure;
    /// One step of a search for what a ray hits. `data` is a [`crate::RayStep`].
    /// The state is in a variable whose type is the query, and only these two instructions use what is in it.
    RayQuery "ray_query" Writes;
    /// `[address of the query] -> value`. `data` is a [`crate::RayValue`], with [`crate::rays::COMMITTED`] for the closest hit so far.
    RayQueryGet "ray_query_get" Reads;
    /// Makes a hit object, or uses one. `data` is a [`crate::HitStep`].
    /// The hit is in a variable, and only these instructions and [`Op::ReorderThread`] use what is in it.
    HitObject "hit_object" Writes;
    /// `[address of the hit] -> value`. `data` is a [`crate::RayValue`]. [`crate::RayValue::RootConstant`] has one more operand.
    HitObjectGet "hit_object_get" Reads;
    /// `[address of a hit]`, or `[hint, number of its bits that count]`, or all three.
    /// The device may put threads together that will do similar work. The thread can be another one afterwards.
    ReorderThread "reorder_thread" Writes;
    /// `[acceleration structure, flags, mask, offset and stride of the records with the shaders of the hit, number of the miss shader,
    /// origin, smallest distance, direction, largest distance, address of the payload]`, and the time of the ray if it has one.
    /// Runs the shaders of what the ray hits. All of them see the payload, and it holds what they have left.
    TraceRay "trace_ray" Writes;
    /// `[number of the shader, address of the data]`. Runs a callable shader.
    CallShader "call_shader" Writes;
    /// `[number] -> address` of the variable with this number among those that a source of GLSL exchanges with the other stages. `data` is a [`crate::Space`].
    /// The type of the address says nothing about the variable. The passes replace all of these by the variables.
    Exchanged "exchanged" Pure;
    /// `[distance, kind, attributes] -> bool`. An intersection shader has found a hit. Gives whether it counts, and then [`crate::RayValue::Distance`] is this one.
    /// Where attributes are a variable of their own, the target stores them there before and gives only the first two operands.
    ReportHit "report_hit" Writes;
    /// Ends an any-hit shader. `data` is a [`crate::HitEnd`]. What comes after it never runs, also not in the functions that called this one.
    EndHit "end_hit" Writes;
    /// `[] -> value` for the ray and the hit for which a shader runs. `data` is a [`crate::RayValue`].
    RayGet "ray_get" Reads;
    /// `[records, index] -> ptr<record, T>`. Where there is only one record, the index is 0.
    NodeRecord "node_record" Pure;
    /// `[records that the node has received] -> uint`
    NodeCount "node_count" Reads;
    /// `[array of nodes, index] -> node`
    NodeElem "node_elem" Pure;
    /// `[node] -> bool`. Whether the graph has the node.
    NodeIsValid "node_is_valid" Pure;
    /// `[node, count] -> records` for that node, which are new and undefined. The type of the result says whether a thread or a group gets them.
    /// All threads of a group take part, also those that want none.
    NodeAllocate "node_allocate" Writes;
    /// `[node, count]` sends records without content. `data` 0 counts for each thread, 1 once for the group.
    NodeIncrement "node_increment" Writes;
    /// `[records]`, or `[node]` where the records have no content. They are on their way, and nobody writes to them any more.
    NodeComplete "node_complete" Writes;
    /// `[memory, what it waits for]`, two constants whose bits are those of [`crate::nodes::memory`] and [`crate::nodes::waits`].
    MemoryBarrier "memory_barrier" Writes;
    /// `[address] -> value` that all threads of a group get at the same time. It waits for them like a barrier.
    UniformLoad "uniform_load" Cross;

    // Others.

    /// `data` is the [`Callee`](crate::Phase::Callee).
    Call "call" Writes;
    /// The instructions of a `spirv_asm` block. `data` is their text, as a [`crate::spirv::Block`] writes it, which counts the arguments from 0.
    /// An argument is a value, or the address of a place, or for a type the `undef` of that type.
    /// Only the emitter of SPIR-V and the interpreter know what they do. For everyone else they read and write everything.
    Asm "asm" Writes;
    /// Text in the language of the target that the program gives for a call. `data` is a [`crate::Native`], which says what the operands are.
    /// An argument is a value, or the address of a place, or for a type the `undef` of that type.
    /// Only the emitters of text know what it does. For everyone else it reads and writes everything.
    Native "native" Writes;
    /// The same, when the program promises that nothing but the result comes from it, so that nobody misses it without that.
    NativeRead "native_read" Reads;
    /// `[text]` that the file needs before its code. `data` is a [`crate::Header`]. Nothing happens when it is reached.
    Header "header" Writes;
    /// `[format string, values]`
    Printf "printf" Writes;
    /// `[format string, values]`, or nothing at all. The program ends with a message.
    Abort "abort" Writes;
    /// A debugger stops here. Without one, nothing happens.
    DebugBreak "debug_break" Writes;
    /// `[string] -> int` by which the host finds the text again. Targets need a text that is known when compiling.
    StringHash "string_hash" Pure;
    /// The host is told that a value it chose is not uniform across threads: `[index] -> index`.
    NonUniform "nonuniform" Pure;
}

/// Up to four component numbers, in order.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Swizzle(pub u32);

impl Swizzle {
    pub fn new(components: &[u32]) -> Swizzle {
        let mut bits = (components.len() as u32) << 8;
        for (i, c) in components.iter().enumerate() {
            bits |= (c & 3) << (2 * i);
        }
        Swizzle(bits)
    }
    pub fn len(self) -> usize {
        (self.0 >> 8) as usize
    }
    pub fn is_empty(self) -> bool {
        self.len() == 0
    }
    pub fn get(self, i: usize) -> u32 {
        self.0 >> (2 * i) & 3
    }
    pub fn iter(self) -> impl Iterator<Item = u32> {
        (0..self.len()).map(move |i| self.get(i))
    }
    /// Whether no component appears twice, which a mask for writing has to guarantee.
    pub fn is_distinct(self) -> bool {
        let mut seen = 0u32;
        self.iter().all(|c| {
            let new = seen & (1 << c) == 0;
            seen |= 1 << c;
            new
        })
    }
}

/// How finely differences between pixels are computed.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(u32)]
pub enum Precision {
    Any = 0,
    Coarse = 1,
    Fine = 2,
}

impl Precision {
    pub fn from_bits(b: u32) -> Precision {
        match b {
            1 => Precision::Coarse,
            2 => Precision::Fine,
            _ => Precision::Any,
        }
    }
}

/// Which level a sample comes from.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(u32)]
pub enum Level {
    /// Computed from the neighbouring pixels.
    Implicit = 0,
    /// Computed, plus a bias operand.
    Bias = 1,
    /// Given by an operand.
    Explicit = 2,
    /// Computed from two operands with the derivatives of the coordinate.
    Gradient = 3,
    /// Level zero, without an operand.
    Zero = 4,
}

/// The operands that a texture instruction has.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Sample {
    pub level: Level,
    /// There is a reference value, and the result is the outcome of comparing with it.
    pub compare: bool,
    pub offset: bool,
    /// There is a smallest level to use.
    pub min_level: bool,
    /// The second result says whether all texels were resident.
    pub status: bool,
    /// The component a gather reads.
    pub component: u8,
    /// A gather has four separate offsets.
    pub offsets: bool,
}

impl Sample {
    /// How far every device can move the place at which it samples or loads.
    pub const OFFSETS: core::ops::RangeInclusive<i32> = -8..=7;
    pub const PLAIN: Sample = Sample {
        level: Level::Implicit,
        compare: false,
        offset: false,
        min_level: false,
        status: false,
        component: 0,
        offsets: false,
    };
    /// Whether GLSL has this comparison only with `GL_EXT_texture_shadow_lod`.
    pub fn needs_shadow_lod(self, t: &Texture) -> bool {
        let many = t.array && t.shape != TexShape::D1;
        self.compare
            && match self.level {
                Level::Bias => many,
                Level::Explicit | Level::Zero => many || t.shape == TexShape::Cube,
                Level::Implicit | Level::Gradient => false,
            }
    }
    pub fn to_bits(self) -> u32 {
        self.level as u32
            | (self.compare as u32) << 3
            | (self.offset as u32) << 4
            | (self.min_level as u32) << 5
            | (self.status as u32) << 6
            | (self.component as u32 & 3) << 7
            | (self.offsets as u32) << 9
    }
    pub fn from_bits(b: u32) -> Sample {
        Sample {
            level: match b & 7 {
                1 => Level::Bias,
                2 => Level::Explicit,
                3 => Level::Gradient,
                4 => Level::Zero,
                _ => Level::Implicit,
            },
            compare: b >> 3 & 1 != 0,
            offset: b >> 4 & 1 != 0,
            min_level: b >> 5 & 1 != 0,
            status: b >> 6 & 1 != 0,
            component: (b >> 7 & 3) as u8,
            offsets: b >> 9 & 1 != 0,
        }
    }
}

macro_rules! names {
    ($(#[$m:meta])* $ty:ident { $($(#[$im:meta])* $id:ident $name:literal),* $(,)? }) => {
        $(#[$m])*
        #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
        #[repr(u8)]
        pub enum $ty { $($(#[$im])* $id),* }
        impl $ty {
            pub const ALL: &'static [$ty] = &[$($ty::$id),*];
            pub fn name(self) -> &'static str {
                match self { $($ty::$id => $name),* }
            }
            pub fn from_name(s: &str) -> Option<$ty> {
                match s { $($name => Some($ty::$id),)* _ => None }
            }
            pub fn from_bits(b: u32) -> $ty {
                $ty::ALL[(b as usize & 0xff).min($ty::ALL.len() - 1)]
            }
        }
    };
}

pub(crate) use names;

names! {
    /// The functions of HLSL that round the factors of tessellation, by their names.
    TessFactors {
        QuadAverage "ProcessQuadTessFactorsAvg",
        QuadMax "ProcessQuadTessFactorsMax",
        QuadMin "ProcessQuadTessFactorsMin",
        /// These scale the two inner factors on their own.
        Quad2Average "Process2DQuadTessFactorsAvg",
        Quad2Max "Process2DQuadTessFactorsMax",
        Quad2Min "Process2DQuadTessFactorsMin",
        TriangleAverage "ProcessTriTessFactorsAvg",
        TriangleMax "ProcessTriTessFactorsMax",
        TriangleMin "ProcessTriTessFactorsMin",
        Isoline "ProcessIsolineTessFactors",
    }
}

names! {
    /// What an atomic instruction does. Bits 8 to 15 of `data` hold a [`Scope`], and those above up to two [`Order`]s.
    Atomic {
        Load "load",
        Store "store",
        Exchange "exchange",
        CompareExchange "compare_exchange",
        Add "add",
        Sub "sub",
        And "and",
        Or "or",
        Xor "xor",
        Min "min",
        Max "max",
    }
}

names! {
    /// Where [`Op::Attribute`] computes an input.
    Attribute {
        /// The middle of the part of the pixel that the primitive covers. There is no place.
        Centroid "centroid",
        /// The place is the number of a sample.
        Sample "sample",
        /// The place has two numbers: integers count sixteenths of a pixel from its centre, and floats count pixels.
        /// With the address of the input, they are floats.
        Snapped "snapped",
        /// The place is the number of a vertex, and nothing is computed between them.
        Vertex "vertex",
    }
}

names! {
    /// How an atomic instruction orders the accesses to other memory around it.
    Order {
        Relaxed "relaxed",
        Acquire "acquire",
        Release "release",
        AcquireRelease "acquire_release",
        Sequential "sequential",
    }
}

impl Order {
    pub fn of(acquires: bool, releases: bool) -> Order {
        match (acquires, releases) {
            (false, false) => Order::Relaxed,
            (true, false) => Order::Acquire,
            (false, true) => Order::Release,
            (true, true) => Order::AcquireRelease,
        }
    }
    /// What follows in the program stays behind the instruction.
    pub fn acquires(self) -> bool {
        !matches!(self, Order::Relaxed | Order::Release)
    }
    /// What stands before the instruction in the program is done before it.
    pub fn releases(self) -> bool {
        !matches!(self, Order::Relaxed | Order::Acquire)
    }
    /// The weakest order that is as strong as both.
    pub fn with(self, other: Order) -> Order {
        if self == Order::Sequential || other == Order::Sequential {
            return Order::Sequential;
        }
        Order::of(
            self.acquires() || other.acquires(),
            self.releases() || other.releases(),
        )
    }
}

impl Atomic {
    /// How many operands the instruction has, with the address.
    /// Until the target is known, constant [`Order`]s can follow: one, or two for `CompareExchange`, the second for a comparison that fails.
    pub fn operands(self) -> usize {
        match self {
            Atomic::Load => 1,
            Atomic::CompareExchange => 3,
            _ => 2,
        }
    }
    pub fn orders(self) -> usize {
        1 + (self == Atomic::CompareExchange) as usize
    }
    /// Order `k` in the `data` of an instruction.
    pub fn order(data: u32, k: usize) -> Order {
        Order::from_bits(data >> (16 + 4 * k as u32) & 15)
    }
    pub fn with_order(data: u32, k: usize, order: Order) -> u32 {
        let at = 16 + 4 * k as u32;
        data & !(15 << at) | (order as u32) << at
    }
}

names! {
    /// The threads that an operation concerns.
    Scope {
        Device "device",
        QueueFamily "queue_family",
        Workgroup "workgroup",
        Subgroup "subgroup",
        Invocation "invocation",
    }
}

/// What a program says about a single load or store. Most say nothing, and then `data` is 0.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct MemoryUse {
    /// The address is a multiple of this power of two.
    pub align: Option<u32>,
    /// These threads see what is stored, and a load sees what they have stored.
    pub scope: Option<Scope>,
}

impl MemoryUse {
    pub fn from_bits(b: u32) -> MemoryUse {
        MemoryUse {
            align: (b & 0xff).checked_sub(1).map(|n| 1 << n.min(31)),
            scope: (b >> 8).checked_sub(1).map(Scope::from_bits),
        }
    }
    pub fn to_bits(self) -> u32 {
        let align = self.align.map_or(0, |a| a.trailing_zeros() + 1);
        align | self.scope.map_or(0, |s| s as u32 + 1) << 8
    }
    /// The same for a part of the value, a number of bytes behind its start.
    pub fn at(self, offset: u32) -> MemoryUse {
        let align = match offset {
            0 => self.align,
            n => self.align.map(|a| a.min(1 << n.trailing_zeros())),
        };
        MemoryUse { align, ..self }
    }
}

names! {
    /// How several numbers are stored in one integer. The names are those of the core library.
    Packing {
        Unorm4x8 "unorm4x8",
        Snorm4x8 "snorm4x8",
        Unorm2x16 "unorm2x16",
        Snorm2x16 "snorm2x16",
        Half2x16 "half2x16",
        Uint4x8 "uint4x8",
        Int4x8 "int4x8",
        ClampU8 "clamp_u8",
        ClampS8 "clamp_s8",
    }
}

names! {
    Wave {
        IsFirstLane "is_first_lane",
        LaneCount "lane_count",
        LaneIndex "lane_index",
        AnyTrue "any_true",
        AllTrue "all_true",
        AllEqual "all_equal",
        Ballot "ballot",
        CountTrue "count_true",
        /// An operation that combines the values of threads takes a second operand to combine fewer of them:
        /// a mask of four words with the threads of the own set, or a constant with the size of clusters of neighbours.
        Sum "sum",
        Product "product",
        Min "min",
        Max "max",
        And "and",
        Or "or",
        Xor "xor",
        PrefixSum "prefix_sum",
        PrefixProduct "prefix_product",
        PrefixCountTrue "prefix_count_true",
        PrefixMin "prefix_min",
        PrefixMax "prefix_max",
        PrefixAnd "prefix_and",
        PrefixOr "prefix_or",
        PrefixXor "prefix_xor",
        /// These count the own value too.
        InclusiveSum "inclusive_sum",
        InclusiveProduct "inclusive_product",
        InclusiveMin "inclusive_min",
        InclusiveMax "inclusive_max",
        InclusiveAnd "inclusive_and",
        InclusiveOr "inclusive_or",
        InclusiveXor "inclusive_xor",
        /// `[value] -> value` of the first thread.
        ReadFirst "read_first",
        /// `[value, lane] -> value` of that thread.
        ReadLane "read_lane",
        Shuffle "shuffle",
        /// `[value, distance] -> value` of the thread at that distance, or `[value, distance, size]` within clusters of that size.
        Rotate "rotate",
        Match "match",
        QuadReadX "quad_read_x",
        QuadReadY "quad_read_y",
        QuadReadDiagonal "quad_read_diagonal",
        QuadReadLane "quad_read_lane",
        QuadAny "quad_any",
        QuadAll "quad_all",
    }
}

/// Which threads an operation over a wave combines, and which of them count for each thread.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Combination {
    /// The instruction that combines two values.
    pub with: Op,
    pub part: Part,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Part {
    All,
    /// The threads with a lower number.
    Before,
    /// The threads with a lower number and the thread itself.
    UpTo,
}

impl Wave {
    /// Whether it is about the four threads of a quad, and not about the whole wave.
    pub fn is_of_quad(self) -> bool {
        use Wave::*;
        matches!(
            self,
            QuadReadX | QuadReadY | QuadReadDiagonal | QuadReadLane | QuadAny | QuadAll
        )
    }
    /// Whether a second operand can say that only some threads work together.
    pub fn takes_sets(self) -> bool {
        self.combination().is_some() || self == Wave::PrefixCountTrue
    }
    /// How the operation combines the values of threads, if that is what it does.
    pub fn combination(self) -> Option<Combination> {
        let (with, part) = match self {
            Wave::Sum => (Op::Add, Part::All),
            Wave::Product => (Op::Mul, Part::All),
            Wave::Min => (Op::Min, Part::All),
            Wave::Max => (Op::Max, Part::All),
            Wave::And => (Op::BitAnd, Part::All),
            Wave::Or => (Op::BitOr, Part::All),
            Wave::Xor => (Op::BitXor, Part::All),
            Wave::PrefixSum => (Op::Add, Part::Before),
            Wave::PrefixProduct => (Op::Mul, Part::Before),
            Wave::PrefixMin => (Op::Min, Part::Before),
            Wave::PrefixMax => (Op::Max, Part::Before),
            Wave::PrefixAnd => (Op::BitAnd, Part::Before),
            Wave::PrefixOr => (Op::BitOr, Part::Before),
            Wave::PrefixXor => (Op::BitXor, Part::Before),
            Wave::InclusiveSum => (Op::Add, Part::UpTo),
            Wave::InclusiveProduct => (Op::Mul, Part::UpTo),
            Wave::InclusiveMin => (Op::Min, Part::UpTo),
            Wave::InclusiveMax => (Op::Max, Part::UpTo),
            Wave::InclusiveAnd => (Op::BitAnd, Part::UpTo),
            Wave::InclusiveOr => (Op::BitOr, Part::UpTo),
            Wave::InclusiveXor => (Op::BitXor, Part::UpTo),
            _ => return None,
        };
        Some(Combination { with, part })
    }
}

/// What a barrier waits for and which memory it orders.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Barrier {
    /// Threads wait until all threads of the group have arrived.
    pub sync: bool,
    /// Only the threads of the same wave wait for each other, and only among them is memory ordered.
    pub wave: bool,
    pub shared: bool,
    pub buffers: bool,
    pub images: bool,
    /// The scope of the ordering: the device, or only the group.
    pub device: bool,
}

impl Barrier {
    pub fn to_bits(self) -> u32 {
        self.sync as u32
            | (self.shared as u32) << 1
            | (self.buffers as u32) << 2
            | (self.images as u32) << 3
            | (self.device as u32) << 4
            | (self.wave as u32) << 5
    }
    pub fn from_bits(b: u32) -> Barrier {
        Barrier {
            sync: b & 1 != 0,
            shared: b & 2 != 0,
            buffers: b & 4 != 0,
            images: b & 8 != 0,
            device: b & 16 != 0,
            wave: b & 32 != 0,
        }
    }
}

/// The number that [`Op::StringHash`] gives for a text.
pub fn string_hash(text: &str) -> u32 {
    text.bytes().fold(0u32, |h, b| {
        // Upstream reads the bytes as signed numbers.
        (b as i8 as u32).wrapping_add(h.wrapping_mul(65599))
    })
}

impl Op {
    /// Whether nothing of the shader ever runs after it.
    pub fn is_end(self) -> bool {
        matches!(
            self,
            Op::Unreachable | Op::EndHit | Op::DispatchMesh | Op::Abort
        )
    }
    /// Whether the instruction ends a region. A region has exactly one such instruction, and it is the last one.
    pub fn is_terminator(self) -> bool {
        matches!(
            self,
            Op::Break | Op::Continue | Op::Next | Op::Fallthrough | Op::Return | Op::Unreachable
        )
    }
    pub fn has_regions(self) -> bool {
        matches!(
            self,
            Op::Block | Op::Loop | Op::If | Op::Switch | Op::Expand
        )
    }
    /// Whether a compiler could compute the result with other roundings than those of the single steps.
    pub fn is_arithmetic(self) -> bool {
        use Op::*;
        matches!(
            self,
            Neg | Add
                | Sub
                | Mul
                | Div
                | Rem
                | Mad
                | Fma
                | Lerp
                | SmoothStep
                | Frac
                | Rcp
                | Degrees
                | Radians
                | Dot
                | Cross
                | Length
                | Distance
                | Normalize
                | Reflect
                | Refract
                | MatMul
                | Determinant
        )
    }
    /// Whether the result is the address of something that the operands name.
    pub fn gives_address(self) -> bool {
        matches!(
            self,
            Op::FieldPtr | Op::ElemPtr | Op::ConstPtr | Op::BufPtr | Op::BytePtr | Op::NodeRecord
        )
    }
    /// Whether a matrix or cooperative vector among the operands or results is handled as a whole.
    /// All other instructions treat it element by element, like a vector.
    pub fn takes_whole_matrix(self) -> bool {
        use Op::*;
        matches!(
            self,
            Make | Splat
                | Elem
                | WithElem
                | Field
                | WithField
                | Load
                | Store
                | Shown
                | Tell
                | Call
                | Return
                | Printf
                | Asm
                | Native
                | Break
                | Continue
                | Next
                | MatMul
                | Transpose
                | Determinant
                | Inverse
                | RayQueryGet
                | HitObjectGet
                | RayGet
                | ByteLoad
                | ByteStore
                | CoopLoad
                | CoopStore
                | CoopMul
                | CoopOuter
                | CoopSum
        ) || self.has_regions()
    }
    /// Whether it is text in the language of the target.
    pub fn is_native(self) -> bool {
        matches!(self, Op::Native | Op::NativeRead)
    }
    /// Whether only the target knows what it does.
    pub fn is_foreign(self) -> bool {
        self == Op::Asm || self.is_native()
    }
    /// Whether it works with cooperative vectors or matrices, of which it can take constants and give nothing.
    pub fn is_cooperative(self) -> bool {
        use Op::*;
        matches!(
            self,
            CoopLoad
                | CoopStore
                | CoopMul
                | CoopOuter
                | CoopSum
                | CoopMatLoad
                | CoopMatStore
                | CoopMatMulAdd
                | CoopMatLength
                | CoopMatTranspose
                | CoopMatReduce
                | CoopMatMap
                | CoopMatElem
                | CoopMatPlace
        )
    }
    /// Whether `data` is a function, which the program therefore needs.
    ///
    /// Of these, only [`Op::Call`] hands its operands to the function as they are.
    pub fn names_function(self) -> bool {
        matches!(
            self,
            Op::Call | Op::CoopMatReduce | Op::CoopMatMap | Op::TensorDecode
        )
    }
    /// Whether an unused instruction can be dropped.
    pub fn is_removable(self) -> bool {
        matches!(self.effect(), Effect::Pure | Effect::Reads | Effect::Cross)
            || matches!(self, Op::Var | Op::Alloc)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_unique_and_found_again() {
        for &op in Op::ALL {
            assert_eq!(Op::from_name(op.name()), Some(op));
        }
    }

    #[test]
    fn swizzles_keep_their_order() {
        let s = Swizzle::new(&[3, 0, 0]);
        assert!(s.iter().eq([3, 0, 0]));
        assert!(!s.is_distinct());
        assert!(Swizzle::new(&[2, 1]).is_distinct());
    }

    #[test]
    fn sample_flags_survive_packing() {
        let s = Sample {
            level: Level::Gradient,
            compare: true,
            offset: false,
            min_level: true,
            status: true,
            component: 2,
            offsets: false,
        };
        assert_eq!(Sample::from_bits(s.to_bits()), s);
    }
}
