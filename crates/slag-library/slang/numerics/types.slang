// The built-in types as numbers of the module `numerics`.
//
// Declarations are those of upstream, and so is what the functions compute.

#define ALL cpp_cuda_glsl_hlsl_metal_spirv_wgsl_llvm
#define NOT_WGSL cpp_cuda_glsl_hlsl_metal_spirv_llvm

#define FLOAT __BuiltinFloatingPointType
#define INT __BuiltinIntegerType

#define VECTOR(BOUND) public extension<T : BOUND, let N : int> vector<T, N>
#define COOP_VEC(BOUND) [require(cooperative_vector)] public extension<T : BOUND, let N : int> CoopVec<T, N>
#define MATRIX(BOUND) public extension<T : BOUND, let R : int, let C : int, let L : MatrixLayoutMode> matrix<T, R, C, L>

// A matrix is handled row by row, since most functions of the core library give a matrix of the default layout.
#define ROWS(...) \
    { \
        [ForceUnroll] \
        for (int i = 0; i < R; ++i) \
            __VA_ARGS__; \
    }
#define BY_ROWS(TYPE, ...) \
    { \
        TYPE result; \
        [ForceUnroll] \
        for (int i = 0; i < R; ++i) \
            result[i] = __VA_ARGS__; \
        return result; \
    }
// Not every target has an instruction for all elements of a cooperative vector, so they are handled one by one.
#define ELEMENTS(...) \
    { \
        [ForceUnroll] \
        for (int i = 0; i < N; ++i) \
            __VA_ARGS__; \
    }
#define BY_ELEMENTS(TYPE, ...) \
    { \
        TYPE result; \
        [ForceUnroll] \
        for (int i = 0; i < N; ++i) \
            result[i] = __VA_ARGS__; \
        return result; \
    }

// Masks.

public extension bool : IBooleanMask
{
    This logicalNot() { return !this; }
    This logicalAnd(This other) { return this && other; }
    This logicalOr(This other) { return this || other; }
    bool any() { return this; }
    bool all() { return this; }
}

public extension<let N : int> vector<bool, N> : IBooleanMask
{
    This logicalNot() { return !this; }
    This logicalAnd(This other) { return ::and(this, other); }
    This logicalOr(This other) { return ::or(this, other); }
    bool any() { return ::any(this); }
    bool all() { return ::all(this); }
}

public extension<let R : int, let C : int, let L : MatrixLayoutMode> matrix<bool, R, C, L> : IBooleanMask
{
    This logicalNot() BY_ROWS(This, !this[i])
    This logicalAnd(This other) BY_ROWS(This, ::and(this[i], other[i]))
    This logicalOr(This other) BY_ROWS(This, ::or(this[i], other[i]))
    bool any()
    {
        [ForceUnroll]
        for (int i = 0; i < R; ++i)
            if (::any(this[i]))
                return true;
        return false;
    }
    bool all()
    {
        [ForceUnroll]
        for (int i = 0; i < R; ++i)
            if (!::all(this[i]))
                return false;
        return true;
    }
}

// Shapes, comparisons and arithmetic.

// For elements that are known to be floating-point numbers, `==` compares whole vectors, so the elements are only numbers here.
#define COMPARE(NAME, OP) \
    bool NAME<T : __BuiltinArithmeticType>(T x, T y) { return x OP y; } \
    vector<bool, N> NAME<T : __BuiltinArithmeticType, let N : int>(vector<T, N> x, vector<T, N> y) { return x OP y; }
COMPARE(equal, ==)
COMPARE(less, <)
COMPARE(lessOrEqual, <=)

#define SELECT \
    static This selectComponents(Mask condition, This ifTrue, This ifFalse) { return ::select(condition, ifTrue, ifFalse); }
#define COMPARISONS(RESULT) \
    RESULT isEqualTo(This other) { return equal(this, other); } \
    RESULT isLessThan(This other) { return less(this, other); } \
    RESULT isLessThanOrEqualTo(This other) { return lessOrEqual(this, other); }
