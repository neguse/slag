// Interfaces for numbers of every shape, so that generic code need not know whether a value is a scalar, a vector or a matrix.
//
// The names and what they promise are those of upstream.
// Together with the built-in types they are a module of their own, in which the functions of the core library are not hidden by those of `numerics`.

[ExperimentalModule]
module __types;

public typealias IBuiltinScalarTypeDispatchMarker = __BuiltinScalarType;
public typealias IBuiltinScalarShapedType = __BuiltinArithmeticType & IScalarShapedType;
public typealias IBuiltinScalarAdditive = __BuiltinArithmeticType & IScalarAdditive;
public typealias IBuiltinScalarNumeric = __BuiltinArithmeticType & IScalarNumeric & INumericExtrema;
public typealias IBuiltinScalarSignedNumeric = __BuiltinSignedArithmeticType & IScalarSignedNumeric & INumericExtrema;
public typealias IBuiltinScalarIntegerType = __BuiltinIntegerType & IScalarIntegerType & INumericExtrema;
public typealias IBuiltinScalarUnsignedIntegerType = __BuiltinIntegerType & IScalarUnsignedIntegerType & INumericExtrema;
public typealias IBuiltinScalarSignedIntegerType = __BuiltinIntegerType & IScalarSignedIntegerType & INumericExtrema;
public typealias IBuiltinScalarFractional = __BuiltinFloatingPointType & IScalarFractional & INumericExtrema;
public typealias IBuiltinScalarFloatingPointType = __BuiltinFloatingPointType & IScalarFloatingPoint & INumericExtrema;
public typealias IBuiltinScalarElementaryFunctions = __BuiltinFloatingPointType & IScalarElementaryFunctions;
public typealias IBuiltinScalarReal = __BuiltinFloatingPointType & IScalarReal;

public interface IBooleanMask
{
    This logicalNot();
    This logicalAnd(This other);
    This logicalOr(This other);
    bool any();
    bool all();
}

public interface INumericShapedType
{
    associatedtype Scalar;
    associatedtype Mask : IBooleanMask;
    static This fromScalar(Scalar value);
    static This selectComponents(Mask condition, This ifTrue, This ifFalse);
}

public interface IScalarShapedType : INumericShapedType
{
    __constraint Scalar == This;
    __constraint Mask == bool;
}

public interface IDotProduct : INumericShapedType
{
    Scalar dotProductWith(This other);
}

public interface IComponentwiseEquatable : INumericShapedType
{
    Mask isEqualTo(This other);
}

public interface IComponentwiseOrdered : IComponentwiseEquatable
{
    Mask isLessThan(This other);
    Mask isLessThanOrEqualTo(This other);
}

public interface IEquatable
{
    bool isEqualTo(This other);
}

public interface IPartiallyOrdered : IEquatable
{
    bool isLessThan(This other);
    bool isLessThanOrEqualTo(This other);
}

public interface ITotallyOrdered : IPartiallyOrdered { }

public interface IConstructibleFromBuiltinInteger
{
    __init<TSource : IBuiltinScalarIntegerType>(TSource value);
}

public interface IConstructibleFromBuiltinFloatingPoint
{
    __init<TSource : IBuiltinScalarFloatingPointType>(TSource value);
}

public interface IAdditive : INumericShapedType
{
    __constraint Scalar : IScalarAdditive;
    static This zero();
    This plus(This other);
    This minus(This other);
}

public interface IScalarAdditive : IAdditive, IScalarShapedType { }

public interface INumeric : IAdditive, IConstructibleFromBuiltinInteger
{
    __constraint Scalar : IScalarNumeric;
    static This one();
    This multipliedBy(This other);
}

public interface IScalarNumeric : INumeric, IScalarAdditive { }

public interface ISignedNumeric : INumeric
{
    __constraint Scalar : IScalarSignedNumeric;
    This negated();
    This absoluteValue();
}

public interface IScalarSignedNumeric : ISignedNumeric, IScalarNumeric { }

