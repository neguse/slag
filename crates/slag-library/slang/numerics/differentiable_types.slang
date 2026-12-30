// The interfaces of the module `numerics` whose functions have derivatives, and the built-in types that conform to them.
//
// Declarations are those of upstream, and so is what the functions compute.
// As with the interfaces that they extend, a module of their own keeps the functions of the core library visible.

[ExperimentalModule]
module __types;

__exported import slang.numerics.__types;

#define ALL cpp_cuda_glsl_hlsl_metal_spirv_wgsl_llvm
#define FLOAT __BuiltinFloatingPointType

// Interfaces.

public interface IDifferentiableNumericShapedType : INumericShapedType, IDifferentiable
{
    __constraint Scalar : IDifferentiable;
    [Differentiable] static This fromScalar(Scalar value);
    [Differentiable] static This selectComponents(no_diff Mask condition, This ifTrue, This ifFalse);
}

// A requirement cannot name its derivatives, so they are requirements themselves.
public interface IDifferentiableDotProduct : IDotProduct, IDifferentiableNumericShapedType
{
    __constraint Scalar : IDifferentiable;
    static DifferentialPair<Scalar> forwardDifferentiateDotProduct(DifferentialPair<This> left, DifferentialPair<This> right);
    static void backwardDifferentiateDotProduct(inout DifferentialPair<This> left, inout DifferentialPair<This> right, Scalar.Differential outputDifferential);
}

#define UNARY(NAME) [Differentiable] This NAME();
#define BINARY(NAME, OTHER) [Differentiable] This NAME(This OTHER);

public interface IDifferentiableFractional : IFractional, IDifferentiableNumericShapedType
{
    __constraint Scalar : IScalarDifferentiableFractional;
    [Differentiable] __init<TSource : IBuiltinScalarFloatingPointType>(TSource value);
    BINARY(plus, other)
    BINARY(minus, other)
    BINARY(multipliedBy, other)
    BINARY(dividedBy, other)
    UNARY(negated)
    UNARY(absoluteValue)
    UNARY(reciprocal)
}

public interface IScalarDifferentiableFractional : IDifferentiableFractional, IScalarFractional { }

public interface IDifferentiableFloatingPoint : IFloatingPoint, IDifferentiableFractional
{
    __constraint Scalar : IScalarDifferentiableFloatingPoint;
    UNARY(fractionalPart)
    BINARY(remainderWhenDividedBy, divisor)
    BINARY(copyingSignFrom, signSource)
}

public interface IScalarDifferentiableFloatingPoint
    : IDifferentiableFloatingPoint, IScalarFloatingPoint, IScalarDifferentiableFractional { }

public interface IDifferentiableExponentialFunctions : IExponentialFunctions, IDifferentiable
{
    UNARY(exponential)
    UNARY(exponentialWithBase2)
    UNARY(exponentialWithBase10)
    UNARY(logarithm)
    UNARY(logarithmWithBase2)
    UNARY(logarithmWithBase10)
    BINARY(raisedToThePowerOf, exponent)
}

public interface IDifferentiableTrigonometricFunctions : ITrigonometricFunctions, IDifferentiable
{
    UNARY(sin)
    UNARY(cos)
    UNARY(tan)
    [Differentiable] void sincos(out This sineResult, out This cosineResult);
}

public interface IDifferentiableInverseTrigonometricFunctions : IInverseTrigonometricFunctions, IDifferentiable
{
    UNARY(asin)
    UNARY(acos)
    UNARY(atan)
    BINARY(atan2, denominator)
}

public interface IDifferentiableHyperbolicFunctions : IHyperbolicFunctions, IDifferentiable
{
    UNARY(sinh)
    UNARY(cosh)
    UNARY(tanh)
    UNARY(asinh)
    UNARY(acosh)
    UNARY(atanh)
}

public interface IDifferentiableRootFunctions : IRootFunctions, IDifferentiable
{
    UNARY(squareRoot)
    UNARY(reciprocalSquareRoot)
}

public typealias IDifferentiableElementaryFunctions = IDifferentiableExponentialFunctions & IDifferentiableTrigonometricFunctions & IDifferentiableInverseTrigonometricFunctions & IDifferentiableHyperbolicFunctions & IDifferentiableRootFunctions;
public typealias IScalarDifferentiableElementaryFunctions = IDifferentiableElementaryFunctions & IScalarShapedType;

