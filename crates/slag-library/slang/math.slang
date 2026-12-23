// Mathematical functions, bits, packing, derivatives and barriers.

#define FLOAT __BuiltinFloatingPointType
#define INT __BuiltinIntegerType
#define NUMBER __BuiltinArithmeticType
#define LOGICAL __BuiltinLogicalType

#define VECTOR vector<T, N>
#define MATRIX_ matrix<T, N, M>
#define SCALARS(BOUND) <T : BOUND>
#define VECTORS(BOUND) <T : BOUND, let N : int>
#define MATRICES(BOUND) <T : BOUND, let N : int, let M : int>

// Each of these declares one instruction for scalars and vectors, or for matrices too.

#define UNARY2(NAME, OP, BOUND) \
    [__op(OP)] T NAME SCALARS(BOUND)(T x); \
    [__op(OP)] VECTOR NAME VECTORS(BOUND)(VECTOR x);
#define UNARY(NAME, OP, BOUND) \
    UNARY2(NAME, OP, BOUND) \
    [__op(OP)] MATRIX_ NAME MATRICES(BOUND)(MATRIX_ x);
#define TEST(NAME, OP, BOUND) \
    [__op(OP)] bool NAME SCALARS(BOUND)(T x); \
    [__op(OP)] vector<bool, N> NAME VECTORS(BOUND)(VECTOR x); \
    [__op(OP)] matrix<bool, N, M> NAME MATRICES(BOUND)(MATRIX_ x);
#define BINARY2(NAME, OP, BOUND, x, y) \
    [__op(OP)] T NAME SCALARS(BOUND)(T x, T y); \
    [__op(OP)] VECTOR NAME VECTORS(BOUND)(VECTOR x, VECTOR y);
#define BINARY(NAME, OP, BOUND, x, y) \
    BINARY2(NAME, OP, BOUND, x, y) \
    [__op(OP)] MATRIX_ NAME MATRICES(BOUND)(MATRIX_ x, MATRIX_ y);
#define TERNARY(NAME, OP, BOUND, x, y, z) \
    [__op(OP)] T NAME SCALARS(BOUND)(T x, T y, T z); \
    [__op(OP)] VECTOR NAME VECTORS(BOUND)(VECTOR x, VECTOR y, VECTOR z); \
    [__op(OP)] MATRIX_ NAME MATRICES(BOUND)(MATRIX_ x, MATRIX_ y, MATRIX_ z);

// The same for functions that are computed from others.

#define UNARY2_AS(NAME, BOUND, ...) \
    T NAME SCALARS(BOUND)(T x) { return __VA_ARGS__; } \
    VECTOR NAME VECTORS(BOUND)(VECTOR x) { return __VA_ARGS__; }
#define BINARY2_AS(NAME, BOUND, ...) \
    T NAME SCALARS(BOUND)(T x, T y) { return __VA_ARGS__; } \
    VECTOR NAME VECTORS(BOUND)(VECTOR x, VECTOR y) { return __VA_ARGS__; }
#define TERNARY2_AS(NAME, BOUND, ...) \
    T NAME SCALARS(BOUND)(T x, T y, T z) { return __VA_ARGS__; } \
    VECTOR NAME VECTORS(BOUND)(VECTOR x, VECTOR y, VECTOR z) { return __VA_ARGS__; }

#define PI 3.14159265358979323846L

// Elementwise functions.

UNARY(abs, "abs", FLOAT)
UNARY(abs, "abs", INT)
UNARY(acos, "acos", FLOAT)
UNARY(acosh, "acosh", FLOAT)
UNARY(asin, "asin", FLOAT)
UNARY(asinh, "asinh", FLOAT)
UNARY(atan, "atan", FLOAT)
UNARY(atanh, "atanh", FLOAT)
UNARY(ceil, "ceil", FLOAT)
UNARY(cos, "cos", FLOAT)
UNARY(cosh, "cosh", FLOAT)
UNARY(degrees, "degrees", FLOAT)
UNARY(exp, "exp", FLOAT)
UNARY(exp2, "exp2", FLOAT)
UNARY(exp10, "exp10", FLOAT)
UNARY(floor, "floor", FLOAT)
UNARY(frac, "frac", FLOAT)
UNARY(log, "log", FLOAT)
UNARY(log10, "log10", FLOAT)
UNARY(log2, "log2", FLOAT)
UNARY(radians, "radians", FLOAT)
UNARY(rcp, "rcp", FLOAT)
UNARY(round, "round", FLOAT)
UNARY(rsqrt, "rsqrt", FLOAT)
UNARY(saturate, "saturate", FLOAT)
UNARY(sin, "sin", FLOAT)
UNARY(sinh, "sinh", FLOAT)
UNARY(sqrt, "sqrt", FLOAT)
UNARY(tan, "tan", FLOAT)
UNARY(tanh, "tanh", FLOAT)
UNARY(trunc, "trunc", FLOAT)
UNARY2(fabs, "abs", FLOAT)
UNARY2(fract, "frac", FLOAT)
UNARY2(rint, "round", FLOAT)
UNARY2_AS(cospi, FLOAT, cos(x * __cast<T>(PI)))
UNARY2_AS(sinpi, FLOAT, sin(x * __cast<T>(PI)))
UNARY2_AS(tanpi, FLOAT, tan(x * __cast<T>(PI)))

