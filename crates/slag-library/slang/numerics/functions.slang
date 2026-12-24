// Functions and operators of the module `numerics` for every type that conforms to its interfaces.
//
// Declarations, ranks and bodies are those of upstream.
// The ranks keep the functions of the core library first for the types that both could take.

[ExperimentalModule]
module numerics;

__exported import slang.numerics.__types;

#define PURE [__unsafeForceInlineEarly] [__readNone] [OverloadRank(-10)] public

// Conversions between built-in types. A number becomes `true` if it is not zero.

[__unsafeForceInlineEarly] [__readNone]
public TDestination convertBuiltinScalar<TDestination : IBuiltinScalarTypeDispatchMarker, TSource : IBuiltinScalarTypeDispatchMarker>(TSource value) { return __intCast<TDestination>(value); }
[__unsafeForceInlineEarly] [__readNone]
public vector<TDestination, N> convertBuiltinVector<TDestination : IBuiltinScalarTypeDispatchMarker, TSource : IBuiltinScalarTypeDispatchMarker, let N : int>(vector<TSource, N> value)
{
    vector<TDestination, N> result;
    [ForceUnroll]
    for (int i = 0; i < N; ++i)
        result[i] = __intCast<TDestination>(value[i]);
    return result;
}
[__unsafeForceInlineEarly] [__readNone]
public matrix<TDestination, R, C, L> convertBuiltinMatrix<TDestination : IBuiltinScalarTypeDispatchMarker, TSource : IBuiltinScalarTypeDispatchMarker, let R : int, let C : int, let L : MatrixLayoutMode>(matrix<TSource, R, C, L> value)
{
    matrix<TDestination, R, C, L> result;
    [ForceUnroll]
    for (int i = 0; i < R; ++i)
        result[i] = convertBuiltinVector<TDestination>(value[i]);
    return result;
}

// Masks, choices and simple arithmetic.

PURE bool all<M : IBooleanMask>(M value) { return value.all(); }
PURE bool any<M : IBooleanMask>(M value) { return value.any(); }
PURE T select<T : INumericShapedType>(T.Mask condition, T ifTrue, T ifFalse) { return T.selectComponents(condition, ifTrue, ifFalse); }
PURE T.Scalar dot<T : IDotProduct>(T left, T right) { return left.dotProductWith(right); }

// Operators.

#define COMPARE(OP, BOUND, RESULT, RANK, ...) \
    [__unsafeForceInlineEarly] [OverloadRank(RANK)] public RESULT operator OP<T : BOUND>(T v0, T v1) { return __VA_ARGS__; }
COMPARE(==, IEquatable, bool, -9, v0.isEqualTo(v1))
COMPARE(!=, IEquatable, bool, -9, !v0.isEqualTo(v1))
COMPARE(<, IPartiallyOrdered, bool, -9, v0.isLessThan(v1))
COMPARE(>, IPartiallyOrdered, bool, -9, v1.isLessThan(v0))
COMPARE(<=, IPartiallyOrdered, bool, -9, v0.isLessThanOrEqualTo(v1))
COMPARE(>=, IPartiallyOrdered, bool, -9, v1.isLessThanOrEqualTo(v0))
COMPARE(==, IComponentwiseEquatable, T.Mask, -11, v0.isEqualTo(v1))
COMPARE(!=, IComponentwiseEquatable, T.Mask, -11, v0.isEqualTo(v1).logicalNot())
COMPARE(<, IComponentwiseOrdered, T.Mask, -11, v0.isLessThan(v1))
COMPARE(<=, IComponentwiseOrdered, T.Mask, -11, v0.isLessThanOrEqualTo(v1))
COMPARE(>, IComponentwiseOrdered, T.Mask, -11, v1.isLessThan(v0))
COMPARE(>=, IComponentwiseOrdered, T.Mask, -11, v1.isLessThanOrEqualTo(v0))

