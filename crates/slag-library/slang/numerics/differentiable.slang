// Functions and operators of the module `numerics` with derivatives, for every type that conforms to the interfaces for them.
//
// Declarations, ranks and bodies are those of upstream.
// The functions of this module are found before those of `numerics`, because they stand in the module that a program imports.

[ExperimentalModule]
module differentiable;

__exported import slang.numerics;
__exported import slang.numerics.differentiable.__types;

#define PURE [__readNone] [Differentiable] [OverloadRank(-10)] public

PURE T select<T : IDifferentiableNumericShapedType>(no_diff T.Mask condition, T ifTrue, T ifFalse) { return T.selectComponents(condition, ifTrue, ifFalse); }

// The type itself says what the derivatives of its product are.
[ForceInline]
[__readNone]
[OverloadRank(-9)]
[ForwardDerivative(__numericsForwardDifferentiateDot)]
[BackwardDerivative(__numericsBackwardDifferentiateDot)]
public T.Scalar dot<T : IDifferentiableDotProduct>(T left, T right) { return left.dotProductWith(right); }
[ForceInline] [__readNone]
public DifferentialPair<T.Scalar> __numericsForwardDifferentiateDot<T : IDifferentiableDotProduct>(DifferentialPair<T> left, DifferentialPair<T> right)
{
    return T.forwardDifferentiateDotProduct(left, right);
}
[ForceInline]
public void __numericsBackwardDifferentiateDot<T : IDifferentiableDotProduct>(inout DifferentialPair<T> left, inout DifferentialPair<T> right, T.Scalar.Differential outputDifferential)
{
    T.backwardDifferentiateDotProduct(left, right, outputDifferential);
}

// Functions that a type computes itself.

#define UNARY(NAME, BOUND, METHOD) \
    PURE T NAME<T : BOUND>(T value) { return value.METHOD(); }

UNARY(abs, IDifferentiableFractional, absoluteValue)
UNARY(rcp, IDifferentiableFractional, reciprocal)
UNARY(frac, IDifferentiableFloatingPoint, fractionalPart)
UNARY(fract, IDifferentiableFloatingPoint, fractionalPart)
UNARY(exp, IDifferentiableExponentialFunctions, exponential)
UNARY(exp2, IDifferentiableExponentialFunctions, exponentialWithBase2)
UNARY(exp10, IDifferentiableExponentialFunctions, exponentialWithBase10)
UNARY(log, IDifferentiableExponentialFunctions, logarithm)
UNARY(log2, IDifferentiableExponentialFunctions, logarithmWithBase2)
UNARY(log10, IDifferentiableExponentialFunctions, logarithmWithBase10)
UNARY(sin, IDifferentiableTrigonometricFunctions, sin)
UNARY(cos, IDifferentiableTrigonometricFunctions, cos)
UNARY(tan, IDifferentiableTrigonometricFunctions, tan)
UNARY(asin, IDifferentiableInverseTrigonometricFunctions, asin)
UNARY(acos, IDifferentiableInverseTrigonometricFunctions, acos)
UNARY(atan, IDifferentiableInverseTrigonometricFunctions, atan)
UNARY(sinh, IDifferentiableHyperbolicFunctions, sinh)
UNARY(cosh, IDifferentiableHyperbolicFunctions, cosh)
UNARY(tanh, IDifferentiableHyperbolicFunctions, tanh)
UNARY(asinh, IDifferentiableHyperbolicFunctions, asinh)
UNARY(acosh, IDifferentiableHyperbolicFunctions, acosh)
UNARY(atanh, IDifferentiableHyperbolicFunctions, atanh)
UNARY(sqrt, IDifferentiableRootFunctions, squareRoot)
UNARY(rsqrt, IDifferentiableRootFunctions, reciprocalSquareRoot)

