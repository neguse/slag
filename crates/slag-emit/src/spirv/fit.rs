//! Whether the values in a `spirv_asm` block have types that their instruction takes.
//!
//! A validator finds the same mistakes, but it knows no place in the source.
//! What is unknown here passes: an instruction without a rule, and a type without a shape.

use super::debug;
use slag_base::*;
use slag_ir::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Base {
    Bool,
    Int { bits: u32, is_signed: bool },
    Float { bits: u32 },
}

/// The sets of extended instructions that have rules of their own.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kit {
    Glsl,
    Print,
    /// What tells debuggers about the source.
    Source,
    Other,
}

impl Kit {
    pub fn of(set: &str) -> Kit {
        match set {
            "GLSL.std.450" => Kit::Glsl,
            "NonSemantic.DebugPrintf" => Kit::Print,
            debug::SET => Kit::Source,
            _ => Kit::Other,
        }
    }
}

/// As much of a type as the rules look at.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shape {
    Unknown,
    Void,
    /// A scalar, or a vector with this many components.
    Number(Base, u32),
    /// Columns and rows are those of SPIR-V, which are the rows and columns of the source.
    Matrix {
        bits: u32,
        columns: u32,
        rows: u32,
    },
    Image {
        /// What a read gives four of.
        of: Option<Base>,
        coords: u32,
        has_sampler: bool,
    },
    Sampler,
    /// What rays run through.
    Scene,
    /// An address, and the number that is stored there.
    Pointer(Option<(Base, u32)>),
    /// What `OpString` gives.
    Text,
    /// Extended instructions, which `OpExtInst` takes before the others.
    Set(Kit),
    /// A type itself.
    Type,
    /// A struct or an array of the program.
    Whole(Type),
}

/// An instruction with the shapes of what it gets.
pub struct Given<'a> {
    /// Without `Op`.
    pub name: &'a str,
    pub is_extended: bool,
    pub result: Shape,
    pub values: &'a [Shape],
    /// The indices and other plain numbers.
    pub numbers: &'a [u32],
    /// The bits that announce more operands of an image instruction, and the first of these among the values.
    pub image: Option<(u32, usize)>,
}

/// What is wrong, and what the instruction takes.
pub struct Wrong {
    pub what: Text,
    pub help: Text,
}

#[derive(Clone, Copy)]
enum Class {
    Int,
    Unsigned,
    /// Integers of 32 bits, which some instructions want without a sign.
    Word,
    UnsignedWord,
    Float,
    /// The type `float`.
    Single,
    /// Floats of 16 or 32 bits. The transcendental functions have no others.
    Small,
    Bool,
    Any,
}

#[derive(Clone, Copy)]
enum Size {
    Any,
    One,
    Many,
    /// As many as the result has.
    Same,
    Of(u32),
}

#[derive(Clone, Copy)]
enum Want {
    Any,
    /// The type of the result.
    Result,
    /// The type of the first value.
    First,
    /// Integers of the same size as the result or the first value. The sign does not matter.
    Alike,
    AlikeFirst,
    /// One component of the result.
    Part,
    /// Numbers whose component is the result.
    Whole(Size),
    Number(Class, Size),
    /// As many numbers as the result, and with other bits.
    Resized(Class),
    /// As many bits as the result.
    Bits,
    /// One `bool` for all or for each component.
    Condition,
    /// The place of something like the result.
    Place,
    /// Any address.
    Address,
    /// What the first value is the place of.
    Stored,
    Matrix,
    Scene,
    /// The address of a hit, which no number is.
    Hit,
}

use Class::*;
use Size::{Many, Of, One, Same};
use Want::{
    Address, Alike, AlikeFirst, Bits, Condition, First, Hit, Number, Part, Place, Resized,
    Result as Res, Stored, Whole,
};

const INT: Want = Number(Int, Size::Any);
const FLOAT: Want = Number(Float, Size::Any);
const SMALL: Want = Number(Small, Size::Any);
const BOOL: Want = Number(Bool, Size::Any);
const INDEX: Want = Number(Int, One);
const LANE: Want = Number(Unsigned, One);
const NO: Want = Number(Bool, One);
const WORD: Want = Number(Word, One);
const SINGLE: Want = Number(Single, One);
const POINT: Want = Number(Single, Of(3));

/// Names, the result, and the values in order.
type Rule = (&'static str, Want, &'static [Want]);