#define ARITHMETIC \
    This plus(This other) { return this + other; } \
    This minus(This other) { return this - other; } \
    This multipliedBy(This other) { return this * other; }
#define EXTREMA \
    This minimum(This other) { return ::min(this, other); } \
    This maximum(This other) { return ::max(this, other); }
#define SIGNED \
    This negated() { return -this; } \
    This absoluteValue() { return ::abs(this); }
#define FRACTIONAL \
    This dividedBy(This other) { return this / other; } \
    SIGNED \
    This reciprocal() { return ::rcp(this); }
#define FROM_INTEGER \
    __init<TSource : INT>(TSource value) { this = This(__intCast<T>(value)); }
#define FROM_FLOATING_POINT \
    __init<TSource : FLOAT>(TSource value) { this = This(__realCast<T>(value)); }
#define ZERO_AND_ONE \
    static This zero() { return This(T.zero()); } \
    static This one() { return This(T.one()); }

#define SCALAR(TYPE) \
    public extension TYPE : IComponentwiseOrdered, IPartiallyOrdered, IDotProduct, IScalarNumeric \
    { \
        typealias Scalar = TYPE; \
        typealias Mask = bool; \
        static This fromScalar(Scalar value) { return value; } \
        SELECT \
        __init<TSource : INT>(TSource value) { this = __intCast<TYPE>(value); } \
        static This zero() { return TYPE(0); } \
        static This one() { return TYPE(1); } \
        COMPARISONS(bool) \
        ARITHMETIC \
        Scalar dotProductWith(This other) { return this * other; } \
    }
#define INTEGER(TYPE, REFINEMENT) \
    SCALAR(TYPE) \
    public extension TYPE : ITotallyOrdered, INumericExtrema { EXTREMA } \
    public extension TYPE : IScalarIntegerType \
    { \
        typealias ShiftAmount = int; \
        This quotientWhenDividedBy(This divisor) { return this / divisor; } \
        This remainderWhenDividedBy(This divisor) { return this % divisor; } \
        This bitwiseAnd(This other) { return this & other; } \
        This bitwiseOr(This other) { return this | other; } \
        This bitwiseXor(This other) { return this ^ other; } \
        This bitwiseNot() { return ~this; } \
        This shiftedLeftBy(int amount) { return this.shl(amount); } \
        This shiftedRightBy(int amount) { return this.shr(amount); } \
    } \
    public extension TYPE : REFINEMENT {}
#define SIGNED_INTEGER(TYPE) \
    public extension TYPE : IScalarSignedNumeric { SIGNED } \
    INTEGER(TYPE, IScalarSignedIntegerType)

SIGNED_INTEGER(int8_t)
SIGNED_INTEGER(int16_t)
SIGNED_INTEGER(int)
SIGNED_INTEGER(int64_t)
SIGNED_INTEGER(intptr_t)
INTEGER(uint8_t, IScalarUnsignedIntegerType)
INTEGER(uint16_t, IScalarUnsignedIntegerType)
INTEGER(uint, IScalarUnsignedIntegerType)
INTEGER(uint64_t, IScalarUnsignedIntegerType)
INTEGER(uintptr_t, IScalarUnsignedIntegerType)

VECTOR(__BuiltinArithmeticType & IScalarNumeric) : IDotProduct
{
    typealias Scalar = T;
    typealias Mask = vector<bool, N>;
    static This fromScalar(Scalar value) { return This(value); }
    SELECT
    Scalar dotProductWith(This other) { return ::dot(this, other); }
}

VECTOR(INT & IScalarIntegerType) : IIntegerType, INumericExtrema
{
    typealias ShiftAmount = vector<int, N>;
    FROM_INTEGER
    ZERO_AND_ONE
    COMPARISONS(Mask)
    ARITHMETIC
    EXTREMA
    This quotientWhenDividedBy(This divisor) { return this / divisor; }
    This remainderWhenDividedBy(This divisor) { return this % divisor; }
    This bitwiseAnd(This other) { return this & other; }
    This bitwiseOr(This other) { return this | other; }
    This bitwiseXor(This other) { return this ^ other; }
    This bitwiseNot() { return ~this; }
    This shiftedLeftBy(ShiftAmount amount) { return this << amount; }
    This shiftedRightBy(ShiftAmount amount) { return this >> amount; }
}
VECTOR(INT & __BuiltinSignedArithmeticType & IScalarSignedIntegerType) : ISignedIntegerType { SIGNED }
VECTOR(INT & IScalarUnsignedIntegerType) : IUnsignedIntegerType {}

