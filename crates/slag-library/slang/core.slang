// The types of the language, the interfaces that they fulfil, and what every program can use.
//
// `[__magic]` says what a type is for the compiler, and `[__op]` which instruction a function stands for.
// Names, parameters, costs and ranks are those of upstream, because overload resolution depends on them.
// Conversions between numbers, vectors and matrices are part of the checker, since their cost follows from the types.

// Interfaces.

[__magic("default_initializable")]
interface IDefaultInitializable
{
    __init();
}

interface IComparable
{
    bool equals(This other);
    bool lessThan(This other);
    bool lessThanOrEquals(This other);
}

interface __IMinMax : IComparable
{
    This __min(This other)
    {
        if (this.lessThan(other))
            return this;
        return other;
    }
    This __max(This other)
    {
        if (this.lessThan(other))
            return other;
        return this;
    }
}

interface IRangedValue
{
    static const This maxValue;
    static const This minValue;
}

interface IArithmetic : IComparable
{
    This add(This other);
    This sub(This other);
    This mul(This other);
    This div(This other);
    This mod(This other);
    This neg();
    __init(int val);
    __init(This value);
}

interface ILogical : IComparable
{
    This shl(int value);
    This shr(int value);
    This bitAnd(This other);
    This bitOr(This other);
    This bitXor(This other);
    This bitNot();
    This and(This other);
    This or(This other);
    This not();
    __init(int val);
}

interface IInteger : IArithmetic, ILogical, __IMinMax
{
    int toInt();
    int64_t toInt64();
    uint toUInt();
    uint64_t toUInt64();
    __init(int val);
    __init(int64_t val);
}

[__magic("differentiable")]
interface IDifferentiable
{
    associatedtype Differential : IDifferentiable;
    [Differentiable] static Differential dzero();
    [Differentiable] static Differential dadd(Differential a, Differential b);
}

interface IFloat : IArithmetic, IDifferentiable, __IMinMax
{
    [Differentiable] __init(float value);
    [Differentiable] float toFloat();
    [Differentiable] This add(This other);
    [Differentiable] This sub(This other);
    [Differentiable] This mul(This other);
    [Differentiable] This div(This other);
    [Differentiable] This mod(This other);
    [Differentiable] This neg();
    [Differentiable] __init(This value);
    [Differentiable] This scale<T : __BuiltinFloatingPointType>(T scale);
}

/// Arithmetic that has derivatives, for types that are no numbers.
interface IDifferentiableArithmetic : IArithmetic, IDifferentiable
{
    [Differentiable] This add(This other);
    [Differentiable] This sub(This other);
    [Differentiable] This mul(This other);
    [Differentiable] This div(This other);
    [Differentiable] This neg();
}

// Only this module can add types to an interface that is sealed, so the instructions know all types they can meet.

/// What the elements of cooperative vectors and matrices can be.
[sealed] interface ICoopElement
{
    [OverloadRank(-1)] __init(int val);
}
[sealed] interface IFloatingPointCoopElement : ICoopElement {}

[sealed] [__magic("builtin")]
interface __BuiltinType {}
[sealed] interface __BuiltinScalarType : __BuiltinType {}
[sealed] [__magic("arithmetic")]
interface __BuiltinArithmeticType : __BuiltinScalarType, IArithmetic, ICoopElement {}
[sealed] [__magic("logical")]
interface __BuiltinLogicalType : __BuiltinScalarType, ILogical {}
[sealed] interface __BuiltinSignedArithmeticType : __BuiltinArithmeticType {}
[sealed] [__magic("integer")]
interface __BuiltinIntegerType : __BuiltinArithmeticType, IInteger {}
[sealed] interface __BuiltinInt32Type : __BuiltinIntegerType {}
[sealed] interface __BuiltinInt64Type : __BuiltinIntegerType {}
[sealed] interface __BuiltinRealType : __BuiltinSignedArithmeticType {}
[sealed] [__magic("floating")]
interface __BuiltinFloatingPointType : __BuiltinRealType, IFloat, IFloatingPointCoopElement
{
    [Differentiable] static This getPi();
    // The unsigned integer of the same size.
    associatedtype __Bits : __BuiltinIntegerType;
}

[__magic("enum")]
interface __EnumType : ILogical
{
    associatedtype __Tag : __BuiltinIntegerType;
    __init(__Tag value);
}

// Every class conforms to it, and nothing else does.
[__magic("class")]
interface __ClassType {}

interface IArray<T>
{
    int getCount();
    __subscript(int index) -> T { get; }
}

interface IRWArray<T> : IArray<T>
{
    __subscript(int index) -> T { get; set; }
}

/// What `A & B` is. Every type that fulfils both fulfils it, as the extension says.
/// The checker applies the extension itself, because the type alone does not tell what `A` and `B` are.
[__magic("both")]
interface __Both<A, B> : A, B {}

[__magic("both_proof")]
extension<T, A, B> T : __Both<A, B> where T : A where T : B {}

// Numbers.
//
// A conformance that a type names itself counts more in overload resolution than one that follows from another.
// So the types name all interfaces, also those that others contain.

[__magic("void")]
struct void : __BuiltinType {}