const RULES: &[Rule] = &[
    ("Constant SpecConstant", Number(Any, One), &[]),
    (
        "ConstantTrue ConstantFalse SpecConstantTrue SpecConstantFalse",
        NO,
        &[],
    ),
    (
        "IAdd ISub IMul SDiv SRem SMod BitwiseOr BitwiseXor BitwiseAnd",
        INT,
        &[Alike, Alike],
    ),
    ("UDiv UMod", Number(Unsigned, Size::Any), &[Res, Res]),
    ("SNegate Not", INT, &[Alike]),
    ("BitReverse", INT, &[Res]),
    ("BitCount", INT, &[Number(Int, Same)]),
    ("BitFieldInsert", INT, &[Res, Res, INDEX, INDEX]),
    (
        "BitFieldSExtract BitFieldUExtract",
        INT,
        &[Res, INDEX, INDEX],
    ),
    (
        "ShiftLeftLogical ShiftRightLogical ShiftRightArithmetic",
        INT,
        &[Alike, Number(Int, Same)],
    ),
    ("FAdd FSub FMul FDiv FRem FMod", FLOAT, &[Res, Res]),
    ("FNegate", FLOAT, &[Res]),
    (
        "DPdx DPdy Fwidth DPdxFine DPdyFine FwidthFine DPdxCoarse DPdyCoarse FwidthCoarse",
        FLOAT,
        &[Res],
    ),
    (
        "ConvertFToU",
        Number(Unsigned, Size::Any),
        &[Number(Float, Same)],
    ),
    ("ConvertFToS", INT, &[Number(Float, Same)]),
    ("ConvertSToF ConvertUToF", FLOAT, &[Number(Int, Same)]),
    ("UConvert", Number(Unsigned, Size::Any), &[Resized(Int)]),
    ("SConvert", INT, &[Resized(Int)]),
    ("FConvert", FLOAT, &[Resized(Float)]),
    ("QuantizeToF16", FLOAT, &[Res]),
    ("Bitcast", Want::Any, &[Bits]),
    (
        "IEqual INotEqual UGreaterThan SGreaterThan UGreaterThanEqual SGreaterThanEqual ULessThan SLessThan ULessThanEqual SLessThanEqual",
        BOOL,
        &[Number(Int, Same), AlikeFirst],
    ),
    (
        "FOrdEqual FUnordEqual FOrdNotEqual FUnordNotEqual FOrdLessThan FUnordLessThan FOrdGreaterThan FUnordGreaterThan FOrdLessThanEqual FUnordLessThanEqual FOrdGreaterThanEqual FUnordGreaterThanEqual",
        BOOL,
        &[Number(Float, Same), First],
    ),
    (
        "LogicalEqual LogicalNotEqual LogicalOr LogicalAnd",
        BOOL,
        &[Res, Res],
    ),
    ("LogicalNot", BOOL, &[Res]),
    ("IsNan IsInf", BOOL, &[Number(Float, Same)]),
    ("Any All", NO, &[Number(Bool, Many)]),
    ("Select", Want::Any, &[Condition, Res, Res]),
    ("CopyObject", Want::Any, &[Res]),
    ("Dot", Number(Float, One), &[Whole(Many), First]),
    ("VectorTimesScalar", Number(Float, Many), &[Res, Part]),
    ("MatrixTimesScalar", Want::Matrix, &[Res, Part]),
    (
        "VectorExtractDynamic",
        Number(Any, One),
        &[Whole(Many), INDEX],
    ),
    (
        "VectorInsertDynamic",
        Number(Any, Many),
        &[Res, Part, INDEX],
    ),
    ("Load", Want::Any, &[Place]),
    ("Store", Want::Any, &[Address, Stored]),
    (
        "AccessChain InBoundsAccessChain PtrAccessChain InBoundsPtrAccessChain",
        Address,
        &[Address, INDEX, INDEX, INDEX, INDEX],
    ),
    ("AtomicLoad", Number(Any, One), &[Place]),
    ("AtomicStore", Want::Any, &[Address, Stored]),
    ("AtomicExchange", Number(Any, One), &[Place, Res]),
    ("AtomicCompareExchange", INDEX, &[Place, Res, Res]),
    ("AtomicIIncrement AtomicIDecrement", INDEX, &[Place]),
    (
        "AtomicIAdd AtomicISub AtomicSMin AtomicUMin AtomicSMax AtomicUMax AtomicAnd AtomicOr AtomicXor",
        INDEX,
        &[Place, Res],
    ),
    (
        "AtomicFAddEXT AtomicFMinEXT AtomicFMaxEXT",
        FLOAT,
        &[Place, Res],
    ),
    ("GroupNonUniformElect", NO, &[]),
    ("GroupNonUniformAll GroupNonUniformAny", NO, &[NO]),
    ("GroupNonUniformAllEqual", NO, &[]),
    (
        "GroupNonUniformBroadcast GroupNonUniformShuffle GroupNonUniformShuffleXor GroupNonUniformShuffleUp GroupNonUniformShuffleDown GroupNonUniformQuadBroadcast GroupNonUniformQuadSwap",
        Number(Any, Size::Any),
        &[Res, LANE],
    ),
    (
        "GroupNonUniformBroadcastFirst",
        Number(Any, Size::Any),
        &[Res],
    ),
    ("GroupNonUniformBallot", Number(Unsigned, Of(4)), &[NO]),
    (
        "GroupNonUniformInverseBallot",
        NO,
        &[Number(Unsigned, Of(4))],
    ),
    (
        "GroupNonUniformBallotBitExtract",
        NO,
        &[Number(Unsigned, Of(4)), LANE],
    ),
    (
        "GroupNonUniformBallotBitCount GroupNonUniformBallotFindLSB GroupNonUniformBallotFindMSB",
        LANE,
        &[Number(Unsigned, Of(4))],
    ),
    (
        "GroupNonUniformIAdd GroupNonUniformIMul GroupNonUniformSMin GroupNonUniformSMax GroupNonUniformBitwiseAnd GroupNonUniformBitwiseOr GroupNonUniformBitwiseXor",
        INT,
        &[Res, LANE],
    ),
    (
        "GroupNonUniformUMin GroupNonUniformUMax",
        Number(Unsigned, Size::Any),
        &[Res, LANE],
    ),
    (
        "GroupNonUniformFAdd GroupNonUniformFMul GroupNonUniformFMin GroupNonUniformFMax",
        FLOAT,
        &[Res, LANE],
    ),
    (
        "GroupNonUniformLogicalAnd GroupNonUniformLogicalOr GroupNonUniformLogicalXor",
        BOOL,
        &[Res, LANE],
    ),
    (
        "GroupNonUniformPartitionEXT",
        Number(Unsigned, Of(4)),
        &[Number(Any, Size::Any)],
    ),
    // What the last value leads to depends on its memory, which `handed.rs` looks at.
    (
        "TraceRayKHR",
        Want::Any,
        &[
            Want::Scene,
            WORD,
            WORD,
            WORD,
            WORD,
            WORD,
            POINT,
            SINGLE,
            POINT,
            SINGLE,
            Address,
        ],
    ),
    (
        "ExecuteCallableKHR",
        Want::Any,
        &[Number(UnsignedWord, One), Address],
    ),
    (
        "HitObjectReorderExecuteShaderEXT",
        Want::Any,
        &[Hit, Address, WORD, WORD],
    ),
];