VECTOR(FLOAT & IScalarFractional) : IComponentwiseOrdered { COMPARISONS(Mask) }
VECTOR(FLOAT & IScalarFractional) : IFractional
{
    FROM_INTEGER
    FROM_FLOATING_POINT
    ZERO_AND_ONE
    ARITHMETIC
    FRACTIONAL
}

// Matrices of integers have the shape that the whole parts of others need, but not the operations of integers.
public extension<let R : int, let C : int, let L : MatrixLayoutMode> matrix<int, R, C, L> : INumericShapedType
{
    typealias Scalar = int;
    typealias Mask = matrix<bool, R, C, L>;
    static This fromScalar(Scalar value) { return This(value); }
    static This selectComponents(Mask condition, This ifTrue, This ifFalse) BY_ROWS(This, ::select(condition[i], ifTrue[i], ifFalse[i]))
}
MATRIX(INT & IScalarIntegerType) : INumericExtrema
{
    This minimum(This other) BY_ROWS(This, ::min(this[i], other[i]))
    This maximum(This other) BY_ROWS(This, ::max(this[i], other[i]))
}

MATRIX(FLOAT & IScalarFractional) : IComponentwiseOrdered
{
    typealias Scalar = T;
    typealias Mask = matrix<bool, R, C, L>;
    static This fromScalar(Scalar value) { return This(value); }
    static This selectComponents(Mask condition, This ifTrue, This ifFalse) BY_ROWS(This, ::select(condition[i], ifTrue[i], ifFalse[i]))
    Mask isEqualTo(This other) BY_ROWS(Mask, equal(this[i], other[i]))
    Mask isLessThan(This other) BY_ROWS(Mask, less(this[i], other[i]))
    Mask isLessThanOrEqualTo(This other) BY_ROWS(Mask, lessOrEqual(this[i], other[i]))
}
MATRIX(FLOAT & IScalarFractional) : IFractional
{
    FROM_INTEGER
    FROM_FLOATING_POINT
    ZERO_AND_ONE
    This plus(This other) { return this.add(other); }
    This minus(This other) { return this.sub(other); }
    This multipliedBy(This other) { return this.mul(other); }
    This dividedBy(This other) { return this.div(other); }
    This negated() { return this.neg(); }
    This absoluteValue() BY_ROWS(This, ::abs(this[i]))
    This reciprocal() BY_ROWS(This, ::rcp(this[i]))
}

// Cooperative vectors.

#define SHAPE \
    typealias Scalar = T; \
    typealias Mask = vector<bool, N>; \
    static This fromScalar(Scalar value) { return This(value); } \
    static This selectComponents(Mask condition, This ifTrue, This ifFalse) BY_ELEMENTS(This, ::select(condition[i], ifTrue[i], ifFalse[i])) \
    Mask isEqualTo(This other) BY_ELEMENTS(Mask, this[i] == other[i]) \
    Mask isLessThan(This other) BY_ELEMENTS(Mask, this[i] < other[i]) \
    Mask isLessThanOrEqualTo(This other) BY_ELEMENTS(Mask, this[i] <= other[i])