[__op("cast")] T __cast<T, U>(U value);
[__op("cast")] T __realCast<T : __BuiltinRealType, U : __BuiltinRealType>(U val);
[__op("cast")] T __realCast<T : __BuiltinRealType, U : __BuiltinIntegerType>(U val);
[__op("cast")] T __intCast<T : __BuiltinType, U : __BuiltinType>(U val);
[__op("shl")] T __shl<T>(T value, T count);
[__op("shr")] T __shr<T>(T value, T count);

[__magic("bool")]
struct bool : __BuiltinType, __BuiltinLogicalType, __BuiltinScalarType, IRangedValue
{
    [__op("cast")] __implicit_conversion(450) __init<E : __EnumType>(E value);
    static const bool maxValue = true;
    static const bool minValue = false;
    [__op("eq")] bool equals(This other);
    bool lessThan(This other) { return !this & other; }
    bool lessThanOrEquals(This other) { return !this | other; }
    This shl(int value) { return bool(int(this) << value); }
    This shr(int value) { return bool(int(this) >> value); }
    [__op("and")] This bitAnd(This other);
    [__op("or")] This bitOr(This other);
    [__op("ne")] This bitXor(This other);
    This bitNot() { return bool(~int(this)); }
    [__op("and")] This and(This other);
    [__op("or")] This or(This other);
    [__op("not")] This not();
    [__op("cast")] __init(int value);
}

#define ARITHMETIC \
    [__op("lt")] bool lessThan(This other); \
    [__op("le")] bool lessThanOrEquals(This other); \
    [__op("eq")] bool equals(This other); \
    [__op("add")] [Differentiable] This add(This other); \
    [__op("sub")] [Differentiable] This sub(This other); \
    [__op("mul")] [Differentiable] This mul(This other); \
    [__op("div")] [Differentiable] This div(This other); \
    [__op("rem")] [Differentiable] This mod(This other); \
    [__op("neg")] [Differentiable] This neg(); \
    [__op("min")] override This __min(This other); \
    [__op("max")] override This __max(This other); \
    [__op("cast")] [Differentiable] __init(This value); \
    [__op("cast")] __init(int value);

