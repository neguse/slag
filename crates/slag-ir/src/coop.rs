//! Products of cooperative vectors with matrices in memory: how the memory holds the numbers.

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