public interface IBitShiftOperations
{
    associatedtype ShiftAmount;
    This shiftedLeftBy(ShiftAmount amount);
    This shiftedRightBy(ShiftAmount amount);
}

public interface IIntegerType : INumeric, IComponentwiseOrdered, IBitShiftOperations
{
    __constraint Scalar : IScalarIntegerType;
    __constraint ShiftAmount : IIntegerType;
    This quotientWhenDividedBy(This divisor);
    This remainderWhenDividedBy(This divisor);
    This bitwiseAnd(This other);
    This bitwiseOr(This other);
    This bitwiseXor(This other);
    This bitwiseNot();
}

public interface IScalarIntegerType : IIntegerType, IScalarNumeric, ITotallyOrdered { }

public interface IUnsignedIntegerType : IIntegerType
{
    __constraint Scalar : IScalarUnsignedIntegerType;
}

public interface ISignedIntegerType : IIntegerType, ISignedNumeric
{
    __constraint Scalar : IScalarSignedIntegerType;
}

public interface IScalarUnsignedIntegerType : IUnsignedIntegerType, IScalarIntegerType { }

public interface IScalarSignedIntegerType
    : ISignedIntegerType, IScalarIntegerType, IScalarSignedNumeric { }

public interface IFractional : ISignedNumeric, IConstructibleFromBuiltinFloatingPoint
{
    __constraint Scalar : IScalarFractional;
    This dividedBy(This other);
    This reciprocal();
}

public interface IScalarFractional : IFractional, IScalarSignedNumeric { }

public interface IFloatingPoint : IFractional
{
    __constraint Scalar : IScalarFloatingPoint;
    This floor();
    This ceiling();
    This rounded();
    [require(cpp_cuda_glsl_hlsl_metal_spirv_llvm, sm_4_0_version)]
    This roundedToNearestEven();
    This truncated();
    This fractionalPart();
    This remainderWhenDividedBy(This divisor);
    This copyingSignFrom(This signSource);
    This fractionalPart(out This integralPart);
    Mask isNaN();
    Mask isFinite();
    Mask isInfinite();
}

public interface IScalarFloatingPoint : IFloatingPoint, IScalarFractional { }

public interface IFloatingPointWithIntegerPart : IFloatingPoint
{
    associatedtype IntegerPart : INumericShapedType;
    __constraint IntegerPart.Scalar : IScalarIntegerType;
    This fractionalPart(out IntegerPart integralPart);
}

public interface IScalarFloatingPointWithIntegerPart
    : IFloatingPointWithIntegerPart, IScalarFloatingPoint
{
    __constraint IntegerPart : IScalarIntegerType;
}

public interface IExponentialFunctions
{
    This exponential();
    This exponentialWithBase2();
    This exponentialWithBase10();
    This logarithm();
    This logarithmWithBase2();
    This logarithmWithBase10();
    This raisedToThePowerOf(This exponent);
}

public interface ITrigonometricFunctions
{
    This sin();
    This cos();
    This tan();
    void sincos(out This sineResult, out This cosineResult);
}

public interface IInverseTrigonometricFunctions
{
    This asin();
    This acos();
    This atan();
    This atan2(This denominator);
}

public interface IHyperbolicFunctions
{
    This sinh();
    This cosh();
    This tanh();
    This asinh();
    This acosh();
    This atanh();
}

public interface IRootFunctions
{
    This squareRoot();
    This reciprocalSquareRoot();
}

public typealias IElementaryFunctions = IExponentialFunctions & ITrigonometricFunctions & IInverseTrigonometricFunctions & IHyperbolicFunctions & IRootFunctions;
public typealias IScalarElementaryFunctions = IElementaryFunctions & IScalarShapedType;

public interface INumericExtrema
{
    This minimum(This other);
    This maximum(This other);
}

public interface IRealOrderingFunctions : INumericExtrema
{
    This step(This edge);
}

public typealias IReal = IFractional & IElementaryFunctions & IComponentwiseOrdered & IRealOrderingFunctions;
public typealias IScalarReal = IReal & IScalarFractional & IPartiallyOrdered;