/// The functions of `GLSL.std.450`.
const EXTENDED: &[Rule] = &[
    (
        "Round RoundEven Trunc FAbs FSign Floor Ceil Fract Sqrt InverseSqrt Normalize",
        FLOAT,
        &[Res],
    ),
    (
        "Radians Degrees Sin Cos Tan Asin Acos Atan Sinh Cosh Tanh Asinh Acosh Atanh Exp Log Exp2 Log2",
        SMALL,
        &[Res],
    ),
    ("Atan2 Pow", SMALL, &[Res, Res]),
    ("FMin FMax NMin NMax Step Reflect", FLOAT, &[Res, Res]),
    (
        "FMix FClamp NClamp SmoothStep Fma FaceForward",
        FLOAT,
        &[Res, Res, Res],
    ),
    ("Refract", FLOAT, &[Res, Res, Number(Small, One)]),
    ("SAbs SSign FindILsb FindSMsb FindUMsb", INT, &[Alike]),
    ("SMin UMin SMax UMax", INT, &[Alike, Alike]),
    ("SClamp UClamp", INT, &[Alike, Alike, Alike]),
    ("Length", Number(Float, One), &[Whole(Size::Any)]),
    ("Distance", Number(Float, One), &[Whole(Size::Any), First]),
    ("Cross", Number(Float, Of(3)), &[Res, Res]),
    ("Ldexp", FLOAT, &[Res, Number(Int, Same)]),
    ("Modf", FLOAT, &[Res, Place]),
    ("Frexp", FLOAT, &[Res, Address]),
    ("PackSnorm4x8 PackUnorm4x8", INDEX, &[Number(Float, Of(4))]),
    (
        "PackSnorm2x16 PackUnorm2x16 PackHalf2x16",
        INDEX,
        &[Number(Float, Of(2))],
    ),
    (
        "UnpackSnorm2x16 UnpackUnorm2x16 UnpackHalf2x16",
        Number(Float, Of(2)),
        &[INDEX],
    ),
    (
        "UnpackSnorm4x8 UnpackUnorm4x8",
        Number(Float, Of(4)),
        &[INDEX],
    ),
    ("MatrixInverse", Want::Matrix, &[Res]),
    (
        "InterpolateAtCentroid InterpolateAtSample InterpolateAtOffset",
        FLOAT,
        &[Place],
    ),
];

fn base_of(s: Scalar) -> Option<Base> {
    let bits = s.bits();
    match s {
        Scalar::Bool => Some(Base::Bool),
        // Nothing calculates with the other floats, and what takes them has no rule.
        Scalar::F16 | Scalar::F32 | Scalar::F64 => Some(Base::Float { bits }),
        _ if s.is_int() => Some(Base::Int {
            bits,
            is_signed: s.is_signed(),
        }),
        _ => None,
    }
}

pub fn shape_of(m: &Module<Target>, t: Type) -> Shape {
    let number = |t: Type| Some((base_of(t.scalar()?)?, t.width()?));
    match t {
        Type::Void => Shape::Void,
        Type::Scalar(_) | Type::Vector(..) => match number(t) {
            Some((b, n)) => Shape::Number(b, n),
            None => Shape::Unknown,
        },
        Type::Matrix {
            scalar, rows, cols, ..
        } if scalar.is_float() && rows > 1 && cols > 1 => Shape::Matrix {
            bits: scalar.bits(),
            columns: rows as u32,
            rows: cols as u32,
        },
        Type::Struct(_) | Type::Array { .. } => Shape::Whole(t),
        // In memory a 'bool' is something else.
        Type::Ptr { to, .. } => match m.ty(to) {
            t @ (Type::Scalar(_) | Type::Vector(..)) => {
                Shape::Pointer(number(t).filter(|n| n.0 != Base::Bool))
            }
            _ => Shape::Pointer(None),
        },
        Type::Texture(t) => Shape::Image {
            of: m.ty(t.elem).scalar().and_then(base_of).map(widened),
            coords: t.coords(),
            has_sampler: t.combined,
        },
        Type::Sampler { .. } => Shape::Sampler,
        Type::AccelerationStructure => Shape::Scene,
        _ => Shape::Unknown,
    }
}

/// Textures give at least 32 bits for each component.
fn widened(b: Base) -> Base {
    match b {
        Base::Float { bits } => Base::Float { bits: bits.max(32) },
        Base::Int { bits, is_signed } => Base::Int {
            bits: bits.max(32),
            is_signed,
        },
        Base::Bool => Base::Bool,
    }
}