TEST(isfinite, "isfinite", FLOAT)
TEST(isinf, "isinf", FLOAT)
TEST(isnan, "isnan", FLOAT)

BINARY(atan2, "atan2", FLOAT, y, x)
BINARY(fmod, "rem", FLOAT, x, y)
BINARY(pow, "pow", FLOAT, x, y)
BINARY(step, "step", FLOAT, y, x)
BINARY(ldexp, "ldexp", FLOAT, x, exp)
[__op("ldexp")] T ldexp<T : FLOAT, E : INT>(T x, E exp);
[__op("ldexp")] VECTOR ldexp<T : FLOAT, E : INT, let N : int>(VECTOR x, vector<E, N> exp);
BINARY2(powr, "pow", FLOAT, x, y)
BINARY2(divide, "div", FLOAT, x, y)
BINARY2(fmax, "max", FLOAT, x, y)
BINARY2(fmin, "min", FLOAT, x, y)
BINARY2_AS(fdim, FLOAT, max(x - y, __cast<T>(0)))

TERNARY(clamp, "clamp", FLOAT, x, minBound, maxBound)
TERNARY(clamp, "clamp", INT, x, minBound, maxBound)
TERNARY(fma, "fma", FLOAT, a, b, c)
TERNARY(lerp, "lerp", FLOAT, x, y, s)
TERNARY(mad, "mad", FLOAT, mvalue, avalue, bvalue)
TERNARY(mad, "mad", INT, mvalue, avalue, bvalue)
TERNARY(smoothstep, "smoothstep", FLOAT, min, max, x)
TERNARY2_AS(max3, FLOAT, max(x, max(y, z)))
TERNARY2_AS(min3, FLOAT, min(x, min(y, z)))
TERNARY2_AS(fmax3, FLOAT, max(x, max(y, z)))
TERNARY2_AS(fmin3, FLOAT, min(x, min(y, z)))
TERNARY2_AS(median3, FLOAT, max(min(x, y), min(max(x, y), z)))
TERNARY2_AS(fmedian3, FLOAT, max(min(x, y), min(max(x, y), z)))

// The versions with a lower rank take the types that the others leave out.
#define EXTREMUM(NAME, OP, METHOD) \
    BINARY2(NAME, OP, FLOAT, x, y) \
    BINARY2(NAME, OP, INT, x, y) \
    [__op(OP)] matrix<T, N, M, L> NAME<T : FLOAT, let N : int, let M : int, let L : MatrixLayoutMode>(matrix<T, N, M, L> x, matrix<T, N, M, L> y); \
    [__op(OP)] matrix<T, N, M, L> NAME<T : INT, let N : int, let M : int, let L : MatrixLayoutMode>(matrix<T, N, M, L> x, matrix<T, N, M, L> y); \
    [OverloadRank(-1)] [__op(OP)] VECTOR NAME VECTORS(NUMBER)(VECTOR x, VECTOR y); \
    [OverloadRank(-1)] [__op(OP)] matrix<T, N, M, L> NAME<T : NUMBER, let N : int, let M : int, let L : MatrixLayoutMode>(matrix<T, N, M, L> x, matrix<T, N, M, L> y); \
    [OverloadRank(-11)] T NAME<T : IFloat>(T x, T y) { return x.METHOD(y); } \
    [OverloadRank(-12)] T NAME<T : IInteger>(T x, T y) { return x.METHOD(y); }