COOP_VEC(INT & IScalarIntegerType) : IIntegerType
{
    typealias ShiftAmount = CoopVec<int, N>;
    SHAPE
    FROM_INTEGER
    ZERO_AND_ONE
    ARITHMETIC
    This quotientWhenDividedBy(This divisor) { return this / divisor; }
    This remainderWhenDividedBy(This divisor) { return this % divisor; }
    This bitwiseAnd(This other) BY_ELEMENTS(This, this[i] & other[i])
    This bitwiseOr(This other) BY_ELEMENTS(This, this[i] | other[i])
    This bitwiseXor(This other) BY_ELEMENTS(This, this[i] ^ other[i])
    This bitwiseNot() BY_ELEMENTS(This, ~this[i])
    This shiftedLeftBy(ShiftAmount amount) BY_ELEMENTS(This, this[i].shl(amount[i]))
    This shiftedRightBy(ShiftAmount amount) BY_ELEMENTS(This, this[i].shr(amount[i]))
}
COOP_VEC(INT & __BuiltinSignedArithmeticType & IScalarSignedIntegerType) : ISignedIntegerType
{
    This negated() { return -this; }
    This absoluteValue() BY_ELEMENTS(This, ::abs(this[i]))
}
COOP_VEC(INT & IScalarUnsignedIntegerType) : IUnsignedIntegerType {}
COOP_VEC(__BuiltinArithmeticType & INumericExtrema) : INumericExtrema
{
    This minimum(This other) BY_ELEMENTS(This, this[i].minimum(other[i]))
    This maximum(This other) BY_ELEMENTS(This, this[i].maximum(other[i]))
}

COOP_VEC(FLOAT & IScalarFractional) : IComponentwiseOrdered { SHAPE }
COOP_VEC(FLOAT & IScalarFractional) : IFractional
{
    FROM_INTEGER
    FROM_FLOATING_POINT
    ZERO_AND_ONE
    ARITHMETIC
    This dividedBy(This other) { return this / other; }
    This negated() { return -this; }
    This absoluteValue() BY_ELEMENTS(This, ::abs(this[i]))
    This reciprocal() BY_ELEMENTS(This, ::rcp(this[i]))
}

// Functions of floating-point numbers.
//
// The same list serves for scalars, vectors and matrices.
// `EACH` and `DO` make a body, in which `AT` follows every value that is a row of a matrix there.
// `ROW` is the type of such a value, and `WHOLE` that of the whole parts of all.

#define UNARY(NAME, FUNCTION) \
    This NAME() EACH(This, ::FUNCTION(this AT))
#define BINARY(NAME, FUNCTION, OTHER) \
    This NAME(This OTHER) EACH(This, ::FUNCTION(this AT, OTHER AT))
#define TEST(NAME, FUNCTION) \
    Mask NAME() EACH(Mask, ::FUNCTION(this AT))

// `ON` makes the head of an extension for a type whose elements conform to an interface.
#define PARTS(ON, TYPE, FLOATING_POINT, WITH_INTEGER_PART) \
    NEEDS \
    ON(TYPE, IScalarFloatingPoint) : FLOATING_POINT \
    { \
        UNARY(floor, floor) \
        UNARY(ceiling, ceil) \
        UNARY(rounded, round) \
        [require(NOT_WGSL, sm_4_0_version)] UNARY(roundedToNearestEven, rint) \
        UNARY(truncated, trunc) \
        UNARY(fractionalPart, frac) \
        BINARY(remainderWhenDividedBy, fmod, divisor) \
        BINARY(copyingSignFrom, copysign, signSource) \
        This fractionalPart(out This integralPart) EACH(This, ::modf(this AT, integralPart AT)) \
        TEST(isNaN, isnan) \
        TEST(isFinite, isfinite) \
        TEST(isInfinite, isinf) \
    } \
    NEEDS \
    ON(TYPE, IScalarFloatingPoint) : WITH_INTEGER_PART \
    { \
        typealias IntegerPart = WHOLE; \
        This fractionalPart(out IntegerPart integralPart) EACH(This, ::modf(this AT, integralPart AT)) \
    }