PURE T fmod<T : IDifferentiableFloatingPoint>(T value, T divisor) { return value.remainderWhenDividedBy(divisor); }
PURE T copysign<T : IDifferentiableFloatingPoint>(T magnitude, T signSource) { return magnitude.copyingSignFrom(signSource); }
PURE T atan2<T : IDifferentiableInverseTrigonometricFunctions>(T numerator, T denominator) { return numerator.atan2(denominator); }
PURE T pow<T : IDifferentiableExponentialFunctions>(T base, T exponent) { return base.raisedToThePowerOf(exponent); }
PURE T powr<T : IDifferentiableExponentialFunctions>(T x, T y) { return x.raisedToThePowerOf(y); }
PURE void sincos<T : IDifferentiableTrigonometricFunctions>(T value, out T sineResult, out T cosineResult) { value.sincos(sineResult, cosineResult); }

// Functions that follow from others. `zero` and `one` promise no derivative, and need none.

#define SMALLEST_OR_GREATEST(NAME, NAME3, FLOAT_NAME, FLOAT_NAME3, METHOD) \
    PURE T NAME<T : IDifferentiableRealOrderingFunctions>(T left, T right) { return left.METHOD(right); } \
    PURE T NAME3<T : IDifferentiableRealOrderingFunctions>(T x, T y, T z) { return x.METHOD(y.METHOD(z)); } \
    PURE T FLOAT_NAME<T : IDifferentiableFloatingPoint & IDifferentiableRealOrderingFunctions>(T x, T y) { return x.METHOD(y); } \
    PURE T FLOAT_NAME3<T : IDifferentiableFloatingPoint & IDifferentiableRealOrderingFunctions>(T x, T y, T z) { return x.METHOD(y.METHOD(z)); }
SMALLEST_OR_GREATEST(min, min3, fmin, fmin3, minimum)
SMALLEST_OR_GREATEST(max, max3, fmax, fmax3, maximum)

PURE T median3<T : IDifferentiableRealOrderingFunctions>(T x, T y, T z)
{
    T lower = y.minimum(z);
    T upper = y.maximum(z);
    return upper.minimum(x.maximum(lower));
}
PURE T fmedian3<T : IDifferentiableFloatingPoint & IDifferentiableRealOrderingFunctions>(T x, T y, T z) { return median3(x, y, z); }
PURE T clamp<T : IDifferentiableRealOrderingFunctions>(T value, T minimumValue, T maximumValue) { return value.maximum(minimumValue).minimum(maximumValue); }
PURE T saturate<T : IDifferentiableFractional & IDifferentiableRealOrderingFunctions>(T value) { return value.maximum(no_diff(T.zero())).minimum(no_diff(T.one())); }
PURE T fdim<T : IDifferentiableFractional & IDifferentiableRealOrderingFunctions>(T x, T y) { return x.minus(y).maximum(no_diff(T.zero())); }
PURE T divide<T : IDifferentiableFractional>(T x, T y) { return x.dividedBy(y); }
PURE T lerp<T : IDifferentiableFractional>(T x, T y, T factor) { return x.plus(y.minus(x).multipliedBy(factor)); }
PURE T smoothstep<T : IDifferentiableFractional & IDifferentiableRealOrderingFunctions>(T minimumValue, T maximumValue, T value)
{
    T t = saturate(value.minus(minimumValue).dividedBy(maximumValue.minus(minimumValue)));
    T one = no_diff(T.one());
    T two = one.plus(one);
    T three = two.plus(one);
    return t.multipliedBy(t).multipliedBy(three.minus(two.multipliedBy(t)));
}

// Operators.

#define OPERATOR(OP, BOUND, METHOD) \
    [Differentiable] [OverloadRank(-4)] public T operator OP<T : BOUND>(T left, T right) { return left.METHOD(right); }
OPERATOR(+, IDifferentiableFractional, plus)
OPERATOR(-, IDifferentiableFractional, minus)
OPERATOR(*, IDifferentiableFractional, multipliedBy)
OPERATOR(/, IDifferentiableFractional, dividedBy)
OPERATOR(%, IDifferentiableFloatingPoint, remainderWhenDividedBy)
[Differentiable] [OverloadRank(-4)] public __prefix T operator -<T : IDifferentiableFractional>(T value) { return value.negated(); }