#define INTEGER(NAME, LOW, HIGH, ...) \
    [__magic(#NAME)] \
    struct NAME : __BuiltinType, __BuiltinArithmeticType, __BuiltinIntegerType, __BuiltinInt32Type, __BuiltinInt64Type, __BuiltinLogicalType, __BuiltinScalarType, IRangedValue __VA_ARGS__ \
    { \
        ARITHMETIC \
        [__op("cast")] __init(int64_t value); \
        [__op("cast")] __init<E : __EnumType>(E value); \
        This shl(int value) { return this << value; } \
        This shr(int value) { return this >> value; } \
        [__op("bitand")] This bitAnd(This other); \
        [__op("bitor")] This bitOr(This other); \
        [__op("bitxor")] This bitXor(This other); \
        [__op("bitnot")] This bitNot(); \
        This and(This other) { return NAME(bool(this) & bool(other)); } \
        This or(This other) { return NAME(bool(this) | bool(other)); } \
        This not() { return NAME(!bool(this)); } \
        [__op("cast")] int toInt(); \
        [__op("cast")] int64_t toInt64(); \
        [__op("cast")] uint toUInt(); \
        [__op("cast")] uint64_t toUInt64(); \
        static const This minValue = LOW; \
        static const This maxValue = HIGH; \
    }

INTEGER(int8_t, -128, 127, , __BuiltinSignedArithmeticType)
INTEGER(int16_t, -32768, 32767, , __BuiltinSignedArithmeticType)
INTEGER(int, -2147483648, 2147483647, , __BuiltinSignedArithmeticType, IBitAtomicable)
INTEGER(int64_t, -9223372036854775807LL - 1, 9223372036854775807LL, , __BuiltinSignedArithmeticType, IBitAtomicable)
INTEGER(uint8_t, 0, 255)
INTEGER(uint16_t, 0, 65535)
INTEGER(uint, 0, 4294967295U, , IBitAtomicable)
INTEGER(uint64_t, 0, 18446744073709551615ULL, , IBitAtomicable)
// The limits are the ones that hold where an address has 32 bits.
INTEGER(intptr_t, 0x80000000z, 0x7FFFFFFFz, , __BuiltinSignedArithmeticType)
INTEGER(uintptr_t, 0uz, 0xFFFFFFFFuz)

#define FLOATING(NAME, BITS, LOW, HIGH) \
    [__magic(#NAME)] \
    struct NAME : __BuiltinType, __BuiltinFloatingPointType, __BuiltinRealType, __BuiltinSignedArithmeticType, __BuiltinArithmeticType, __BuiltinScalarType, IRangedValue, IArithmeticAtomicable \
    { \
        ARITHMETIC \
        [__op("cast")] [Differentiable] __init(float value); \
        [Differentiable] [__op("cast")] float toFloat(); \
        [Differentiable] This scale<T : __BuiltinFloatingPointType>(T scale) { return this * __cast<NAME>(scale); } \
        [Differentiable] static NAME getPi() { return NAME(3.14159265358979323846264338328); } \
        typealias __Bits = BITS; \
        typealias Differential = NAME; \
        [Differentiable] static NAME dzero() { return 0; } \
        [Differentiable] static NAME dadd(NAME a, NAME b) { return a + b; } \
        static const This maxValue = HIGH; \
        static const This minValue = LOW; \
    }

FLOATING(half, uint16_t, half(-65504), half(65504))
FLOATING(float, uint, -340282346638528859811704183484516925440.0f, 340282346638528859811704183484516925440.0f)
FLOATING(double, uint64_t, -1.7976931348623157e308L, 1.7976931348623157e308L)

typealias int32_t = int;
typealias uint32_t = uint;
typealias float16_t = half;
typealias float32_t = float;
typealias float64_t = double;
typealias size_t = uintptr_t;
typealias usize_t = uintptr_t;
typealias ssize_t = intptr_t;

// Enums are integers with their own type.

extension<E : __EnumType> E
{
    [__op("lt")] bool lessThan(This other);
    [__op("le")] bool lessThanOrEquals(This other);
    [__op("eq")] bool equals(This other);
    [ForceInline] This shl(int value) { return __cast<E>(__cast<int64_t>(this) << value); }
    [ForceInline] This shr(int value) { return __cast<E>(__cast<int64_t>(this) >> value); }
    [__op("bitand")] This bitAnd(This other);
    [__op("bitor")] This bitOr(This other);
    [__op("bitxor")] This bitXor(This other);
    [__op("bitnot")] This bitNot();
    [ForceInline] This and(This other) { return __cast<E>(__cast<bool>(this) & __cast<bool>(other)); }
    [ForceInline] This or(This other) { return __cast<E>(__cast<bool>(this) | __cast<bool>(other)); }
    [ForceInline] This not() { return __cast<E>(!__cast<bool>(this)); }
    [__op("cast")] __init(int value);
    [__op("cast")] __init(E.__Tag value);
}

// Arrays, vectors and matrices.

[__magic("array")]
struct Array<T, let N : int> : IRWArray<T>
{
    [ForceInline] int getCount() { return N; }
    __subscript(int index) -> T
    {
        [Differentiable] get { return this[index]; }
        [Differentiable] set { this[index] = newValue; }
    }
}

[__magic("vector")]
struct vector<T = float, let N : int = 4> : IRWArray<T>
{
    typealias Element = T;
    [ForceInline] int getCount() { return N; }
    __subscript(int index) -> T
    {
        [Differentiable] get { return this[index]; }
        [Differentiable] set { this[index] = newValue; }
    }
}

[__magic("matrix_layout")]
enum MatrixLayoutMode : int
{
    Unknown = 0,
    RowMajor = 1,
    ColumnMajor = 2,
}

[__magic("matrix")]
struct matrix<T = float, let R : int = 4, let C : int = 4, let L : MatrixLayoutMode = MatrixLayoutMode.Unknown> : IRWArray<vector<T, C>>
{
    [ForceInline] int getCount() { return R; }
    __subscript(int index) -> vector<T, C>
    {
        [Differentiable] get { return this[index]; }
        [Differentiable] set { this[index] = newValue; }
    }
}

extension<T> vector<T, 2>
{
    [__op("make")] __init(T x, T y);
}

extension<T> vector<T, 3>
{
    [__op("make")] __init(T x, T y, T z);
    [__op("make")] __init(vector<T, 2> xy, T z);
    [__op("make")] __init(T x, vector<T, 2> yz);
}

extension<T> vector<T, 4>
{
    [__op("make")] __init(T x, T y, T z, T w);
    [__op("make")] __init(vector<T, 2> xy, T z, T w);
    [__op("make")] __init(T x, vector<T, 2> yz, T w);
    [__op("make")] __init(T x, T y, vector<T, 2> zw);
    [__op("make")] __init(vector<T, 2> xy, vector<T, 2> zw);
    [__op("make")] __init(vector<T, 3> xyz, T w);
    [__op("make")] __init(T x, vector<T, 3> yzw);
    // The missing component is a copy of its neighbour, which programs from before the 2026 language rely on.
    [deprecated("a component is missing")]
    [RemovedSince(2026, "a component is missing")]
    [Differentiable] __init(vector<T, 2> xy, T z) { this = vector<T, 4>(xy.x, xy.y, z, z); }
    [deprecated("a component is missing")]
    [RemovedSince(2026, "a component is missing")]
    [Differentiable] __init(T x, vector<T, 2> yz) { this = vector<T, 4>(x, x, yz.x, yz.y); }
    [Differentiable] __init<let L : MatrixLayoutMode>(matrix<T, 2, 2, L> value) { this = vector<T, 4>(value[0], value[1]); }
}

extension<T : __BuiltinIntegerType, let N : int> vector<T, N> : IInteger
{
    bool lessThan(This other) { return this[0] < other[0]; }
    bool lessThanOrEquals(This other) { return this[0] <= other[0]; }
    bool equals(This other) { return all(this == other); }
    [__op("add")] [Differentiable] This add(This other);
    [__op("sub")] [Differentiable] This sub(This other);
    [__op("mul")] [Differentiable] This mul(This other);
    [__op("div")] [Differentiable] This div(This other);
    [__op("rem")] [Differentiable] This mod(This other);
    [__op("neg")] [Differentiable] This neg();
    This shl(int value) { return this << value; }
    This shr(int value) { return this >> value; }
    [__op("bitand")] This bitAnd(This other);
    [__op("bitor")] This bitOr(This other);
    [__op("bitxor")] This bitXor(This other);
    [__op("bitnot")] This bitNot();
    This and(This other) { return __cast<This>(__cast<vector<bool, N>>(this) & __cast<vector<bool, N>>(other)); }
    This or(This other) { return __cast<This>(__cast<vector<bool, N>>(this) | __cast<vector<bool, N>>(other)); }
    This not() { return __cast<This>(!__cast<vector<bool, N>>(this)); }
    int toInt() { return __cast<int>(this[0]); }
    int64_t toInt64() { return __cast<int64_t>(this[0]); }
    uint toUInt() { return __cast<uint>(this[0]); }
    uint64_t toUInt64() { return __cast<uint64_t>(this[0]); }
    [__op("min")] override This __min(This other);
    [__op("max")] override This __max(This other);
    [__op("cast")] __init(This value);
    [OverloadRank(-1)] __init(int v) { this = vector<T, N>(__cast<T>(v)); }
    [OverloadRank(-1)] __init(int64_t v) { this = vector<T, N>(__cast<T>(v)); }
    [OverloadRank(-1)] __implicit_conversion(500) [__op("cast")] __init<U : __BuiltinFloatingPointType>(vector<U, N> other);
    [OverloadRank(-1)] [__op("cast")] __init<U : __BuiltinIntegerType>(vector<U, N> other);
}

extension<T : __BuiltinFloatingPointType, let N : int> vector<T, N> : IFloat
{
    bool lessThan(This other) { return this[0] < other[0]; }
    bool lessThanOrEquals(This other) { return this[0] <= other[0]; }
    bool equals(This other) { return all(this == other); }
    [__op("add")] [Differentiable] This add(This other);
    [__op("sub")] [Differentiable] This sub(This other);
    [__op("mul")] [Differentiable] This mul(This other);
    [__op("div")] [Differentiable] This div(This other);
    [__op("rem")] [Differentiable] This mod(This other);
    [__op("neg")] [Differentiable] This neg();
    [Differentiable] This scale<U : __BuiltinFloatingPointType>(U s) { return this * __cast<T>(s); }
    [Differentiable] float toFloat() { return __cast<float>(this[0]); }
    [__op("min")] override This __min(This other);
    [__op("max")] override This __max(This other);
    [Differentiable] [__op("cast")] __init(This value);
    [OverloadRank(-1)] __init(int v) { this = vector<T, N>(__cast<T>(v)); }
    [OverloadRank(-1)] [Differentiable] __init(float v) { this = vector<T, N>(__cast<T>(v)); }
    [OverloadRank(-1)] [__op("cast")] __init<U : __BuiltinIntegerType>(vector<U, N> other);
}

extension<T : __BuiltinFloatingPointType, let N : int, let M : int, let L : MatrixLayoutMode> matrix<T, N, M, L> : IFloat
{
    bool lessThan(This other) { return this[0][0] < other[0][0]; }
    bool lessThanOrEquals(This other) { return this[0][0] <= other[0][0]; }
    bool equals(This other) { return this[0][0] == other[0][0]; }
    [__op("add")] [Differentiable] This add(This other);
    [__op("sub")] [Differentiable] This sub(This other);
    [__op("mul")] [Differentiable] This mul(This other);
    [__op("div")] [Differentiable] This div(This other);
    [__op("rem")] [Differentiable] This mod(This other);
    [__op("neg")] [Differentiable] This neg();
    [Differentiable] This scale<U : __BuiltinFloatingPointType>(U s) { return this * __cast<T>(s); }
    [Differentiable] float toFloat() { return __cast<float>(this[0][0]); }
    [__op("min")] override This __min(This other);
    [__op("max")] override This __max(This other);
    [Differentiable] [__op("cast")] __init(This value);
    [OverloadRank(-1)] __init(int v) { this = matrix<T, N, M, L>(__cast<T>(v)); }
    [OverloadRank(-1)] [Differentiable] __init(float v) { this = matrix<T, N, M, L>(__cast<T>(v)); }
}

// A matrix is made from all its elements, from its rows, from a larger matrix by leaving something out,
// or from a matrix with one row less and the last row.

#define ROW1(r) T m##r##0
#define ROW2(r) ROW1(r), T m##r##1
#define ROW3(r) ROW2(r), T m##r##2
#define ROW4(r) ROW3(r), T m##r##3
#define V1(r) vector<T, 1>(m##r##0)
#define V2(r) vector<T, 2>(m##r##0, m##r##1)
#define V3(r) vector<T, 3>(m##r##0, m##r##1, m##r##2)
#define V4(r) vector<T, 4>(m##r##0, m##r##1, m##r##2, m##r##3)
#define CUT(R, C, RR, CC) [Differentiable] __init(matrix<T, RR, CC, L> value) { this = __cut<T, R, C, L, RR, CC, L>(value); }

[Differentiable]
matrix<T, R, C, L> __cut<T, let R : int, let C : int, let L : MatrixLayoutMode, let RR : int, let CC : int, let LL : MatrixLayoutMode>(matrix<T, RR, CC, LL> value)
{
    matrix<T, R, C, L> result;
    [ForceUnroll]
    for (int r = 0; r < R; r++)
    {
        [ForceUnroll]
        for (int c = 0; c < C; c++)
            result[r][c] = value[r][c];
    }
    return result;
}

#define MATRIX(R, C, ...) extension<T, let L : MatrixLayoutMode> matrix<T, R, C, L> { __VA_ARGS__ }
// Only HLSL has matrices with a single row or column.
#define THIN_MATRIX(R, C, ...) [require(hlsl)] MATRIX(R, C, __VA_ARGS__)

#define FROM_ROWS1(C) [__op("make")] __init(vector<T, C> row0);
#define FROM_ROWS2(C) [__op("make")] __init(vector<T, C> row0, vector<T, C> row1);
#define FROM_ROWS3(C) [__op("make")] __init(vector<T, C> row0, vector<T, C> row1, vector<T, C> row2);
#define FROM_ROWS4(C) [__op("make")] __init(vector<T, C> row0, vector<T, C> row1, vector<T, C> row2, vector<T, C> row3);

#define FROM_ALL1(C) [Differentiable] __init(ROW##C(0)) { this = { V##C(0) }; }
#define FROM_ALL2(C) [Differentiable] __init(ROW##C(0), ROW##C(1)) { this = { V##C(0), V##C(1) }; }
#define FROM_ALL3(C) [Differentiable] __init(ROW##C(0), ROW##C(1), ROW##C(2)) { this = { V##C(0), V##C(1), V##C(2) }; }
#define FROM_ALL4(C) [Differentiable] __init(ROW##C(0), ROW##C(1), ROW##C(2), ROW##C(3)) { this = { V##C(0), V##C(1), V##C(2), V##C(3) }; }

#define ADD_ROW3(C) [Differentiable] __init(matrix<T, 2, C> value, vector<T, C> row2) { this = { value[0], value[1], row2 }; }
#define ADD_ROW4(C) [Differentiable] __init(matrix<T, 3, C> value, vector<T, C> row3) { this = { value[0], value[1], value[2], row3 }; }

THIN_MATRIX(1, 1, FROM_ALL1(1) FROM_ROWS1(1) CUT(1,1,1,2) CUT(1,1,1,3) CUT(1,1,1,4) CUT(1,1,2,1) CUT(1,1,2,2) CUT(1,1,2,3) CUT(1,1,2,4) CUT(1,1,3,1) CUT(1,1,3,2) CUT(1,1,3,3) CUT(1,1,3,4) CUT(1,1,4,1) CUT(1,1,4,2) CUT(1,1,4,3) CUT(1,1,4,4))
THIN_MATRIX(1, 2, FROM_ALL1(2) FROM_ROWS1(2) CUT(1,2,1,3) CUT(1,2,1,4) CUT(1,2,2,2) CUT(1,2,2,3) CUT(1,2,2,4) CUT(1,2,3,2) CUT(1,2,3,3) CUT(1,2,3,4) CUT(1,2,4,2) CUT(1,2,4,3) CUT(1,2,4,4))
THIN_MATRIX(1, 3, FROM_ALL1(3) FROM_ROWS1(3) CUT(1,3,1,4) CUT(1,3,2,3) CUT(1,3,2,4) CUT(1,3,3,3) CUT(1,3,3,4) CUT(1,3,4,3) CUT(1,3,4,4))
THIN_MATRIX(1, 4, FROM_ALL1(4) FROM_ROWS1(4) CUT(1,4,2,4) CUT(1,4,3,4) CUT(1,4,4,4))
THIN_MATRIX(2, 1, FROM_ALL2(1) FROM_ROWS2(1) CUT(2,1,2,2) CUT(2,1,2,3) CUT(2,1,2,4) CUT(2,1,3,1) CUT(2,1,3,2) CUT(2,1,3,3) CUT(2,1,3,4) CUT(2,1,4,1) CUT(2,1,4,2) CUT(2,1,4,3) CUT(2,1,4,4))
MATRIX(2, 2, FROM_ALL2(2) FROM_ROWS2(2) CUT(2,2,2,3) CUT(2,2,2,4) CUT(2,2,3,2) CUT(2,2,3,3) CUT(2,2,3,4) CUT(2,2,4,2) CUT(2,2,4,3) CUT(2,2,4,4) [Differentiable] __init(vector<T, 4> value) { this = { value.xy, value.zw }; })
MATRIX(2, 3, FROM_ALL2(3) FROM_ROWS2(3) CUT(2,3,2,4) CUT(2,3,3,3) CUT(2,3,3,4) CUT(2,3,4,3) CUT(2,3,4,4))
MATRIX(2, 4, FROM_ALL2(4) FROM_ROWS2(4) CUT(2,4,3,4) CUT(2,4,4,4))
THIN_MATRIX(3, 1, FROM_ALL3(1) FROM_ROWS3(1) ADD_ROW3(1) CUT(3,1,3,2) CUT(3,1,3,3) CUT(3,1,3,4) CUT(3,1,4,1) CUT(3,1,4,2) CUT(3,1,4,3) CUT(3,1,4,4))
MATRIX(3, 2, FROM_ALL3(2) FROM_ROWS3(2) ADD_ROW3(2) CUT(3,2,3,3) CUT(3,2,3,4) CUT(3,2,4,2) CUT(3,2,4,3) CUT(3,2,4,4))
MATRIX(3, 3, FROM_ALL3(3) FROM_ROWS3(3) ADD_ROW3(3) CUT(3,3,3,4) CUT(3,3,4,3) CUT(3,3,4,4))
MATRIX(3, 4, FROM_ALL3(4) FROM_ROWS3(4) ADD_ROW3(4) CUT(3,4,4,4))
THIN_MATRIX(4, 1, FROM_ALL4(1) FROM_ROWS4(1) ADD_ROW4(1) CUT(4,1,4,2) CUT(4,1,4,3) CUT(4,1,4,4))
MATRIX(4, 2, FROM_ALL4(2) FROM_ROWS4(2) ADD_ROW4(2) CUT(4,2,4,3) CUT(4,2,4,4))
MATRIX(4, 3, FROM_ALL4(3) FROM_ROWS4(3) ADD_ROW4(3) CUT(4,3,4,4))
MATRIX(4, 4, FROM_ALL4(4) FROM_ROWS4(4) ADD_ROW4(4))

#define SHORT_ROWS(T, R) \
    typealias T##R##x1 = matrix<T, R, 1>; \
    typealias T##R##x2 = matrix<T, R, 2>; \
    typealias T##R##x3 = matrix<T, R, 3>; \
    typealias T##R##x4 = matrix<T, R, 4>;
#define SHORT_NAMES(T) \
    typealias T##1 = vector<T, 1>; \
    typealias T##2 = vector<T, 2>; \
    typealias T##3 = vector<T, 3>; \
    typealias T##4 = vector<T, 4>; \
    SHORT_ROWS(T, 1) SHORT_ROWS(T, 2) SHORT_ROWS(T, 3) SHORT_ROWS(T, 4)

typealias UINT = uint;

SHORT_NAMES(bool)
SHORT_NAMES(int8_t)
SHORT_NAMES(int16_t)
SHORT_NAMES(int)
SHORT_NAMES(int32_t)
SHORT_NAMES(int64_t)
SHORT_NAMES(uint8_t)
SHORT_NAMES(uint16_t)
SHORT_NAMES(uint)
SHORT_NAMES(uint32_t)
SHORT_NAMES(uint64_t)
SHORT_NAMES(half)
SHORT_NAMES(float16_t)
SHORT_NAMES(float)
SHORT_NAMES(float32_t)
SHORT_NAMES(double)
SHORT_NAMES(float64_t)

// Text, and types that may have no value.

[__magic("string")]
struct String
{
    __init() { this = ""; }
    /// The number of bytes.
    [require(cpp_llvm)] int64_t getLength();
    property int length { [require(cpp_llvm)] get { return (int)getLength(); } }
    /// The place of the first byte. A zero byte follows the last one.
    [require(cpp_llvm)] Ptr<void> getBuffer() { return Ptr<void>(__addressOf(this)); }
}
typealias string = String;
// Only a host has to know who frees the bytes, so there is one type for all texts.
typealias NativeString = String;

/// What an attribute of a program can stand at.
enum _AttributeTargets { Struct = 1, Var = 2, Function = 4, Param = 8 }

/// Direct3D's description of the resources that a shader gets. Only the application reads it, from the reflection.
[__AttributeUsage(_AttributeTargets.Function)]
struct RootSignatureAttribute { String value; }

[__magic("null")]
struct NullPtr {}

[__magic("none")]
struct __none_t {}

[__magic("optional")]
struct Optional<T> : IDefaultInitializable
{
    property bool hasValue { [__op("field.1")] get; }
    property T value { [__op("field.0")] get; }
    __init() { this = none; }
}

// Reading a value that is never there is an error, unless a condition like these keeps the program from it.
// So what they find out has to be known without their call.
[ForceInline] bool operator== <T>(Optional<T> val, __none_t noneVal) { return !val.hasValue; }
[ForceInline] bool operator!= <T>(Optional<T> val, __none_t noneVal) { return val.hasValue; }
[ForceInline] bool operator== <T>(__none_t noneVal, Optional<T> val) { return !val.hasValue; }
[ForceInline] bool operator!= <T>(__none_t noneVal, Optional<T> val) { return val.hasValue; }

/// A member that is only there when a condition holds.
[__magic("conditional")]
struct Conditional<T, let hasValue : bool>
{
    internal property T value { [__op("cast")] get; }
    [__op("cast")] __implicit_conversion(150) __init(T val);
    [Differentiable]
    public Optional<T> get()
    {
        if (hasValue)
            return Optional<T>(value);
        else
            return none;
    }
    [mutating] [Differentiable] public void set(T newValue)
    {
        if (hasValue)
            this = Conditional<T, hasValue>(newValue);
    }
}

extension<T> Optional<T>
{
    [Differentiable]
    __implicit_conversion(10) __init<let condHasValue : bool>(Conditional<T, condHasValue> condVal)
    {
        if (condHasValue)
            this = Optional<T>(condVal.value);
        else
            this = none;
    }
}

[__magic("tuple")]
struct Tuple<each T>
{
    [__op("make")] __init(expand each T values);
}

[__op("make")] [Differentiable] Tuple<expand each T> makeTuple<each T>(expand each T values);

Tuple<expand each T, expand each U> concat<each T, each U>(Tuple<expand each T> t, Tuple<expand each U> u)
{
    return makeTuple(expand each t, expand each u);
}

// The first elements that differ decide which tuple is smaller.

[__unsafeForceInlineEarly]
void __tupleLess<T : IComparable>(inout bool result, inout bool isDecided, T a, T b)
{
    if (isDecided)
        return;
    result = a.lessThan(b);
    isDecided = result || !a.equals(b);
}

[__unsafeForceInlineEarly]
void __tupleGreater<T : IComparable>(inout bool result, inout bool isDecided, T a, T b)
{
    if (isDecided)
        return;
    result = !a.lessThanOrEquals(b);
    isDecided = result || !a.equals(b);
}

extension<each T : IComparable> Tuple<expand each T> : IComparable
{
    bool lessThan(Tuple<expand each T> other)
    {
        bool result = false;
        bool isDecided = false;
        expand __tupleLess(result, isDecided, each this, each other);
        return result;
    }
    bool lessThanOrEquals(Tuple<expand each T> other)
    {
        bool result = false;
        bool isDecided = false;
        expand __tupleGreater(result, isDecided, each this, each other);
        return !result;
    }
    bool equals(Tuple<expand each T> other)
    {
        bool result = true;
        expand result = result && (each this).equals(each other);
        return result;
    }
}

// Values that can be called like functions.

interface IMutatingFunc<TR, each TP>
{
    [mutating] TR operator()(expand each TP p);
}

[__magic("func")]
interface IFunc<TR, each TP> : IMutatingFunc<TR, expand each TP>
{
    TR operator()(expand each TP p);
}

interface IDifferentiableMutatingFunc<TR : IDifferentiable, each TP : IDifferentiable> : IMutatingFunc<TR, expand each TP>
{
    [Differentiable] [mutating] TR operator()(expand each TP p);
}

interface IDifferentiableFunc<TR : IDifferentiable, each TP : IDifferentiable>
    : IFunc<TR, expand each TP>, IDifferentiableMutatingFunc<TR, expand each TP>
{
    [Differentiable] TR operator()(expand each TP p);
}

/// What a function returns that can throw. Programs do not see it, because `try` takes it apart.
[__magic("result")]
struct __Result<T, E> {}

// Operators for types that are no numbers. Those for numbers are part of the checker.

[OverloadRank(-10)] bool operator< <T : IComparable>(T v0, T v1) { return v0.lessThan(v1); }
[OverloadRank(-10)] bool operator> <T : IComparable>(T v0, T v1) { return v1.lessThan(v0); }
[OverloadRank(-10)] bool operator== <T : IComparable>(T v0, T v1) { return v0.equals(v1); }
[OverloadRank(-10)] bool operator>= <T : IComparable>(T v0, T v1) { return v1.lessThanOrEquals(v0); }
[OverloadRank(-10)] bool operator<= <T : IComparable>(T v0, T v1) { return v0.lessThanOrEquals(v1); }
[OverloadRank(-10)] bool operator!= <T : IComparable>(T v0, T v1) { return !v0.equals(v1); }

[__unsafeForceInlineEarly] [OverloadRank(-3)] T operator+ <T : IArithmetic>(T v0, T v1) { return v0.add(v1); }
[__unsafeForceInlineEarly] [OverloadRank(-3)] T operator- <T : IArithmetic>(T v0, T v1) { return v0.sub(v1); }
[__unsafeForceInlineEarly] [OverloadRank(-3)] T operator* <T : IArithmetic>(T v0, T v1) { return v0.mul(v1); }
[__unsafeForceInlineEarly] [OverloadRank(-3)] T operator/ <T : IArithmetic>(T v0, T v1) { return v0.div(v1); }
[__unsafeForceInlineEarly] [OverloadRank(-3)] T operator% <T : IArithmetic>(T v0, T v1) { return v0.mod(v1); }
[__unsafeForceInlineEarly] [OverloadRank(-3)] __prefix T operator- <T : IArithmetic>(T v0) { return v0.neg(); }
[__unsafeForceInlineEarly] [OverloadRank(-3)] __prefix T operator+ <T : IArithmetic>(T v0) { return v0; }

[Differentiable] [OverloadRank(-2)] T operator+ <T : IFloat>(T v0, T v1) { return v0.add(v1); }
[Differentiable] [OverloadRank(-2)] T operator- <T : IFloat>(T v0, T v1) { return v0.sub(v1); }
[Differentiable] [OverloadRank(-2)] T operator* <T : IFloat>(T v0, T v1) { return v0.mul(v1); }
[Differentiable] [OverloadRank(-2)] T operator/ <T : IFloat>(T v0, T v1) { return v0.div(v1); }
[Differentiable] [OverloadRank(-2)] T operator% <T : IFloat>(T v0, T v1) { return v0.mod(v1); }
[Differentiable] [OverloadRank(-2)] __prefix T operator- <T : IFloat>(T v0) { return v0.neg(); }
[Differentiable] [OverloadRank(-2)] __prefix T operator+ <T : IFloat>(T v0) { return v0; }

[Differentiable] [OverloadRank(-1)] T operator+ <T : IDifferentiableArithmetic>(T v0, T v1) { return v0.add(v1); }
[Differentiable] [OverloadRank(-1)] T operator- <T : IDifferentiableArithmetic>(T v0, T v1) { return v0.sub(v1); }
[Differentiable] [OverloadRank(-1)] T operator* <T : IDifferentiableArithmetic>(T v0, T v1) { return v0.mul(v1); }
[Differentiable] [OverloadRank(-1)] T operator/ <T : IDifferentiableArithmetic>(T v0, T v1) { return v0.div(v1); }
[Differentiable] [OverloadRank(-1)] __prefix T operator- <T : IDifferentiableArithmetic>(T v0) { return v0.neg(); }
[Differentiable] [OverloadRank(-1)] __prefix T operator+ <T : IDifferentiableArithmetic>(T v0) { return v0; }

[__unsafeForceInlineEarly] [OverloadRank(-10)] T operator& <T : ILogical>(T v0, T v1) { return v0.bitAnd(v1); }
[__unsafeForceInlineEarly] [OverloadRank(-10)] T operator| <T : ILogical>(T v0, T v1) { return v0.bitOr(v1); }
[__unsafeForceInlineEarly] [OverloadRank(-10)] T operator^ <T : ILogical>(T v0, T v1) { return v0.bitXor(v1); }
[__unsafeForceInlineEarly] [OverloadRank(-10)] T operator&& <T : ILogical>(T v0, T v1) { return v0.and(v1); }
[__unsafeForceInlineEarly] [OverloadRank(-10)] T operator|| <T : ILogical>(T v0, T v1) { return v0.or(v1); }
[__unsafeForceInlineEarly] [OverloadRank(-10)] T operator&= <T : ILogical>(inout T v0, T v1) { v0 = v0 & v1; return v0; }
[__unsafeForceInlineEarly] [OverloadRank(-10)] T operator|= <T : ILogical>(inout T v0, T v1) { v0 = v0 | v1; return v0; }
[__unsafeForceInlineEarly] [OverloadRank(-10)] T operator^= <T : ILogical>(inout T v0, T v1) { v0 = v0 ^ v1; return v0; }
[__unsafeForceInlineEarly] [OverloadRank(-10)] __prefix T operator~ <T : ILogical>(T v0) { return v0.bitNot(); }
[__unsafeForceInlineEarly] [OverloadRank(-10)] __prefix T operator! <T : ILogical>(T v0) { return v0.not(); }

[__op("eq")] bool operator== <E : __EnumType>(E left, E right);
[__op("ne")] bool operator!= <E : __EnumType>(E left, E right);
[__op("bitand")] T operator& <T : __EnumType>(T v0, T v1);
[__op("bitor")] T operator| <T : __EnumType>(T v0, T v1);
[__op("bitxor")] T operator^ <T : __EnumType>(T v0, T v1);
[__op("bitnot")] __prefix T operator~ <T : __EnumType>(T v0);

// Functions that choose, compare and print.

/// The left side has been computed before the right one, so nothing is left to do.
[__unsafeForceInlineEarly] U operator, <T, U>(T left, U right) { return right; }

[__op("select")] T select<T>(bool condition, T ifTrue, T ifFalse);
[__op("select")] vector<T, N> select<T, let N : int>(vector<bool, N> condition, vector<T, N> ifTrue, vector<T, N> ifFalse);
[__op("select")] matrix<T, N, M> select<T, let N : int, let M : int>(matrix<bool, N, M> condition, matrix<T, N, M> ifTrue, matrix<T, N, M> ifFalse);

[__unsafeForceInlineEarly] Optional<T> select<T>(bool condition, __none_t ifTrue, T ifFalse) { return select(condition, Optional<T>(none), Optional<T>(ifFalse)); }
[__unsafeForceInlineEarly] Optional<T> select<T>(bool condition, T ifTrue, __none_t ifFalse) { return select(condition, Optional<T>(ifTrue), Optional<T>(none)); }

[OverloadRank(-10)] [__op("and")] bool and(bool v0, bool v1);
[OverloadRank(-10)] [__op("and")] vector<bool, N> and<let N : int>(vector<bool, N> v0, vector<bool, N> v1);
[OverloadRank(-10)] vector<bool, N> and<let N : int>(bool b, vector<bool, N> v) { return vector<bool, N>(b) & v; }
[OverloadRank(-10)] vector<bool, N> and<let N : int>(vector<bool, N> v, bool b) { return v & vector<bool, N>(b); }
[OverloadRank(-10)] [__op("or")] bool or(bool v0, bool v1);
[OverloadRank(-10)] [__op("or")] vector<bool, N> or<let N : int>(vector<bool, N> v0, vector<bool, N> v1);
[OverloadRank(-10)] vector<bool, N> or<let N : int>(bool b, vector<bool, N> v) { return vector<bool, N>(b) | v; }
[OverloadRank(-10)] vector<bool, N> or<let N : int>(vector<bool, N> v, bool b) { return v | vector<bool, N>(b); }

/// Takes the bits of a value for those of another type.
[__op("bitcast")] T bit_cast<T, U>(U value);
// The derivative goes through, because both types are the same wherever it is used.
[Differentiable] [__op("bitcast")] T __slang_noop_cast<T, U>(U u);
/// Takes the bits of a value for those of a type that can have another size.
[__op("reinterpret")] T reinterpret<T, U>(U value);

/// Makes a value of an interface from the number of its type and from its bits.
[__op("create_dyn")] T createDynamicObject<T, U>(uint typeId, U value);
/// All bits of the value are 0.
T createDynamicObject<T>(uint typeId) { return createDynamicObject<T, uint>(typeId, 0); }

[__op("splat")] Array<T, N> makeArrayFromElement<T, let N : int>(T element);

/// Stops the compilation when a condition does not hold.
[__magic("static_assert")] void static_assert(constexpr bool condition, NativeString errorMessage);

/// Uses a value for nothing, so that no warning says that it is unused.
[ForceInline] void unused<T>(inout T value) {}
/// Says that it is intended that nothing writes to a variable.
[__magic("nothing")] void unmodified<T>(out T value);

[require(cpp_cuda_glsl_hlsl_metal_spirv_llvm, printf)] [require(slangvm)] [__op("printf")] void printf<each T>(NativeString format, expand each T args);

/// Writes a text before the code, once for each different one.
[__op("header.prelude")] void __requirePrelude(constexpr String preludeText);

[__op("bitcast")] T __bitCast<T, U>(U value);