EXTREMUM(max, "max", __max)
EXTREMUM(min, "min", __min)
[OverloadRank(-13)] T max<T : IComparable>(T x, T y) { return x.lessThan(y) ? y : x; }
[OverloadRank(-13)] T min<T : IComparable>(T x, T y) { return x.lessThan(y) ? x : y; }

[__op("sign")] T __sign<T>(T x);
int sign SCALARS(__BuiltinSignedArithmeticType)(T x) { return __cast<int>(__sign(x)); }
vector<int, N> sign VECTORS(__BuiltinSignedArithmeticType)(VECTOR x) { return __cast<vector<int, N>>(__sign(x)); }
matrix<int, N, M> sign MATRICES(__BuiltinSignedArithmeticType)(MATRIX_ x) { return __cast<matrix<int, N, M>>(__sign(x)); }

// The bits of a float, for the two functions that look at them.
#define BITS vector<T.__Bits, N>

T copysign SCALARS(FLOAT)(T x, T y)
{
    return copysign(vector<T, 1>(x), vector<T, 1>(y)).x;
}
VECTOR copysign VECTORS(FLOAT)(VECTOR x, VECTOR y)
{
    BITS size = BITS(__cast<T.__Bits>(-1)) >> 1;
    return __bitCast<VECTOR>(__bitCast<BITS>(x) & size | __bitCast<BITS>(y) & ~size);
}

T nextafter SCALARS(FLOAT)(T x, T y)
{
    if (x == y)
        return y;
    if (isnan(x) || isnan(y))
        return x + y;
    if (x == __cast<T>(0))
        return copysign(__bitCast<T>(__cast<T.__Bits>(1)), y);
    // The numbers of one sign have the order of their bits, so the next larger one is one more.
    bool grows = (x < y) == (x > __cast<T>(0));
    return __bitCast<T>(__bitCast<T.__Bits>(x) + __cast<T.__Bits>(grows ? 1 : -1));
}
VECTOR nextafter VECTORS(FLOAT)(VECTOR x, VECTOR y)
{
    VECTOR result;
    for (int i = 0; i < N; i++)
        result[i] = nextafter(x[i], y[i]);
    return result;
}

void sincos SCALARS(FLOAT)(T x, out T s, out T c)
{
    s = sin(x);
    c = cos(x);
}
void sincos VECTORS(FLOAT)(VECTOR x, out VECTOR s, out VECTOR c)
{
    s = sin(x);
    c = cos(x);
}
void sincos<T : FLOAT, let N : int, let M : int, let L1 : MatrixLayoutMode, let L2 : MatrixLayoutMode>(MATRIX_ x, out matrix<T, N, M, L1> s, out matrix<T, N, M, L2> c)
{
    s = sin(x);
    c = cos(x);
}

[__op("modf")] T __modf<T>(T x, out T whole);
[__op("modf")] T modf SCALARS(FLOAT)(T x, out T ip);
[__op("modf")] VECTOR modf VECTORS(FLOAT)(VECTOR x, out VECTOR ip);
MATRIX_ modf<T : FLOAT, let N : int, let M : int, let L : MatrixLayoutMode>(MATRIX_ x, out matrix<T, N, M, L> ip)
{
    MATRIX_ whole;
    MATRIX_ fraction = __modf(x, whole);
    ip = whole;
    return fraction;
}
T modf SCALARS(FLOAT)(T x, out int ip)
{
    T whole;
    T fraction = __modf(x, whole);
    ip = __cast<int>(whole);
    return fraction;
}
VECTOR modf VECTORS(FLOAT)(VECTOR x, out vector<int, N> ip)
{
    VECTOR whole;
    VECTOR fraction = __modf(x, whole);
    ip = __cast<vector<int, N>>(whole);
    return fraction;
}
MATRIX_ modf<T : FLOAT, let N : int, let M : int, let L : MatrixLayoutMode>(MATRIX_ x, out matrix<int, N, M, L> ip)
{
    MATRIX_ whole;
    MATRIX_ fraction = __modf(x, whole);
    ip = __cast<matrix<int, N, M, L>>(whole);
    return fraction;
}