/// The shape of a type that a block declares itself. `of` knows the types that it is made of.
pub fn declared(name: &str, words: &[u32], of: impl Fn(u32) -> Shape) -> Shape {
    let first = words.first().map_or(Shape::Unknown, |&id| of(id));
    match (name, words, first) {
        ("TypeVoid", ..) => Shape::Void,
        ("TypeBool", ..) => Shape::Number(Base::Bool, 1),
        ("TypeInt", &[bits, sign], _) => {
            let is_signed = sign != 0;
            Shape::Number(Base::Int { bits, is_signed }, 1)
        }
        ("TypeFloat", &[bits], _) => Shape::Number(Base::Float { bits }, 1),
        ("TypeVector", &[_, n], Shape::Number(b, 1)) => Shape::Number(b, n),
        ("TypeMatrix", &[_, columns], Shape::Number(Base::Float { bits }, rows)) => Shape::Matrix {
            bits,
            columns,
            rows,
        },
        ("TypeImage", &[_, dimension, _, layers, ..], of) => {
            let coords = match dimension {
                0 | 5 => 1,
                2 | 3 => 3,
                _ => 2,
            };
            Shape::Image {
                of: match of {
                    Shape::Number(b, _) => Some(b),
                    _ => None,
                },
                coords: coords + layers.min(1),
                has_sampler: false,
            }
        }
        ("TypeSampledImage", _, Shape::Image { of, coords, .. }) => Shape::Image {
            of,
            coords,
            has_sampler: true,
        },
        ("TypeSampler", ..) => Shape::Sampler,
        ("TypeAccelerationStructureKHR", ..) => Shape::Scene,
        ("TypePointer", &[_, to], _) => Shape::Pointer(match of(to) {
            Shape::Number(b, n) => Some((b, n)),
            _ => None,
        }),
        _ => Shape::Unknown,
    }
}

/// What is wrong with the words of a type.
pub fn wrong_type(name: &str, words: &[u32], of: impl Fn(u32) -> Shape) -> Option<Wrong> {
    let part = words.first().map_or(Shape::Unknown, |&id| of(id));
    let is_known = part != Shape::Unknown;
    let is_wrong = match (name, words) {
        ("TypeInt", &[bits, sign]) => !matches!(bits, 8 | 16 | 32 | 64) || sign > 1,
        ("TypeFloat", &[bits]) => !matches!(bits, 16 | 32 | 64),
        ("TypeVector", &[_, n]) => {
            is_known && !matches!(part, Shape::Number(_, 1)) || !(2..=4).contains(&n)
        }
        ("TypeMatrix", &[_, n]) => {
            is_known && !matches!(part, Shape::Number(Base::Float { .. }, 2..))
                || !(2..=4).contains(&n)
        }
        ("TypeSampledImage", _) => is_known && !matches!(part, Shape::Image { .. }),
        _ => false,
    };
    is_wrong.then(|| Wrong {
        what: text!("there is no such type as this Op{name} declares"),
        help: Text::from(match name {
            "TypeInt" => "it takes 8, 16, 32 or 64 bits, and then 1 for a type with a sign or 0",
            "TypeFloat" => "it takes 16, 32 or 64 bits",
            "TypeVector" => "it takes a scalar type, and a number from 2 to 4",
            "TypeMatrix" => "it takes a vector of floats, and a number of columns from 2 to 4",
            _ => "it takes the type of a texture, such as '__imageType(texture)'",
        }),
    })
}

fn is_same(a: Shape, b: Shape) -> bool {
    match (a, b) {
        (Shape::Unknown, _) | (_, Shape::Unknown) => true,
        // Their parts are the same as far as this file knows.
        (Shape::Whole(_), Shape::Whole(_)) | (Shape::Pointer(_), Shape::Pointer(_)) => true,
        (Shape::Image { has_sampler: a, .. }, Shape::Image { has_sampler: b, .. }) => a == b,
        _ => a == b,
    }
}

fn is_alike(a: Shape, b: Shape) -> bool {
    match (a, b) {
        (
            Shape::Number(Base::Int { bits: a, .. }, n),
            Shape::Number(Base::Int { bits: b, .. }, k),
        ) => a == b && n == k,
        _ => a == Shape::Unknown || b == Shape::Unknown,
    }
}

pub fn bits_of(b: Base) -> Option<u32> {
    match b {
        Base::Bool => None,
        Base::Int { bits, .. } | Base::Float { bits } => Some(bits),
    }
}

fn is_of(c: Class, b: Base) -> bool {
    match (c, b) {
        (Any, Base::Int { .. } | Base::Float { .. } | Base::Bool) => true,
        (Int, Base::Int { .. }) | (Float, Base::Float { .. }) | (Bool, Base::Bool) => true,
        (Unsigned, Base::Int { is_signed, .. }) => !is_signed,
        (Word, Base::Int { bits, .. }) => bits == 32,
        (UnsignedWord, Base::Int { bits, is_signed }) => bits == 32 && !is_signed,
        (Single, Base::Float { bits }) => bits == 32,
        (Small, Base::Float { bits }) => bits < 64,
        _ => false,
    }
}

fn counts(c: Size, n: u32, result: Shape) -> bool {
    match c {
        Size::Any => true,
        One => n == 1,
        Many => n > 1,
        Of(k) => n == k,
        Same => match result {
            Shape::Number(_, k) => n == k,
            _ => true,
        },
    }
}