#define PREFIX(OP, BOUND, ...) \
    [__unsafeForceInlineEarly] [OverloadRank(-4)] public __prefix T operator OP<T : BOUND>(T v0) { return __VA_ARGS__; }
PREFIX(+, IAdditive, v0)
PREFIX(-, ISignedNumeric, v0.negated())
PREFIX(~, IIntegerType, v0.bitwiseNot())

// An operator with two operands, and the one that stores the result in the first of them.
#define BINARY(OP, BOUND, SECOND, METHOD) \
    [__unsafeForceInlineEarly] [OverloadRank(-4)] public T operator OP<T : BOUND>(T v0, SECOND v1) { return v0.METHOD(v1); } \
    [__unsafeForceInlineEarly] [OverloadRank(-4)] public T operator OP##=<T : BOUND>(in out T left, SECOND right) \
    { \
        left = left.METHOD(right); \
        return left; \
    }
BINARY(+, IAdditive, T, plus)
BINARY(-, IAdditive, T, minus)
BINARY(*, INumeric, T, multipliedBy)
BINARY(/, IFractional, T, dividedBy)
BINARY(%, IFloatingPoint, T, remainderWhenDividedBy)
BINARY(/, IIntegerType, T, quotientWhenDividedBy)
BINARY(%, IIntegerType, T, remainderWhenDividedBy)
BINARY(&, IIntegerType, T, bitwiseAnd)
BINARY(|, IIntegerType, T, bitwiseOr)
BINARY(^, IIntegerType, T, bitwiseXor)
BINARY(<<, IIntegerType, T.ShiftAmount, shiftedLeftBy)
BINARY(>>, IIntegerType, T.ShiftAmount, shiftedRightBy)

#define STEP(OP, METHOD) \
    [__unsafeForceInlineEarly] [OverloadRank(-4)] public __prefix T operator OP<T : INumeric>(in out T value) \
    { \
        value = value.METHOD(T.one()); \
        return value; \
    } \
    [__unsafeForceInlineEarly] [OverloadRank(-4)] public __postfix T operator OP<T : INumeric>(in out T value) \
    { \
        let original = value; \
        value = value.METHOD(T.one()); \
        return original; \
    }
STEP(++, plus)
STEP(--, minus)

// Functions that a type computes itself.

#define UNARY(NAME, BOUND, METHOD) \
    PURE T NAME<T : BOUND>(T value) { return value.METHOD(); }
#define TEST(NAME, METHOD) \
    PURE T.Mask NAME<T : IFloatingPoint>(T value) { return value.METHOD(); }

UNARY(abs, ISignedNumeric, absoluteValue)
UNARY(rcp, IFractional, reciprocal)
UNARY(floor, IFloatingPoint, floor)
UNARY(ceil, IFloatingPoint, ceiling)
UNARY(round, IFloatingPoint, rounded)
[require(cpp_cuda_glsl_hlsl_metal_spirv_llvm, sm_4_0_version)]
UNARY(rint, IFloatingPoint, roundedToNearestEven)
UNARY(trunc, IFloatingPoint, truncated)
UNARY(frac, IFloatingPoint, fractionalPart)
UNARY(fract, IFloatingPoint, fractionalPart)
TEST(isnan, isNaN)
TEST(isfinite, isFinite)
TEST(isinf, isInfinite)
UNARY(exp, IExponentialFunctions, exponential)
UNARY(exp2, IExponentialFunctions, exponentialWithBase2)
UNARY(exp10, IExponentialFunctions, exponentialWithBase10)
UNARY(log, IExponentialFunctions, logarithm)
UNARY(log2, IExponentialFunctions, logarithmWithBase2)
UNARY(log10, IExponentialFunctions, logarithmWithBase10)
UNARY(sin, ITrigonometricFunctions, sin)
UNARY(cos, ITrigonometricFunctions, cos)
UNARY(tan, ITrigonometricFunctions, tan)
UNARY(asin, IInverseTrigonometricFunctions, asin)
UNARY(acos, IInverseTrigonometricFunctions, acos)
UNARY(atan, IInverseTrigonometricFunctions, atan)
UNARY(sinh, IHyperbolicFunctions, sinh)
UNARY(cosh, IHyperbolicFunctions, cosh)
UNARY(tanh, IHyperbolicFunctions, tanh)
UNARY(asinh, IHyperbolicFunctions, asinh)
UNARY(acosh, IHyperbolicFunctions, acosh)
UNARY(atanh, IHyperbolicFunctions, atanh)
UNARY(sqrt, IRootFunctions, squareRoot)
UNARY(rsqrt, IRootFunctions, reciprocalSquareRoot)