[__op("frexp")] T frexp SCALARS(FLOAT)(T x, out int exp);
[__op("frexp")] VECTOR frexp VECTORS(FLOAT)(VECTOR x, out vector<int, N> exp);
MATRIX_ frexp<T : FLOAT, let N : int, let M : int, let L : MatrixLayoutMode>(MATRIX_ x, out matrix<int, N, M, L> exp)
{
    MATRIX_ mantissa;
    for (int i = 0; i < N; i++)
    {
        vector<int, M> e;
        mantissa[i] = frexp(x[i], e);
        exp[i] = e;
    }
    return mantissa;
}

// Tests of whole vectors.

[__op("any")] bool __any<let N : int>(vector<bool, N> x);
[__op("all")] bool __all<let N : int>(vector<bool, N> x);

[__op("cast")] bool any SCALARS(__BuiltinType)(T x);
bool any VECTORS(__BuiltinType)(VECTOR x) { return __any(__cast<vector<bool, N>>(x)); }
bool any MATRICES(__BuiltinType)(MATRIX_ x)
{
    bool result = false;
    for (int i = 0; i < N; i++)
        result = result || any(x[i]);
    return result;
}

[__op("cast")] bool all SCALARS(__BuiltinType)(T x);
bool all VECTORS(__BuiltinType)(VECTOR x) { return __all(__cast<vector<bool, N>>(x)); }
bool all MATRICES(__BuiltinType)(MATRIX_ x)
{
    bool result = true;
    for (int i = 0; i < N; i++)
        result = result && all(x[i]);
    return result;
}

void clip SCALARS(FLOAT)(T x)
{
    if (x < __cast<T>(0))
        discard;
}
void clip VECTORS(FLOAT)(VECTOR x)
{
    if (any(x < __cast<T>(0)))
        discard;
}
void clip MATRICES(FLOAT)(MATRIX_ x)
{
    if (any(x < __cast<T>(0)))
        discard;
}

// Geometry.

[__op("dot")] T dot SCALARS(FLOAT)(T x, T y);
[__op("dot")] T dot VECTORS(FLOAT)(VECTOR x, VECTOR y);
[__op("dot")] T dot VECTORS(INT)(VECTOR x, VECTOR y);
[OverloadRank(-1)] [__op("dot")] T dot VECTORS(NUMBER)(VECTOR x, VECTOR y);

[__op("cross")] vector<T, 3> cross SCALARS(FLOAT)(vector<T, 3> left, vector<T, 3> right);
vector<T, 3> cross SCALARS(INT)(vector<T, 3> left, vector<T, 3> right)
{
    return left.yzx * right.zxy - left.zxy * right.yzx;
}

[__op("length")] T length SCALARS(FLOAT)(T x);
[__op("length")] T length VECTORS(FLOAT)(VECTOR x);
[__op("distance")] T distance SCALARS(FLOAT)(T x, T y);
[__op("distance")] T distance VECTORS(FLOAT)(VECTOR x, VECTOR y);
UNARY2(normalize, "normalize", FLOAT)
BINARY2(reflect, "reflect", FLOAT, i, n)
[__op("refract")] T refract SCALARS(FLOAT)(T i, T n, T eta);
[__op("refract")] VECTOR refract VECTORS(FLOAT)(VECTOR i, VECTOR n, T eta);
[__op("faceforward")] VECTOR faceforward VECTORS(FLOAT)(VECTOR n, VECTOR i, VECTOR ng);

[__op("transpose")] matrix<T, M, N> transpose MATRICES(FLOAT)(MATRIX_ x);
[__op("transpose")] matrix<T, M, N> transpose MATRICES(INT)(MATRIX_ x);
[OverloadRank(-1)] [__op("transpose")] matrix<T, M, N> transpose MATRICES(LOGICAL)(MATRIX_ x);

[__op("determinant")] T determinant VECTORS(FLOAT)(matrix<T, N, N> m);
T determinant VECTORS(INT)(matrix<T, N, N> m)
{
    // Element `set` is the determinant of the first rows with the columns in that set.
    // Only sums and products appear, so the result is right even where numbers wrap around.
    T minors[16];
    minors[0] = __cast<T>(1);
    for (int set = 1; set < 1 << N; set++)
    {
        T sum = __cast<T>(0);
        int row = countbits(set) - 1;
        for (int column = 0; column < N; column++)
        {
            if ((set >> column & 1) == 0)
                continue;
            T product = m[row][column] * minors[set ^ 1 << column];
            bool negative = (countbits(set >> column + 1) & 1) != 0;
            sum = negative ? sum - product : sum + product;
        }
        minors[set] = sum;
    }
    return minors[(1 << N) - 1];
}