impl Want {
    fn takes(self, got: Shape, result: Shape, first: Shape) -> bool {
        if got == Shape::Unknown {
            return true;
        }
        match self {
            Want::Any => true,
            Res => is_same(got, result),
            First => is_same(got, first),
            Alike => is_alike(got, result),
            AlikeFirst => is_alike(got, first),
            Part => match result {
                Shape::Number(b, _) => got == Shape::Number(b, 1),
                Shape::Matrix { bits, .. } => got == Shape::Number(Base::Float { bits }, 1),
                _ => true,
            },
            Whole(c) => match (got, result) {
                (Shape::Number(b, n), Shape::Number(r, _)) => b == r && counts(c, n, result),
                (Shape::Number(..), _) => true,
                _ => false,
            },
            Number(class, c) => match got {
                Shape::Number(b, n) => is_of(class, b) && counts(c, n, result),
                _ => false,
            },
            Resized(class) => match (got, result) {
                (Shape::Number(b, n), Shape::Number(r, _)) => {
                    is_of(class, b) && counts(Same, n, result) && bits_of(b) != bits_of(r)
                }
                (Shape::Number(b, _), _) => is_of(class, b),
                _ => false,
            },
            Bits => match (got, result) {
                (Shape::Number(a, n), Shape::Number(b, k)) => match (bits_of(a), bits_of(b)) {
                    (Some(a), Some(b)) => a * n == b * k,
                    _ => false,
                },
                // Between numbers and addresses the sizes depend on the module.
                (Shape::Number(..) | Shape::Pointer(_), _) => true,
                _ => false,
            },
            Condition => match (got, result) {
                (Shape::Number(Base::Bool, 1), _) => true,
                (Shape::Number(Base::Bool, n), Shape::Number(_, k)) => n == k,
                _ => false,
            },
            Place => match (got, result) {
                (Shape::Pointer(Some((b, n))), Shape::Number(..)) => {
                    got == result || result == Shape::Number(b, n)
                }
                (Shape::Pointer(_), _) => true,
                _ => false,
            },
            Address => matches!(got, Shape::Pointer(_)),
            Stored => match first {
                Shape::Pointer(Some((b, n))) => got == Shape::Number(b, n),
                _ => true,
            },
            Want::Matrix => matches!(got, Shape::Matrix { .. }),
            Want::Scene => got == Shape::Scene,
            Hit => got == Shape::Pointer(None),
        }
    }
    /// What the operand has to be, for a person.
    fn describe(self, result: Shape, first: Shape) -> Text {
        let many = |c: Size, one: &str| match (c, result) {
            (Size::One, _) | (Size::Same, Shape::Number(_, 1)) => text!("one {one}"),
            (Many, _) => text!("a vector of {one}s"),
            (Size::Of(n), _) | (Size::Same, Shape::Number(_, n)) => text!("{n} {one}s"),
            _ => text!("one {one} or a vector of them"),
        };
        match self {
            Number(Single, Of(n)) => text!("a 'float{n}'"),
            Res => text!("{}, as the result is", spell(result)),
            First => text!("{}, as the first one is", spell(first)),
            Alike => text!("integers of the size of {}", spell(result)),
            AlikeFirst => text!("integers of the size of {}", spell(first)),
            Part => Text::from("one component of the result"),
            Whole(Many) => text!("a vector with components of the type {}", spell(result)),
            Whole(_) => text!("numbers of the type {}", spell(result)),
            Number(class, c) => many(c, spell_class(class)),
            Resized(class) => {
                let of = many(Same, spell_class(class));
                text!("{of} with another number of bits than the result")
            }
            Bits => text!("something with as many bits as {}", spell(result)),
            Condition => Text::from("one 'bool', or one for each component"),
            Place => text!("the address of {}", spell(result)),
            Address => Text::from("an address, such as '&x'"),
            Stored => match first {
                Shape::Pointer(Some((b, n))) => {
                    text!("{}, as the memory has it", spell(Shape::Number(b, n)))
                }
                _ => Text::from("what the memory has"),
            },
            Want::Matrix => Text::from("a matrix"),
            Want::Scene => Text::from("a 'RaytracingAccelerationStructure'"),
            Hit => Text::from("the address of a 'HitObject'"),
            Want::Any => Text::from("something else"),
        }
    }
}

fn spell_class(c: Class) -> &'static str {
    match c {
        Int => "integer",
        Unsigned => "unsigned integer",
        Word => "integer of 32 bits",
        UnsignedWord => "'uint'",
        Single => "'float'",
        Float => "float",
        Small => "float of at most 32 bits",
        Bool => "'bool'",
        Any => "number",
    }
}

pub fn spell(s: Shape) -> Text {
    let base = |b: Base| match b {
        Base::Bool => Text::from("bool"),
        Base::Int {
            bits: 32,
            is_signed,
        } => Text::from(if is_signed { "int" } else { "uint" }),
        Base::Int { bits, is_signed } => match is_signed {
            true => text!("int{bits}_t"),
            false => text!("uint{bits}_t"),
        },
        Base::Float { bits: 16 } => Text::from("half"),
        Base::Float { bits: 32 } => Text::from("float"),
        Base::Float { bits: 64 } => Text::from("double"),
        Base::Float { bits } => text!("float{bits}_t"),
    };
    match s {
        Shape::Number(b, 1) => text!("'{}'", base(b)),
        Shape::Number(b, n) => text!("'{}{n}'", base(b)),
        Shape::Matrix {
            bits,
            columns,
            rows,
        } => text!("'{}{columns}x{rows}'", base(Base::Float { bits })),
        Shape::Image {
            has_sampler: false, ..
        } => Text::from("a texture"),
        Shape::Image { .. } => Text::from("a texture together with a sampler"),
        Shape::Sampler => Text::from("a sampler"),
        Shape::Scene => Text::from("an acceleration structure"),
        Shape::Pointer(Some((b, n))) => text!("the address of {}", spell(Shape::Number(b, n))),
        Shape::Pointer(None) => Text::from("an address"),
        Shape::Text => Text::from("a text"),
        Shape::Set(_) => Text::from("a set of instructions"),
        Shape::Type => Text::from("a type"),
        Shape::Whole(_) => Text::from("a struct or an array"),
        Shape::Void => Text::from("'void'"),
        Shape::Unknown => Text::from("this"),
    }
}

