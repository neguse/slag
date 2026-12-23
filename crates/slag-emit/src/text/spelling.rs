//! The names of built-in functions in the four languages.
//!
//! Each row has one text for each language, in the order MSL, WGSL, HLSL, GLSL.
//! A plain name is a function that takes all operands. Anything else is a template:
//!
//! | In a template | Means |
//! |---|---|
//! | `$0` to `$3` | An operand |
//! | `$T` | The type of the result |
//! | `$A` | The type of the first operand |
//! | `$I`, `$D` | The same shape with elements of `int` or `double` |
//! | `#1.5#` | A number in the scalar type of the first operand |
//! | `#w#`, `#n#` | The number of bits of that type, less one, in that type or as an `int` |
//! | `#W#` | The number of bits of that type, as a `uint` |
//!
//! An operand that appears twice gets a name first. An empty text means that the language has no way to express the instruction.

use slag_ir::Op;

/// Which operands a row is for. The first row that fits is used.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum For {
    All,
    /// Integers.
    Int,
    /// Signed integers.
    Signed,
    /// Integers that do not have 32 bits, and the signed ones among them.
    Other,
    OtherSigned,
    /// A single number, where a function takes only vectors.
    One,
    /// An exponent that is an integer.
    IntExponent,
    Double,
}

pub type Row = (Op, For, [&'static str; 4]);

const fn same(op: Op, name: &'static str) -> Row {
    (op, For::All, [name, name, name, name])
}

#[rustfmt::skip]
pub const FUNCTIONS: &[Row] = &[
    same(Op::Abs, "abs"),
    (Op::Sign, For::Int, ["clamp($0, $T(-1), $T(1))", "sign", "$T(sign($0))", "sign"]),
    (Op::Sign, For::All, ["sign", "sign", "$T(sign($0))", "sign"]),
    same(Op::Floor, "floor"),
    same(Op::Ceil, "ceil"),
    // `round` goes away from zero in MSL, and either way in GLSL.
    (Op::Round, For::All, ["rint", "round", "round", "roundEven"]),
    same(Op::Trunc, "trunc"),
    (Op::Frac, For::All, ["fract", "fract", "frac", "fract"]),
    same(Op::Sqrt, "sqrt"),
    (Op::RSqrt, For::All, ["rsqrt", "inverseSqrt", "rsqrt", "inversesqrt"]),
    (Op::Rcp, For::All, ["#1.0# / $0", "#1.0# / $0", "rcp", "#1.0# / $0"]),
    same(Op::Exp, "exp"),
    same(Op::Exp2, "exp2"),
    (Op::Exp10, For::All, ["exp10", "exp($0 * #2.302585092994046#)", "exp($0 * #2.302585092994046#)", "exp($0 * #2.302585092994046#)"]),
    same(Op::Log, "log"),
    same(Op::Log2, "log2"),
    (Op::Log10, For::All, ["log10", "log($0) * #0.4342944819032518#", "log10", "log($0) * #0.4342944819032518#"]),
    same(Op::Sin, "sin"),
    same(Op::Cos, "cos"),
    same(Op::Tan, "tan"),
    same(Op::Asin, "asin"),
    same(Op::Acos, "acos"),
    same(Op::Atan, "atan"),
    same(Op::Sinh, "sinh"),
    same(Op::Cosh, "cosh"),
    same(Op::Tanh, "tanh"),
    (Op::Asinh, For::All, ["asinh", "asinh", "log($0 + sqrt($0 * $0 + #1.0#))", "asinh"]),
    (Op::Acosh, For::All, ["acosh", "acosh", "log($0 + sqrt($0 * $0 - #1.0#))", "acosh"]),
    (Op::Atanh, For::All, ["atanh", "atanh", "log((#1.0# + $0) / (#1.0# - $0)) * #0.5#", "atanh"]),
    (Op::Degrees, For::All, ["$0 * #57.29577951308232#", "degrees", "degrees", "degrees"]),
    (Op::Radians, For::All, ["$0 * #0.017453292519943295#", "radians", "radians", "radians"]),
    (Op::Saturate, For::All, ["saturate", "saturate", "saturate", "clamp($0, #0.0#, #1.0#)"]),
    // WGSL lets a compiler assume that there is no NaN, so there `ops` tests the bits. GLSL has only the first two functions.
    (Op::IsNan, For::All, ["isnan", "", "isnan", "isnan"]),
    (Op::IsInf, For::All, ["isinf", "", "isinf", "isinf"]),
    (Op::IsFinite, For::All, ["isfinite", "", "isfinite", ""]),
    same(Op::Pow, "pow"),
    (Op::Atan2, For::All, ["atan2", "atan2", "atan2", "atan"]),
    same(Op::Min, "min"),
    same(Op::Max, "max"),
    same(Op::Step, "step"),
    (Op::Ldexp, For::IntExponent, ["ldexp", "ldexp", "ldexp($0, $T($1))", "ldexp"]),
    (Op::Ldexp, For::All, ["$0 * exp2($1)", "$0 * exp2($1)", "ldexp", "$0 * exp2($1)"]),
    same(Op::Clamp, "clamp"),
    (Op::Mad, For::Int, ["$0 * $1 + $2", "$0 * $1 + $2", "mad", "$0 * $1 + $2"]),
    (Op::Mad, For::All, ["fma", "fma", "mad", "fma"]),
    // The function exists only for `double` in HLSL.
    (Op::Fma, For::Double, ["", "", "fma", "fma"]),
    (Op::Fma, For::All, ["fma", "fma", "$T(fma($D($0), $D($1), $D($2)))", "fma"]),
    (Op::Lerp, For::All, ["mix", "mix", "lerp", "mix"]),
    same(Op::SmoothStep, "smoothstep"),

    (Op::Dot, For::One, ["$0 * $1", "$0 * $1", "$0 * $1", "$0 * $1"]),
    same(Op::Dot, "dot"),
    same(Op::Cross, "cross"),
    (Op::Length, For::One, ["abs", "abs", "abs", "abs"]),
    same(Op::Length, "length"),
    (Op::Distance, For::One, ["abs($0 - $1)", "abs($0 - $1)", "abs($0 - $1)", "abs($0 - $1)"]),
    same(Op::Distance, "distance"),
    (Op::Normalize, For::One, ["$0 / abs($0)", "$0 / abs($0)", "$0 / abs($0)", "normalize"]),
    same(Op::Normalize, "normalize"),
    (Op::Reflect, For::One, ["$0 - #2.0# * $0 * $1 * $1", "$0 - #2.0# * $0 * $1 * $1", "$0 - #2.0# * $0 * $1 * $1", "reflect"]),
    same(Op::Reflect, "reflect"),
    // With zeros in the other components a vector gives the same result.
    (Op::Refract, For::One, ["refract($A2($0, #0.0#), $A2($1, #0.0#), $2).x", "refract(vec2<$A>($0, #0.0#), vec2<$A>($1, #0.0#), $2).x", "refract($A2($0, #0.0#), $A2($1, #0.0#), $2).x", "refract"]),
    same(Op::Refract, "refract"),
    (Op::FaceForward, For::One, ["select(-$0, $0, $1 * $2 < #0.0#)", "select(-$0, $0, ($1 * $2 < #0.0#))", "$1 * $2 < #0.0# ? $0 : -$0", "faceforward"]),
    (Op::FaceForward, For::All, ["faceforward", "faceForward", "faceforward", "faceforward"]),
    (Op::MatMul, For::All, ["$1 * $0", "$1 * $0", "mul", "$1 * $0"]),
    same(Op::Transpose, "transpose"),
    same(Op::Determinant, "determinant"),
    (Op::Inverse, For::All, ["", "", "", "inverse"]),

    // MSL, HLSL and GLSL count in a type of their own.
    (Op::CountBits, For::All, ["$T(popcount($0))", "$T(countOneBits($0))", "$T(countbits($0))", "$T(bitCount($0))"]),
    (Op::Resident, For::All, ["", "", "CheckAccessFullyMapped($0)", ""]),
    (Op::ReverseBits, For::All, ["reverse_bits", "reverseBits", "reversebits", "bitfieldReverse"]),
    (Op::FirstBitHigh, For::OtherSigned, ["$T(#n# - $I(clz($A($0 ^ ($0 >> #w#)))))", "", "$T(firstbithigh($0))", ""]),
    (Op::FirstBitHigh, For::Other, ["$T(#n# - $I(clz($0)))", "", "$T(firstbithigh($0))", ""]),
    (Op::FirstBitHigh, For::Signed, ["$T(#w# - clz($0 ^ ($0 >> #w#)))", "$T(firstLeadingBit($0))", "$T(firstbithigh($0))", "$T(findMSB($0))"]),
    (Op::FirstBitHigh, For::All, ["$T(#w# - clz($0))", "$T(firstLeadingBit($0))", "$T(firstbithigh($0))", "$T(findMSB($0))"]),
    // `ctz` gives the width when no bit is set.
    (Op::FirstBitLow, For::All, ["select($T(ctz($0)), $T(-1), $0 == $A(0))", "$T(firstTrailingBit($0))", "$T(firstbitlow($0))", "$T(findLSB($0))"]),
    (Op::BitFieldExtract, For::All, ["extract_bits", "extractBits", "$2 == 0U ? $A(0) : ($0 << (#W# - $2 - $1)) >> (#W# - $2)", "bitfieldExtract($0, int($1), int($2))"]),
    (Op::BitFieldInsert, For::All, ["insert_bits", "insertBits", "", "bitfieldInsert($0, $1, int($2), int($3))"]),
];

/// Differences between pixels: as the hardware likes, coarse, fine.
#[rustfmt::skip]
pub const DERIVATIVES: &[(Op, [[&str; 4]; 3])] = &[
    (Op::Ddx, [["dfdx", "dpdx", "ddx", "dFdx"], ["dfdx", "dpdxCoarse", "ddx_coarse", "dFdxCoarse"], ["dfdx", "dpdxFine", "ddx_fine", "dFdxFine"]]),
    (Op::Ddy, [["dfdy", "dpdy", "ddy", "dFdy"], ["dfdy", "dpdyCoarse", "ddy_coarse", "dFdyCoarse"], ["dfdy", "dpdyFine", "ddy_fine", "dFdyFine"]]),
    (Op::Fwidth, [["fwidth", "fwidth", "fwidth", "fwidth"], ["fwidth", "fwidthCoarse", "abs(ddx_coarse($0)) + abs(ddy_coarse($0))", "fwidthCoarse"], ["fwidth", "fwidthFine", "abs(ddx_fine($0)) + abs(ddy_fine($0))", "fwidthFine"]]),
];