public interface IDifferentiableRealOrderingFunctions : IRealOrderingFunctions, IDifferentiable
{
    BINARY(minimum, other)
    BINARY(maximum, other)
}

public typealias IDifferentiableReal = IDifferentiableFractional & IDifferentiableElementaryFunctions & IComponentwiseOrdered & IDifferentiableRealOrderingFunctions;
public typealias IScalarDifferentiableReal = IDifferentiableReal & IScalarDifferentiableFractional & IPartiallyOrdered;

#undef UNARY
#undef BINARY

// Built-in types.
//
// The same list serves for scalars, vectors, matrices and cooperative vectors.
// `EACH` and `DO` make a body, in which `AT` follows every value that is a row of a matrix or an element of a cooperative vector there.

#define UNARY(NAME, FUNCTION) \
    [Differentiable] This NAME() EACH(This, ::FUNCTION(this AT))
#define BINARY(NAME, FUNCTION, OTHER) \
    [Differentiable] This NAME(This OTHER) EACH(This, ::FUNCTION(this AT, OTHER AT))

#define ARITHMETIC \
    [Differentiable] This plus(This other) { return this.add(other); } \
    [Differentiable] This minus(This other) { return this.sub(other); } \
    [Differentiable] This multipliedBy(This other) { return this.mul(other); } \
    [Differentiable] This dividedBy(This other) { return this.div(other); } \
    [Differentiable] This negated() { return this.neg(); } \
    UNARY(absoluteValue, abs) \
    UNARY(reciprocal, rcp)
#define SELECT \
    [Differentiable] static This selectComponents(no_diff Mask condition, This ifTrue, This ifFalse) EACH(This, ::select(condition AT, ifTrue AT, ifFalse AT))
#define FROM_SCALAR \
    [Differentiable] static This fromScalar(Scalar value) { return This(value); }
#define FROM_FLOATING_POINT \
    [Differentiable] __init<TSource : FLOAT>(TSource value) { this = This.fromScalar(__realCast<Scalar>(value)); }
#define PARTS \
    UNARY(fractionalPart, frac) \
    BINARY(remainderWhenDividedBy, fmod, divisor) \
    BINARY(copyingSignFrom, copysign, signSource)

// `ON` makes the head of an extension for a type whose elements conform to an interface.
#define FUNCTIONS(ON, TYPE) \
    ON(TYPE, IDifferentiableExponentialFunctions) : IDifferentiableExponentialFunctions \
    { \
        UNARY(exponential, exp) \
        UNARY(exponentialWithBase2, exp2) \
        UNARY(exponentialWithBase10, exp10) \
        UNARY(logarithm, log) \
        UNARY(logarithmWithBase2, log2) \
        UNARY(logarithmWithBase10, log10) \
        BINARY(raisedToThePowerOf, pow, exponent) \
    } \
    ON(TYPE, IDifferentiableTrigonometricFunctions) : IDifferentiableTrigonometricFunctions \
    { \
        UNARY(sin, sin) \
        UNARY(cos, cos) \
        UNARY(tan, tan) \
        [Differentiable] void sincos(out This sineResult, out This cosineResult) DO(::sincos(this AT, sineResult AT, cosineResult AT)) \
    } \
    ON(TYPE, IDifferentiableInverseTrigonometricFunctions) : IDifferentiableInverseTrigonometricFunctions \
    { \
        UNARY(asin, asin) \
        UNARY(acos, acos) \
        UNARY(atan, atan) \
        BINARY(atan2, atan2, denominator) \
    } \
    ON(TYPE, IDifferentiableHyperbolicFunctions) : IDifferentiableHyperbolicFunctions \
    { \
        UNARY(sinh, sinh) \
        UNARY(cosh, cosh) \
        UNARY(tanh, tanh) \
        UNARY(asinh, asinh) \
        UNARY(acosh, acosh) \
        UNARY(atanh, atanh) \
    } \
    ON(TYPE, IDifferentiableRootFunctions) : IDifferentiableRootFunctions \
    { \
        UNARY(squareRoot, sqrt) \
        UNARY(reciprocalSquareRoot, rsqrt) \
    } \
    ON(TYPE, IScalarDifferentiableReal) : IDifferentiableRealOrderingFunctions \
    { \
        BINARY(minimum, min, other) \
        BINARY(maximum, max, other) \
    }