// Products.

[__op("mul")] T __product<T>(T x, T y);

[__op("mul")] T mul SCALARS(NUMBER)(T x, T y);
VECTOR mul VECTORS(NUMBER)(VECTOR x, T y) { return __product(x, VECTOR(y)); }
VECTOR mul VECTORS(NUMBER)(T x, VECTOR y) { return __product(VECTOR(x), y); }
MATRIX_ mul MATRICES(NUMBER)(MATRIX_ x, T y) { return __product(x, MATRIX_(y)); }
MATRIX_ mul MATRICES(NUMBER)(T x, MATRIX_ y) { return __product(MATRIX_(x), y); }
[__op("dot")] T mul VECTORS(FLOAT)(VECTOR x, VECTOR y);
[__op("dot")] T mul VECTORS(INT)(VECTOR x, VECTOR y);
[__op("matmul")] vector<T, M> mul MATRICES(FLOAT)(VECTOR left, MATRIX_ right);
[__op("matmul")] vector<T, M> mul MATRICES(INT)(VECTOR left, MATRIX_ right);
[__op("matmul")] VECTOR mul MATRICES(FLOAT)(MATRIX_ left, vector<T, M> right);
[__op("matmul")] VECTOR mul MATRICES(INT)(MATRIX_ left, vector<T, M> right);
[__op("matmul")] matrix<T, R, C> mul<T : FLOAT, let R : int, let N : int, let C : int>(matrix<T, R, N> left, matrix<T, N, C> right);
[__op("matmul")] matrix<T, R, C> mul<T : INT, let R : int, let N : int, let C : int>(matrix<T, R, N> left, matrix<T, N, C> right);

// For `bool`, a sum of products is an `or` of `and`s.

[OverloadRank(-1)]
vector<T, M> mul MATRICES(LOGICAL)(VECTOR left, MATRIX_ right)
{
    vector<T, M> result;
    for (int j = 0; j < M; j++)
    {
        T sum = __cast<T>(false);
        for (int i = 0; i < N; i++)
            sum = sum | left[i] & right[i][j];
        result[j] = sum;
    }
    return result;
}
[OverloadRank(-1)]
VECTOR mul MATRICES(LOGICAL)(MATRIX_ left, vector<T, M> right)
{
    VECTOR result;
    for (int i = 0; i < N; i++)
    {
        T sum = __cast<T>(false);
        for (int j = 0; j < M; j++)
            sum = sum | left[i][j] & right[j];
        result[i] = sum;
    }
    return result;
}
[OverloadRank(-1)]
matrix<T, R, C> mul<T : LOGICAL, let R : int, let N : int, let C : int>(matrix<T, R, N> left, matrix<T, N, C> right)
{
    matrix<T, R, C> result;
    for (int r = 0; r < R; r++)
        result[r] = mul(left[r], right);
    return result;
}

// The same bits as another type.

#define SAME_BITS(NAME, TO, FROM) \
    [__op("bitcast")] TO NAME(FROM x); \
    [__op("bitcast")] vector<TO, N> NAME<let N : int>(vector<FROM, N> x); \
    matrix<TO, N, M> NAME<let N : int, let M : int>(matrix<FROM, N, M> x) \
    { \
        matrix<TO, N, M> result; \
        for (int i = 0; i < N; i++) \
            result[i] = NAME(x[i]); \
        return result; \
    }
#define UNCHANGED(NAME, TYPE) \
    TYPE NAME(TYPE x) { return x; } \
    vector<TYPE, N> NAME<let N : int>(vector<TYPE, N> x) { return x; } \
    matrix<TYPE, N, M> NAME<let N : int, let M : int>(matrix<TYPE, N, M> x) { return x; }

SAME_BITS(asfloat, float, int)
SAME_BITS(asfloat, float, uint)
UNCHANGED(asfloat, float)
SAME_BITS(asint, int, float)
SAME_BITS(asint, int, uint)
UNCHANGED(asint, int)
SAME_BITS(asuint, uint, float)
SAME_BITS(asuint, uint, int)
UNCHANGED(asuint, uint)
SAME_BITS(asfloat16, half, uint16_t)
SAME_BITS(asfloat16, half, int16_t)
UNCHANGED(asfloat16, half)
SAME_BITS(asint16, int16_t, uint16_t)
SAME_BITS(asint16, int16_t, half)
UNCHANGED(asint16, int16_t)
SAME_BITS(asuint16, uint16_t, int16_t)
SAME_BITS(asuint16, uint16_t, half)
UNCHANGED(asuint16, uint16_t)