PURE T fmod<T : IFloatingPoint>(T value, T divisor) { return value.remainderWhenDividedBy(divisor); }
PURE T copysign<T : IFloatingPoint>(T magnitude, T signSource) { return magnitude.copyingSignFrom(signSource); }
PURE T modf<T : IFloatingPoint>(T value, out T integralPart) { return value.fractionalPart(integralPart); }
PURE T modf<T : IFloatingPointWithIntegerPart>(T value, out T.IntegerPart integralPart) { return value.fractionalPart(integralPart); }
PURE T atan2<T : IInverseTrigonometricFunctions>(T numerator, T denominator) { return numerator.atan2(denominator); }
PURE T pow<T : IExponentialFunctions>(T base, T exponent) { return base.raisedToThePowerOf(exponent); }
PURE T powr<T : IExponentialFunctions>(T x, T y) { return x.raisedToThePowerOf(y); }
PURE void sincos<T : ITrigonometricFunctions>(T value, out T sineResult, out T cosineResult) { value.sincos(sineResult, cosineResult); }

// Functions that follow from others.

#define SMALLEST_OR_GREATEST(NAME, NAME3, FLOAT_NAME, FLOAT_NAME3, METHOD) \
    [__unsafeForceInlineEarly] [__readNone] [OverloadRank(-9)] public T NAME<T : INumericExtrema>(T left, T right) { return left.METHOD(right); } \
    PURE T NAME3<T : INumericExtrema>(T x, T y, T z) { return x.METHOD(y.METHOD(z)); } \
    PURE T FLOAT_NAME<T : IFloatingPoint & INumericExtrema>(T x, T y) { return x.METHOD(y); } \
    PURE T FLOAT_NAME3<T : IFloatingPoint & INumericExtrema>(T x, T y, T z) { return x.METHOD(y.METHOD(z)); }
SMALLEST_OR_GREATEST(min, min3, fmin, fmin3, minimum)
SMALLEST_OR_GREATEST(max, max3, fmax, fmax3, maximum)

PURE T median3<T : INumericExtrema>(T x, T y, T z)
{
    T lower = y.minimum(z);
    T upper = y.maximum(z);
    return upper.minimum(x.maximum(lower));
}
PURE T fmedian3<T : IFloatingPoint & INumericExtrema>(T x, T y, T z) { return median3(x, y, z); }
PURE T clamp<T : INumericExtrema>(T value, T minimumValue, T maximumValue) { return value.maximum(minimumValue).minimum(maximumValue); }
PURE T saturate<T : IFractional & INumericExtrema>(T value) { return clamp<T>(value, T.zero(), T.one()); }
PURE T fdim<T : IFractional & INumericExtrema>(T x, T y) { return x.minus(y).maximum(T.zero()); }
PURE T divide<T : IFractional>(T x, T y) { return x.dividedBy(y); }
PURE T lerp<T : IFractional>(T x, T y, T factor) { return x + (y - x) * factor; }
PURE T smoothstep<T : IFractional & IRealOrderingFunctions>(T minimumValue, T maximumValue, T value)
{
    T t = saturate((value - minimumValue) / (maximumValue - minimumValue));
    T one = T.one();
    T two = one + one;
    T three = two + one;
    return t * t * (three - two * t);
}
PURE T step<T : IRealOrderingFunctions>(T edge, T value) { return value.step(edge); }