#define EACH(TYPE, ...) { return __VA_ARGS__; }
#define DO(...) { __VA_ARGS__; }
#define AT

#define ON_SCALAR(TYPE, BOUND) public extension TYPE
#define FLOATING(TYPE) \
    public extension TYPE : IDifferentiableDotProduct, IScalarDifferentiableFloatingPoint \
    { \
        [Differentiable] static This fromScalar(Scalar value) { return value; } \
        SELECT \
        [Differentiable] __init<TSource : FLOAT>(TSource value) { this = __realCast<TYPE>(value); } \
        ARITHMETIC \
        PARTS \
        static DifferentialPair<TYPE> forwardDifferentiateDotProduct(DifferentialPair<TYPE> left, DifferentialPair<TYPE> right) \
        { \
            return diffPair(left.p * right.p, left.d * right.p + left.p * right.d); \
        } \
        static void backwardDifferentiateDotProduct(inout DifferentialPair<TYPE> left, inout DifferentialPair<TYPE> right, TYPE.Differential outputDifferential) \
        { \
            let x = left.p; \
            left = diffPair(x, right.p * outputDifferential); \
            right = diffPair(right.p, x * outputDifferential); \
        } \
    } \
    FUNCTIONS(ON_SCALAR, TYPE)
FLOATING(half)
FLOATING(float)
FLOATING(double)

#define VECTOR(BOUND) public extension<T : BOUND, let N : int> vector<T, N>
#define ON_VECTOR(TYPE, BOUND) VECTOR(FLOAT & BOUND)
VECTOR(FLOAT & IScalarDifferentiableFloatingPoint) : IDifferentiableDotProduct, IDifferentiableFloatingPoint
{
    FROM_SCALAR
    SELECT
    FROM_FLOATING_POINT
    ARITHMETIC
    PARTS
    static DifferentialPair<T> forwardDifferentiateDotProduct(DifferentialPair<This> left, DifferentialPair<This> right)
    {
        return fwd_diff(::dot<T, N>)(left, right);
    }
    static void backwardDifferentiateDotProduct(inout DifferentialPair<This> left, inout DifferentialPair<This> right, T.Differential outputDifferential)
    {
        bwd_diff(::dot<T, N>)(left, right, outputDifferential);
    }
}
FUNCTIONS(ON_VECTOR, )

#undef EACH
#undef DO
#undef AT
#define EACH(TYPE, ...) \
    { \
        TYPE result; \
        [ForceUnroll] \
        for (int i = 0; i < COUNT; ++i) \
            result[i] = __VA_ARGS__; \
        return result; \
    }
#define DO(...) \
    { \
        [ForceUnroll] \
        for (int i = 0; i < COUNT; ++i) \
            __VA_ARGS__; \
    }
#define AT [i]

#define COUNT R
#define MATRIX(BOUND) public extension<T : BOUND, let R : int, let C : int, let L : MatrixLayoutMode> matrix<T, R, C, L>
#define ON_MATRIX(TYPE, BOUND) MATRIX(FLOAT & BOUND)
MATRIX(FLOAT & IScalarDifferentiableFloatingPoint) : IDifferentiableFloatingPoint
{
    FROM_SCALAR
    SELECT
    FROM_FLOATING_POINT
    ARITHMETIC
    PARTS
}
FUNCTIONS(ON_MATRIX, )

#undef COUNT
#define COUNT N
#define COOP_VEC(BOUND) [require(cooperative_vector)] public extension<T : BOUND, let N : int> CoopVec<T, N>
#define ON_COOP_VEC(TYPE, BOUND) COOP_VEC(FLOAT & BOUND)
COOP_VEC(FLOAT & IScalarDifferentiableFractional) : IDifferentiableNumericShapedType
{
    typealias Scalar = T;
    typealias Mask = vector<bool, N>;
    // The constructor has no derivative.
    [Differentiable] static This fromScalar(Scalar value) { return __filledCoopVec<T, N>(value); }
    SELECT
}
COOP_VEC(FLOAT & IScalarDifferentiableFractional) : IDifferentiableFractional
{
    FROM_FLOATING_POINT
    ARITHMETIC
}
FUNCTIONS(ON_COOP_VEC, )