double asdouble(uint lowbits, uint highbits) { return __bitCast<double>(uint2(lowbits, highbits)); }
double2 asdouble(uint2 lowbits, uint2 highbits)
{
    return double2(asdouble(lowbits.x, highbits.x), asdouble(lowbits.y, highbits.y));
}
void asuint(double value, out uint lowbits, out uint highbits)
{
    uint2 bits = __bitCast<uint2>(value);
    lowbits = bits.x;
    highbits = bits.y;
}

[__op("f16tof32")] float f16tof32(uint value);
[__op("f16tof32")] vector<float, N> f16tof32<let N : int>(vector<uint, N> value);
[__op("cast")] float f16tof32(float16_t value);
[__op("cast")] vector<float, N> f16tof32<let N : int>(vector<float16_t, N> value);
[__op("f32tof16")] uint f32tof16(float value);
[__op("f32tof16")] vector<uint, N> f32tof16<let N : int>(vector<float, N> value);
[__op("cast")] float16_t f32tof16_(float value);
[__op("cast")] vector<float16_t, N> f32tof16_<let N : int>(vector<float, N> value);

// Bits.

#define COUNT(NAME, OP) \
    [__op(OP)] uint NAME SCALARS(INT)(T value); \
    [__op(OP)] vector<uint, N> NAME VECTORS(INT)(VECTOR value);

COUNT(countbits, "countbits")
COUNT(firstbithigh, "firstbithigh")
COUNT(firstbitlow, "firstbitlow")
UNARY2(reversebits, "reversebits", INT)

[__op("bitfield_extract")] T bitfieldExtract<T>(T value, uint offset, uint bits);
[__op("bitfield_insert")] T bitfieldInsert<T>(T base, T insert, uint offset, uint bits);

// Packing.

[__op("pack.unorm4x8")] uint packUnorm4x8(float4 unpackedValue);
[__op("pack.snorm4x8")] uint packSnorm4x8(float4 unpackedValue);
[__op("pack.unorm2x16")] uint packUnorm2x16(float2 unpackedValue);
[__op("pack.snorm2x16")] uint packSnorm2x16(float2 unpackedValue);
[__op("pack.half2x16")] uint packHalf2x16(float2 unpackedValue);
[__op("pack.uint4x8")] uint packUint4x8(uint4 unpackedValue);
[__op("pack.int4x8")] uint packInt4x8(int4 unpackedValue);
[__op("pack.clamp_u8")] uint packUint4x8Clamp(int4 unpackedValue);
[__op("pack.clamp_s8")] uint packInt4x8Clamp(int4 unpackedValue);
[__op("unpack.unorm4x8")] float4 unpackUnorm4x8ToFloat(uint packedValue);
[__op("unpack.snorm4x8")] float4 unpackSnorm4x8ToFloat(uint packedValue);
[__op("unpack.unorm2x16")] float2 unpackUnorm2x16ToFloat(uint packedValue);
[__op("unpack.snorm2x16")] float2 unpackSnorm2x16ToFloat(uint packedValue);
[__op("unpack.half2x16")] float2 unpackHalf2x16ToFloat(uint packedValue);
[__op("unpack.uint4x8")] uint4 unpackUint4x8ToUint32(uint packedValue);
[__op("unpack.int4x8")] int4 unpackInt4x8ToInt32(uint packedValue);

