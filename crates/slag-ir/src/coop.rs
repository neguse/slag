//! Products of cooperative vectors with matrices in memory, and cooperative matrices: how the memory holds the numbers.

use crate::op::names;
use crate::types::Scalar;

names! {
    /// What a number in memory is, or what the elements of an input stand for.
    ///
    /// The numbers and their order are those of the enum `CoopVecComponentType` of the core library.
    Component {
        E4M3 "e4m3",
        E5M2 "e5m2",
        F16 "f16",
        F32 "f32",
        F64 "f64",
        I8 "i8",
        I16 "i16",
        I32 "i32",
        I64 "i64",
        /// Four of them are in each element of the input.
        PackedI8 "packed_i8",
        U8 "u8",
        U16 "u16",
        U32 "u32",
        U64 "u64",
        /// Four of them are in each element of the input.
        PackedU8 "packed_u8",
    }
}

impl Component {
    pub fn scalar(self) -> Scalar {
        match self {
            Component::E4M3 => Scalar::E4M3,
            Component::E5M2 => Scalar::E5M2,
            Component::F16 => Scalar::F16,
            Component::F32 => Scalar::F32,
            Component::F64 => Scalar::F64,
            Component::I8 | Component::PackedI8 => Scalar::I8,
            Component::I16 => Scalar::I16,
            Component::I32 => Scalar::I32,
            Component::I64 => Scalar::I64,
            Component::U8 | Component::PackedU8 => Scalar::U8,
            Component::U16 => Scalar::U16,
            Component::U32 => Scalar::U32,
            Component::U64 => Scalar::U64,
        }
    }
    /// How many of them one element of an input holds.
    pub fn packed(self) -> u32 {
        match self {
            Component::PackedI8 | Component::PackedU8 => 4,
            _ => 1,
        }
    }
}

names! {
    /// The order of the numbers of a matrix in memory. The numbers are those of `CoopVecMatrixLayout` of the core library.
    MatrixOrder {
        Rows "rows",
        Columns "columns",
        /// What the device reads fastest. Only it knows the order.
        Inference "inference",
        /// What the device adds to fastest.
        Training "training",
    }
}

names! {
    /// A matrix in memory, by what a target has to be able to do with it.
    MatrixPlace {
        /// It is multiplied and lies in a buffer that the shader does not write.
        ReadOnly "read_only",
        /// It is multiplied and lies in a buffer that the shader can write.
        Writable "writable",
        /// It is multiplied and has fewer than 4 or more than 128 columns.
        AnyWidth "any_width",
        /// An outer product is added to it, and its numbers are in the order [`MatrixOrder::Training`].
        Training "training",
        /// The same with another order.
        Ordered "ordered",
    }
}

names! {
    /// What a cooperative matrix is for. The numbers are those of `CoopMatMatrixUse` of the core library.
    MatrixUse {
        /// The first factor of a product.
        Left "left",
        /// The second one.
        Right "right",
        /// What a product is added to, and any other matrix.
        Sum "sum",
    }
}

/// The most dimensions that a tensor can have.
pub const TENSOR_DIMS: usize = 5;

names! {
    /// What a load finds outside of a tensor. Stores there do nothing. The numbers are those of `CoopMatClampMode` of the core library.
    TensorClamp {
        Undefined "undefined",
        /// The number that [`TensorPart::ClampValue`] sets.
        Constant "constant",
        Edge "edge",
        Repeat "repeat",
        Mirror "mirror",
    }
}

names! {
    /// What [`crate::Op::TensorSet`] sets, and with how many numbers.
    TensorPart {
        /// The size of each dimension. The part becomes the whole tensor and the strides those of a tensor without gaps.
        Dimension "dimension",
        /// The distance between neighbours in each dimension, in blocks.
        Stride "stride",
        /// For each dimension, how far the part moves on, and its size.
        Slice "slice",
        /// One number, as bits.
        ClampValue "clamp_value",
        /// The size of a block in each dimension. A block has one place in memory.
        BlockSize "block_size",
        /// The rows and columns of the matrix that are read or written: the first row, their number, and the same for columns.
        Clip "clip",
    }
}

impl TensorPart {
    /// The numbers that follow the layout or view with this many dimensions.
    pub fn count(self, dims: u8) -> usize {
        match self {
            TensorPart::Dimension | TensorPart::Stride | TensorPart::BlockSize => dims as usize,
            TensorPart::Slice => 2 * dims as usize,
            TensorPart::ClampValue => 1,
            TensorPart::Clip => 4,
        }
    }
    /// Whether it belongs to a view. The others, and the first two as well, belong to a layout.
    pub fn is_of_view(self) -> bool {
        matches!(
            self,
            TensorPart::Dimension | TensorPart::Stride | TensorPart::Clip
        )
    }
}

/// The numbers that [`crate::Op::CoopMatReduce`] combines into one. The bits are those of SPIR-V.
pub mod reduce {
    /// Those of a row.
    pub const ROW: u32 = 1;
    /// Those of a column. With [`ROW`], all of the matrix.
    pub const COLUMN: u32 = 2;
    /// Squares of four, whose first row and column have even numbers.
    pub const SQUARE: u32 = 4;
}

/// What the place of a cooperative matrix in a buffer is a multiple of, in bytes. `first` is the place if it is known.
///
/// Drivers may load a matrix faster from a place with more of them, but nobody else checks that the number is true.
pub fn alignment(first: Option<u64>, rows: u32, cols: u32, bytes: u32) -> u32 {
    const LEAST: u32 = 4;
    const MOST: u32 = 16;
    let line = rows.min(cols).saturating_mul(bytes).clamp(LEAST, MOST);
    match first {
        Some(n) if n % u64::from(MOST) == 0 => 1 << line.ilog2(),
        _ => LEAST,
    }
}

/// Where the operands of [`crate::Op::CoopMul`] are.
pub mod mul {
    pub const INPUT: usize = 0;
    pub const INPUT_KIND: usize = 1;
    pub const MATRIX: usize = 2;
    pub const MATRIX_KIND: usize = 4;
    pub const COLUMNS: usize = 5;
    pub const ORDER: usize = 6;
    pub const TRANSPOSED: usize = 7;
    pub const STRIDE: usize = 8;
    pub const BIAS: usize = 9;
    pub const BIAS_KIND: usize = 11;
    /// The number of operands without and with something to add.
    pub const COUNTS: [usize; 2] = [9, 12];
}

/// Where the operands of [`crate::Op::CoopOuter`] are.
pub mod outer {
    pub const KIND: usize = 4;
    pub const ORDER: usize = 5;
    pub const STRIDE: usize = 6;
    pub const COUNT: usize = 7;
}