#define FUNCTIONS(ON, TYPE) \
    NEEDS \
    ON(TYPE, ITrigonometricFunctions) : ITrigonometricFunctions \
    { \
        UNARY(sin, sin) \
        UNARY(cos, cos) \
        UNARY(tan, tan) \
        void sincos(out This sineResult, out This cosineResult) DO(::sincos(this AT, sineResult AT, cosineResult AT)) \
    } \
    NEEDS \
    ON(TYPE, IExponentialFunctions) : IExponentialFunctions \
    { \
        UNARY(exponential, exp) \
        UNARY(exponentialWithBase2, exp2) \
        UNARY(exponentialWithBase10, exp10) \
        UNARY(logarithm, log) \
        UNARY(logarithmWithBase2, log2) \
        UNARY(logarithmWithBase10, log10) \
        BINARY(raisedToThePowerOf, pow, exponent) \
    } \
    NEEDS \
    ON(TYPE, IInverseTrigonometricFunctions) : IInverseTrigonometricFunctions \
    { \
        UNARY(asin, asin) \
        UNARY(acos, acos) \
        UNARY(atan, atan) \
        BINARY(atan2, atan2, denominator) \
    } \
    NEEDS \
    ON(TYPE, IHyperbolicFunctions) : IHyperbolicFunctions \
    { \
        UNARY(sinh, sinh) \
        UNARY(cosh, cosh) \
        UNARY(tanh, tanh) \
        UNARY(asinh, asinh) \
        UNARY(acosh, acosh) \
        UNARY(atanh, atanh) \
    } \
    NEEDS \
    ON(TYPE, IRootFunctions) : IRootFunctions \
    { \
        UNARY(squareRoot, sqrt) \
        UNARY(reciprocalSquareRoot, rsqrt) \
    } \
    NEEDS \
    ON(TYPE, IScalarReal) : IRealOrderingFunctions \
    { \
        SMALLEST_AND_GREATEST \
        This step(This edge) EACH(This, ::select(less(this AT, edge AT), ROW(Scalar.zero()), ROW(Scalar.one()))) \
    }

#define NEEDS [require(ALL, sm_4_0_version)]
#define SMALLEST_AND_GREATEST \
    BINARY(minimum, min, other) \
    BINARY(maximum, max, other)
#define EACH(TYPE, ...) { return __VA_ARGS__; }
#define DO(...) { __VA_ARGS__; }
#define AT
#define ROW This

#define WHOLE int
#define ON_SCALAR(TYPE, BOUND) public extension TYPE
#define FLOATING(TYPE) \
    SCALAR(TYPE) \
    public extension TYPE : IScalarFractional \
    { \
        __init<TSource : FLOAT>(TSource value) { this = __realCast<TYPE>(value); } \
        ARITHMETIC \
        FRACTIONAL \
    } \
    PARTS(ON_SCALAR, TYPE, IScalarFloatingPoint, IScalarFloatingPointWithIntegerPart) \
    FUNCTIONS(ON_SCALAR, TYPE)
FLOATING(half)
FLOATING(float)
FLOATING(double)

#undef WHOLE
#define WHOLE vector<int, N>
#define ON_VECTOR(TYPE, BOUND) VECTOR(FLOAT & BOUND)
PARTS(ON_VECTOR, , IFloatingPoint, IFloatingPointWithIntegerPart)
FUNCTIONS(ON_VECTOR, )

#undef EACH
#undef DO
#undef AT
#undef ROW
#undef WHOLE
#define EACH BY_ROWS
#define DO ROWS
#define AT [i]
#define ROW vector<T, C>
#define WHOLE matrix<int, R, C, L>
#define ON_MATRIX(TYPE, BOUND) MATRIX(FLOAT & BOUND)
PARTS(ON_MATRIX, , IFloatingPoint, IFloatingPointWithIntegerPart)
FUNCTIONS(ON_MATRIX, )

// Cooperative vectors have them without the parts of numbers. The smallest and greatest are above, as integers have them, too.
#undef NEEDS
#undef EACH
#undef DO
#undef ROW
#undef SMALLEST_AND_GREATEST
#define NEEDS
#define EACH BY_ELEMENTS
#define DO ELEMENTS
#define ROW T
#define SMALLEST_AND_GREATEST
#define ON_COOP_VEC(TYPE, BOUND) COOP_VEC(FLOAT & BOUND)
FUNCTIONS(ON_COOP_VEC, )