uint packUnorm4x8(half4 unpackedValue) { return packUnorm4x8(__cast<float4>(unpackedValue)); }
uint packSnorm4x8(half4 unpackedValue) { return packSnorm4x8(__cast<float4>(unpackedValue)); }
uint packUnorm2x16(half2 unpackedValue) { return packUnorm2x16(__cast<float2>(unpackedValue)); }
uint packSnorm2x16(half2 unpackedValue) { return packSnorm2x16(__cast<float2>(unpackedValue)); }
uint packHalf2x16(half2 unpackedValue) { return packHalf2x16(__cast<float2>(unpackedValue)); }
uint packUint4x8(uint16_t4 unpackedValue) { return packUint4x8(__cast<uint4>(unpackedValue)); }
uint packInt4x8(int16_t4 unpackedValue) { return packInt4x8(__cast<int4>(unpackedValue)); }
uint packUint4x8Clamp(int16_t4 unpackedValue) { return packUint4x8Clamp(__cast<int4>(unpackedValue)); }
uint packInt4x8Clamp(int16_t4 unpackedValue) { return packInt4x8Clamp(__cast<int4>(unpackedValue)); }
half4 unpackUnorm4x8ToHalf(uint packedValue) { return __cast<half4>(unpackUnorm4x8ToFloat(packedValue)); }
half4 unpackSnorm4x8ToHalf(uint packedValue) { return __cast<half4>(unpackSnorm4x8ToFloat(packedValue)); }
half2 unpackUnorm2x16ToHalf(uint packedValue) { return __cast<half2>(unpackUnorm2x16ToFloat(packedValue)); }
half2 unpackSnorm2x16ToHalf(uint packedValue) { return __cast<half2>(unpackSnorm2x16ToFloat(packedValue)); }
half2 unpackHalf2x16ToHalf(uint packedValue) { return __cast<half2>(unpackHalf2x16ToFloat(packedValue)); }
uint16_t4 unpackUint4x8ToUint16(uint packedValue) { return __cast<uint16_t4>(unpackUint4x8ToUint32(packedValue)); }
int16_t4 unpackInt4x8ToInt16(uint packedValue) { return __cast<int16_t4>(unpackInt4x8ToInt32(packedValue)); }

uint dot4add_u8packed(uint x, uint y, uint acc)
{
    return dot(unpackUint4x8ToUint32(x), unpackUint4x8ToUint32(y)) + acc;
}
int dot4add_i8packed(uint x, uint y, int acc)
{
    return dot(unpackInt4x8ToInt32(x), unpackInt4x8ToInt32(y)) + acc;
}
float dot2add(half2 x, half2 y, float acc) { return dot(x, y) + acc; }

// Small functions from earlier versions of HLSL.

vector<T, 4> dst SCALARS(FLOAT)(vector<T, 4> x, vector<T, 4> y)
{
    return vector<T, 4>(__cast<T>(1), x.y * y.y, x.z, y.w);
}
float4 lit(float n_dot_l, float n_dot_h, float m)
{
    bool dark = n_dot_l < 0 || n_dot_h < 0;
    return float4(1, max(n_dot_l, 0.0f), dark ? 0.0f : pow(n_dot_h, m), 1);
}
int4 D3DCOLORtoUBYTE4(float4 color)
{
    // The factor lies slightly above 255, so that a full channel does not become 254 by rounding down.
    return __cast<int4>(color.zyxw * 255.001999f);
}
uint4 msad4(uint reference, uint2 source, uint4 accum)
{
    uint4 result = accum;
    for (int lane = 0; lane < 4; lane++)
    {
        for (int i = 0; i < 4; i++)
        {
            int at = lane + i;
            uint a = reference >> 8 * i & 0xFF;
            uint b = source[at / 4] >> 8 * (at % 4) & 0xFF;
            // A reference byte of zero is left out.
            if (a != 0)
                result[lane] += a > b ? a - b : b - a;
        }
    }
    return result;
}

// Differences between neighbouring pixels.

UNARY(ddx, "ddx", FLOAT)
UNARY(ddx_coarse, "ddx.coarse", FLOAT)
UNARY(ddx_fine, "ddx.fine", FLOAT)
UNARY(ddy, "ddy", FLOAT)
UNARY(ddy_coarse, "ddy.coarse", FLOAT)
UNARY(ddy_fine, "ddy.fine", FLOAT)
UNARY(fwidth, "fwidth", FLOAT)
UNARY(fwidth_coarse, "fwidth.coarse", FLOAT)
UNARY(fwidth_fine, "fwidth.fine", FLOAT)

// Threads.

[__op("barrier.shared.buffers.images.device")] void AllMemoryBarrier();
[__op("barrier.sync.shared.buffers.images.device")] void AllMemoryBarrierWithGroupSync();
[__op("barrier.buffers.images.device")] void DeviceMemoryBarrier();
[__op("barrier.sync.buffers.images.device")] void DeviceMemoryBarrierWithGroupSync();
[__op("barrier.shared")] void GroupMemoryBarrier();
[__op("barrier.sync.shared")] void GroupMemoryBarrierWithGroupSync();

[__op("nonuniform")] T NonUniformResourceIndex SCALARS(NUMBER)(T index);
T NonUniformResourceIndex<T>(T value) { return value; }