impl Given<'_> {
    fn spelling(&self) -> Text {
        match self.is_extended {
            true => Text::from(self.name),
            false => text!("Op{}", self.name),
        }
    }
    fn value(&self, at: usize) -> Shape {
        self.values.get(at).copied().unwrap_or(Shape::Unknown)
    }
    fn wrong_result(&self, needs: Text) -> Option<Wrong> {
        Some(Wrong {
            what: text!("{} cannot give {}", self.spelling(), spell(self.result)),
            help: text!("its result is {needs}"),
        })
    }
    fn wrong_value(&self, at: usize, needs: Text) -> Option<Wrong> {
        let place = match at {
            0 => Text::from("first"),
            1 => Text::from("second"),
            2 => Text::from("third"),
            n => text!("{}th", n + 1),
        };
        let what = text!(
            "{} cannot take {} as its {place} value",
            self.spelling(),
            spell(self.value(at))
        );
        Some(Wrong {
            what,
            help: text!("it needs {needs}"),
        })
    }
    fn expect(&self, at: usize, want: Want) -> Option<Wrong> {
        let (got, first) = (self.value(at), self.value(0));
        match want.takes(got, self.result, first) {
            true => None,
            false => self.wrong_value(at, want.describe(self.result, first)),
        }
    }
    fn expect_result(&self, want: Want) -> Option<Wrong> {
        match want.takes(self.result, self.result, Shape::Unknown) {
            true => None,
            false => self.wrong_result(want.describe(Shape::Unknown, Shape::Unknown)),
        }
    }
    /// The first thing that is wrong.
    pub fn check(&self, m: &Module<Target>) -> Option<Wrong> {
        let rules = if self.is_extended { EXTENDED } else { RULES };
        let is_named = |r: &&Rule| r.0.split(' ').any(|n| n == self.name);
        if let Some((_, result, values)) = rules.iter().find(is_named) {
            return self
                .expect_result(*result)
                .or_else(|| {
                    let mut all = values.iter().enumerate();
                    all.find_map(|(at, &w)| self.expect(at, w))
                })
                .or_else(|| self.chain())
                .or_else(|| self.hint());
        }
        if self.is_extended {
            return None;
        }
        match self.name {
            "CompositeConstruct" | "ConstantComposite" | "SpecConstantComposite" => {
                self.construct(m)
            }
            "CompositeExtract" => {
                let part = match self.follow(m, self.value(0)) {
                    Ok(p) => p,
                    Err(w) => return Some(w),
                };
                match is_same(part, self.result) {
                    true => None,
                    false => self.wrong_result(text!("{}, which stands there", spell(part))),
                }
            }
            "CompositeInsert" => match self.follow(m, self.value(1)) {
                Ok(part) if !is_same(part, self.value(0)) => {
                    self.wrong_value(0, text!("{}, which stands there", spell(part)))
                }
                Ok(_) => self.expect(1, Res),
                Err(w) => Some(w),
            },
            "VectorShuffle" => self.shuffle(),
            "Undef" if self.result == Shape::Void => {
                self.wrong_result("a value, and 'void' has none".into())
            }
            "ReadClockKHR" => {
                let unsigned = |bits: u32| Base::Int {
                    bits,
                    is_signed: false,
                };
                let is_time = match self.result {
                    Shape::Number(b, 1) => b == unsigned(64),
                    Shape::Number(b, 2) => b == unsigned(32),
                    r => r == Shape::Unknown,
                };
                match is_time {
                    true => None,
                    false => self.wrong_result("one 'uint64_t', or a 'uint2'".into()),
                }
            }
            "VectorTimesMatrix" | "MatrixTimesVector" | "MatrixTimesMatrix" | "OuterProduct"
            | "Transpose" => self.linear(),
            n if n.starts_with("Image") || n == "SampledImage" => self.image(),
            _ => None,
        }
    }
    /// Whether the indices behind an address lead to what the result says, as far as the memory holds only numbers.
    fn chain(&self) -> Option<Wrong> {
        let skips = 1 + match self.name {
            "PtrAccessChain" | "InBoundsPtrAccessChain" => 1,
            "AccessChain" | "InBoundsAccessChain" => 0,
            _ => return None,
        };
        let Shape::Pointer(Some((b, n))) = self.value(0) else {
            return None;
        };
        let part = match self.values.len().saturating_sub(skips) {
            0 => (b, n),
            1 if n > 1 => (b, 1),
            _ => {
                let of = spell(Shape::Number(b, n));
                return Some(Wrong {
                    what: text!("{} has more indices than {of} has parts", self.spelling()),
                    help: Text::from("the first index of OpPtrAccessChain counts whole elements"),
                });
            }
        };
        match self.result {
            Shape::Pointer(Some(r)) if r != part => self.wrong_result(text!(
                "the address of {}",
                spell(Shape::Number(part.0, part.1))
            )),
            _ => None,
        }
    }
    /// A hint says which threads belong together, and only some of its bits count.
    fn hint(&self) -> Option<Wrong> {
        let is_alone = self.name == "HitObjectReorderExecuteShaderEXT" && self.values.len() == 3;
        is_alone.then(|| Wrong {
            what: text!(
                "{} gets a hint without the number of its bits",
                self.spelling()
            ),
            help: Text::from("write behind the hint how many of its bits count, or leave both out"),
        })
    }
    /// The part of a value that the numbers lead to.
    fn follow(&self, m: &Module<Target>, whole: Shape) -> Result<Shape, Wrong> {
        let mut at = whole;
        for &i in self.numbers {
            let part = match at {
                Shape::Unknown => return Ok(at),
                Shape::Number(b, n) if n > 1 && i < n => Some(Shape::Number(b, 1)),
                Shape::Matrix {
                    bits,
                    columns,
                    rows,
                } if i < columns => Some(Shape::Number(Base::Float { bits }, rows)),
                Shape::Whole(t) => match parts(m, t) {
                    Some(all) => all.get(i as usize).copied(),
                    None => return Ok(Shape::Unknown),
                },
                _ => None,
            };
            let Some(part) = part else {
                return Err(Wrong {
                    what: text!("{} looks for part {i} of {}", self.spelling(), spell(at)),
                    help: Text::from("the parts are counted from 0, and a scalar has none"),
                });
            };
            at = part;
        }
        Ok(at)
    }
    fn construct(&self, m: &Module<Target>) -> Option<Wrong> {
        let is_constant = self.name != "CompositeConstruct";
        let wants: List<Shape> = match self.result {
            Shape::Unknown => return None,
            Shape::Number(b, n) if n > 1 => {
                let mut have = 0;
                for (at, &v) in self.values.iter().enumerate() {
                    match v {
                        Shape::Number(c, k) if b == c && (k == 1 || !is_constant) => have += k,
                        Shape::Unknown => return None,
                        _ => {
                            let of = spell(Shape::Number(b, 1));
                            return self.wrong_value(at, text!("components of the type {of}"));
                        }
                    }
                }
                return (have != n || self.values.len() < 2).then(|| Wrong {
                    what: text!("{} gets {have} components for {}", self.spelling(), spell(self.result)),
                    help: Text::from("write one value for each component, or vectors and scalars that make up as many together"),
                });
            }
            Shape::Matrix {
                bits,
                columns,
                rows,
            } => {
                let column = Shape::Number(Base::Float { bits }, rows);
                (0..columns).map(|_| column).collect()
            }
            Shape::Whole(t) => parts(m, t)?,
            _ => {
                return self.wrong_result(Text::from("a vector, a matrix, a struct or an array"));
            }
        };
        if wants.len() != self.values.len() {
            let (have, want) = (self.values.len(), wants.len());
            return Some(Wrong {
                what: text!(
                    "{} gets {have} of the {want} parts of {}",
                    self.spelling(),
                    spell(self.result)
                ),
                help: Text::from("write one value for each part, and no others"),
            });
        }
        let mut all = wants.iter().zip(self.values).enumerate();
        let (at, (&want, _)) = all.find(|(_, (a, b))| !is_same(**a, **b))?;
        self.wrong_value(at, text!("{}, as this part is", spell(want)))
    }
    fn shuffle(&self) -> Option<Wrong> {
        let vector = Number(Any, Many);
        let whole = Whole(Many);
        let first = self
            .expect_result(vector)
            .or_else(|| self.expect(0, whole))
            .or_else(|| self.expect(1, whole));
        if first.is_some() {
            return first;
        }
        let (Shape::Number(_, want), Shape::Number(_, a), Shape::Number(_, b)) =
            (self.result, self.value(0), self.value(1))
        else {
            return None;
        };
        let is_none = |&&n: &&u32| n >= a + b && n != u32::MAX;
        if self.numbers.len() as u32 == want && !self.numbers.iter().any(|n| is_none(&n)) {
            return None;
        }
        Some(Wrong {
            what: text!("OpVectorShuffle cannot choose these components"),
            help: text!(
                "write {want} numbers below {}, one for each component of the result",
                a + b
            ),
        })
    }
    /// Products with matrices.
    fn linear(&self) -> Option<Wrong> {
        let (a, b) = (self.value(0), self.value(1));
        let float = |bits: u32, n: u32| Shape::Number(Base::Float { bits }, n);
        let matrix = |bits: u32, columns: u32, rows: u32| Shape::Matrix {
            bits,
            columns,
            rows,
        };
        // What the result has to be, if the operands fit together.
        let result = match (self.name, a, b) {
            (_, Shape::Unknown, _) => return None,
            (
                "Transpose",
                Shape::Matrix {
                    bits,
                    columns,
                    rows,
                },
                _,
            ) => Some(matrix(bits, rows, columns)),
            ("Transpose", ..) => None,
            (_, _, Shape::Unknown) => return None,
            ("OuterProduct", Shape::Number(Base::Float { bits }, n), Shape::Number(b, k)) => {
                (n > 1 && k > 1 && b == Base::Float { bits }).then(|| matrix(bits, k, n))
            }
            (
                "VectorTimesMatrix",
                v,
                Shape::Matrix {
                    bits,
                    columns,
                    rows,
                },
            ) => (v == float(bits, rows)).then(|| float(bits, columns)),
            (
                "MatrixTimesVector",
                Shape::Matrix {
                    bits,
                    columns,
                    rows,
                },
                v,
            ) => (v == float(bits, columns)).then(|| float(bits, rows)),
            (
                "MatrixTimesMatrix",
                Shape::Matrix {
                    bits,
                    columns,
                    rows,
                },
                Shape::Matrix {
                    bits: other,
                    columns: k,
                    rows: n,
                },
            ) => (bits == other && n == columns).then(|| matrix(bits, k, rows)),
            _ => None,
        };
        let Some(result) = result else {
            let what = match self.name {
                "Transpose" => text!("OpTranspose cannot take {}", spell(a)),
                _ => text!(
                    "{} cannot multiply {} by {}",
                    self.spelling(),
                    spell(a),
                    spell(b)
                ),
            };
            let help =
                "a row of a matrix in Slang is a column in SPIR-V, so the sizes seem to be swapped";
            return Some(Wrong {
                what,
                help: Text::from(help),
            });
        };
        match is_same(result, self.result) {
            true => None,
            false => self.wrong_result(text!("{} for these values", spell(result))),
        }
    }
    fn image(&self) -> Option<Wrong> {
        let name = self.name;
        let name = name
            .strip_prefix("ImageSparse")
            .unwrap_or_else(|| name.strip_prefix("Image").unwrap_or(name));
        let is_sparse = self.name.starts_with("ImageSparse");
        if name == "SampledImage" {
            return match (self.value(0), self.value(1)) {
                (
                    Shape::Image {
                        has_sampler: false, ..
                    }
                    | Shape::Unknown,
                    Shape::Sampler | Shape::Unknown,
                ) => None,
                (
                    Shape::Image {
                        has_sampler: false, ..
                    }
                    | Shape::Unknown,
                    _,
                ) => self.wrong_value(1, Text::from("a sampler")),
                _ => self.wrong_value(0, Text::from("a texture without a sampler")),
            };
        }
        let samples = name.starts_with("Sample") || name.ends_with("Gather");
        let wants_sampler = samples || matches!(name, "QueryLod" | "");
        let is_texel = matches!(name, "Fetch" | "Read" | "Write");
        if !wants_sampler && !is_texel && !name.starts_with("Query") {
            return None;
        }
        let Shape::Image {
            of,
            coords,
            has_sampler,
        } = self.value(0)
        else {
            return match self.value(0) {
                Shape::Unknown => None,
                _ => self.wrong_value(0, Text::from("a texture")),
            };
        };
        if has_sampler != wants_sampler {
            let needs = match wants_sampler {
                true => "a texture together with a sampler, which OpSampledImage makes",
                false => "a texture without its sampler, which OpImage takes out",
            };
            return self.wrong_value(0, Text::from(needs));
        }
        if samples || is_texel {
            let class = if samples { Float } else { Int };
            let need = coords + name.contains("Proj") as u32;
            match self.value(1) {
                Shape::Unknown => {}
                Shape::Number(b, n) if is_of(class, b) && n >= need => {}
                _ => {
                    let needs = text!("at least {need} {}s for a place", spell_class(class));
                    return self.wrong_value(1, needs);
                }
            }
        }
        if samples && name.contains("Dref") {
            let wrong = self.expect(2, Number(Float, One));
            if wrong.is_some() {
                return wrong;
            }
        }
        let gives_one = name.starts_with("Sample") && name.contains("Dref");
        if let Some(of) = of
            && !is_sparse
        {
            let four = Shape::Number(of, 4);
            match (name, self.result) {
                ("Write", _) => match self.value(2) {
                    Shape::Number(b, _) if b == of => {}
                    Shape::Unknown => {}
                    _ => {
                        let needs = text!("{}, which '__convertTexel(x)' makes", spell(four));
                        return self.wrong_value(2, needs);
                    }
                },
                (_, Shape::Unknown) => {}
                ("Read", Shape::Number(b, _)) if b == of => {}
                (_, r) if gives_one => {
                    let one = Shape::Number(of, 1);
                    if r != one {
                        return self.wrong_result(text!("{} for this texture", spell(one)));
                    }
                }
                (_, r) if (samples || is_texel) && r != four => {
                    let needs = text!(
                        "{} for this texture, of which '__truncate' takes a part",
                        spell(four)
                    );
                    return self.wrong_result(needs);
                }
                _ => {}
            }
        }
        let (mask, at) = self.image.unwrap_or((0, 0));
        let misplaced = match mask {
            m if m & 0x20 != 0 && !name.ends_with("Gather") => Some("ConstOffsets"),
            m if m & 0x40 != 0 && !is_texel => Some("Sample"),
            _ => None,
        };
        if let Some(word) = misplaced {
            return Some(Wrong {
                what: text!("{} does not take '{word}'", self.spelling()),
                help: Text::from(
                    "'ConstOffsets' is for OpImageGather, and 'Sample' for what reads or writes one texel",
                ),
            });
        }
        if !samples || name.ends_with("Gather") && self.image.is_none() {
            return match name {
                "Fetch" if mask & 3 == 2 => self.expect(at, INDEX),
                _ => None,
            };
        }
        let is_explicit = name.contains("Explicit");
        if name.starts_with("Sample") && is_explicit != (mask & 6 != 0) {
            let what = match is_explicit {
                true => text!("{} needs to know the level", self.spelling()),
                false => text!("{} finds the level itself", self.spelling()),
            };
            let help = match is_explicit {
                true => "add 'Lod' and a float, or 'Grad' and two derivatives",
                false => "remove 'Lod' or 'Grad', or use the instruction with 'ExplicitLod'",
            };
            return Some(Wrong {
                what,
                help: Text::from(help),
            });
        }
        // The operands stand in the order of their bits, so the first one belongs to the lowest.
        match mask & 3 {
            0 => None,
            _ => self.expect(at, Number(Float, One)),
        }
    }
}

/// The parts of a struct or an array.
fn parts(m: &Module<Target>, t: Type) -> Option<List<Shape>> {
    match t {
        Type::Struct(s) => {
            let fields = m.structs[s].fields.iter();
            Some(fields.map(|f| shape_of(m, m.ty(f.ty))).collect())
        }
        // A long one costs more to check than it is worth.
        Type::Array { elem, len, .. } if len <= 256 => {
            let elem = shape_of(m, m.ty(elem));
            Some((0..len).map(|_| elem).collect())
        }
        _ => None,
    }
}
