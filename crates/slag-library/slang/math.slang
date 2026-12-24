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

// The targets of most functions.
#define ALL cpp_cuda_glsl_hlsl_metal_spirv_wgsl_llvm
#define NOT_WGSL cpp_cuda_glsl_hlsl_metal_spirv_llvm

// Everything that is declared with `NEEDS` needs what it stands for at that place of the file.
#define NEEDS

// Each of these declares one instruction for scalars and vectors, or for matrices too.
// `SMOOTH` functions have derivatives. Through a `FLAT` one none goes, and expecting one is a mistake.

#define SMOOTH [Differentiable]
#define FLAT

#define UNARY2(MARK, NAME, OP, BOUND) \
    NEEDS MARK [__op(OP)] T NAME SCALARS(BOUND)(T x); \
    NEEDS MARK [__op(OP)] VECTOR NAME VECTORS(BOUND)(VECTOR x);
#define UNARY_MATRIX(MARK, NAME, OP, BOUND) \
    NEEDS MARK [__op(OP)] MATRIX_ NAME MATRICES(BOUND)(MATRIX_ x);
#define UNARY(MARK, NAME, OP, BOUND) \
    UNARY2(MARK, NAME, OP, BOUND) \
    UNARY_MATRIX(MARK, NAME, OP, BOUND)
#define TEST(NAME, OP, BOUND) \
    NEEDS [__op(OP)] bool NAME SCALARS(BOUND)(T x); \
    NEEDS [__op(OP)] vector<bool, N> NAME VECTORS(BOUND)(VECTOR x); \
    NEEDS [__op(OP)] matrix<bool, N, M> NAME MATRICES(BOUND)(MATRIX_ x);
#define BINARY2(MARK, NAME, OP, BOUND, x, y) \
    NEEDS MARK [__op(OP)] T NAME SCALARS(BOUND)(T x, T y); \
    NEEDS MARK [__op(OP)] VECTOR NAME VECTORS(BOUND)(VECTOR x, VECTOR y);
#define BINARY(MARK, NAME, OP, BOUND, x, y) \
    BINARY2(MARK, NAME, OP, BOUND, x, y) \
    NEEDS MARK [__op(OP)] MATRIX_ NAME MATRICES(BOUND)(MATRIX_ x, MATRIX_ y);
#define TERNARY2(MARK, NAME, OP, BOUND, x, y, z) \
    NEEDS MARK [__op(OP)] T NAME SCALARS(BOUND)(T x, T y, T z); \
    NEEDS MARK [__op(OP)] VECTOR NAME VECTORS(BOUND)(VECTOR x, VECTOR y, VECTOR z);
#define TERNARY_MATRIX(MARK, NAME, OP, BOUND, x, y, z) \
    NEEDS MARK [__op(OP)] MATRIX_ NAME MATRICES(BOUND)(MATRIX_ x, MATRIX_ y, MATRIX_ z);
#define TERNARY(MARK, NAME, OP, BOUND, x, y, z) \
    TERNARY2(MARK, NAME, OP, BOUND, x, y, z) \
    TERNARY_MATRIX(MARK, NAME, OP, BOUND, x, y, z)

// The same for functions that are computed from others.

#define UNARY2_AS(NAME, BOUND, ...) \
    NEEDS T NAME SCALARS(BOUND)(T x) { return __VA_ARGS__; } \
    NEEDS VECTOR NAME VECTORS(BOUND)(VECTOR x) { return __VA_ARGS__; }
#define BINARY2_AS(NAME, BOUND, ...) \
    NEEDS T NAME SCALARS(BOUND)(T x, T y) { return __VA_ARGS__; } \
    NEEDS VECTOR NAME VECTORS(BOUND)(VECTOR x, VECTOR y) { return __VA_ARGS__; }
#define TERNARY2_AS(NAME, BOUND, ...) \
    NEEDS T NAME SCALARS(BOUND)(T x, T y, T z) { return __VA_ARGS__; } \
    NEEDS VECTOR NAME VECTORS(BOUND)(VECTOR x, VECTOR y, VECTOR z) { return __VA_ARGS__; }

#define PI 3.14159265358979323846L

// Elementwise functions.

#undef NEEDS
#define NEEDS [require(ALL, sm_4_0_version)]

UNARY(SMOOTH, abs, "abs", FLOAT)
UNARY(SMOOTH, abs, "abs", INT)
UNARY(SMOOTH, acos, "acos", FLOAT)
UNARY(SMOOTH, acosh, "acosh", FLOAT)
UNARY(SMOOTH, asin, "asin", FLOAT)
UNARY(SMOOTH, asinh, "asinh", FLOAT)
UNARY(SMOOTH, atan, "atan", FLOAT)
UNARY(SMOOTH, atanh, "atanh", FLOAT)
UNARY(FLAT, ceil, "ceil", FLOAT)
UNARY(SMOOTH, cos, "cos", FLOAT)
UNARY(SMOOTH, cosh, "cosh", FLOAT)
UNARY(SMOOTH, exp, "exp", FLOAT)
UNARY(SMOOTH, exp2, "exp2", FLOAT)
UNARY(SMOOTH, exp10, "exp10", FLOAT)
UNARY(FLAT, floor, "floor", FLOAT)
UNARY2(SMOOTH, frac, "frac", FLOAT)
UNARY_MATRIX(SMOOTH, frac, "frac", FLOAT)
UNARY(SMOOTH, log, "log", FLOAT)
UNARY2(SMOOTH, log10, "log10", FLOAT)
UNARY(SMOOTH, log2, "log2", FLOAT)
UNARY(SMOOTH, radians, "radians", FLOAT)
UNARY(SMOOTH, rcp, "rcp", FLOAT)
UNARY(FLAT, round, "round", FLOAT)
UNARY(SMOOTH, rsqrt, "rsqrt", FLOAT)
UNARY(SMOOTH, saturate, "saturate", FLOAT)
UNARY(SMOOTH, sin, "sin", FLOAT)
UNARY(SMOOTH, sinh, "sinh", FLOAT)
UNARY(SMOOTH, sqrt, "sqrt", FLOAT)
UNARY(SMOOTH, tan, "tan", FLOAT)
UNARY(SMOOTH, tanh, "tanh", FLOAT)
UNARY(FLAT, trunc, "trunc", FLOAT)
UNARY2(FLAT, fabs, "abs", FLOAT)
UNARY2(FLAT, fract, "frac", FLOAT)
UNARY2_AS(cospi, FLOAT, cos(x * __cast<T>(PI)))
UNARY2_AS(sinpi, FLOAT, sin(x * __cast<T>(PI)))
UNARY2_AS(tanpi, FLOAT, tan(x * __cast<T>(PI)))

TEST(isfinite, "isfinite", FLOAT)
TEST(isinf, "isinf", FLOAT)
TEST(isnan, "isnan", FLOAT)

BINARY(SMOOTH, atan2, "atan2", FLOAT, y, x)
BINARY(SMOOTH, fmod, "rem", FLOAT, x, y)
BINARY(SMOOTH, pow, "pow", FLOAT, x, y)
BINARY(FLAT, step, "step", FLOAT, y, x)
BINARY(FLAT, ldexp, "ldexp", FLOAT, x, exp)
NEEDS [__op("ldexp")] T ldexp<T : FLOAT, E : INT>(T x, E exp);
NEEDS [__op("ldexp")] VECTOR ldexp<T : FLOAT, E : INT, let N : int>(VECTOR x, vector<E, N> exp);
BINARY2(FLAT, powr, "pow", FLOAT, x, y)

TERNARY(SMOOTH, clamp, "clamp", FLOAT, x, minBound, maxBound)
TERNARY(SMOOTH, clamp, "clamp", INT, x, minBound, maxBound)
TERNARY(FLAT, smoothstep, "smoothstep", FLOAT, min, max, x)

#undef NEEDS
#define NEEDS [require(NOT_WGSL, sm_4_0_version)]

UNARY2(FLAT, rint, "round", FLOAT)
UNARY_MATRIX(SMOOTH, log10, "log10", FLOAT)
BINARY2(FLAT, fmax, "max", FLOAT, x, y)
BINARY2(FLAT, fmin, "min", FLOAT, x, y)
BINARY2_AS(fdim, FLOAT, max(x - y, __cast<T>(0)))
TERNARY2_AS(max3, FLOAT, max(x, max(y, z)))
TERNARY2_AS(min3, FLOAT, min(x, min(y, z)))
TERNARY2_AS(fmax3, FLOAT, max(x, max(y, z)))
TERNARY2_AS(fmin3, FLOAT, min(x, min(y, z)))
TERNARY2_AS(median3, FLOAT, max(min(x, y), min(max(x, y), z)))
TERNARY2_AS(fmedian3, FLOAT, max(min(x, y), min(max(x, y), z)))

#undef NEEDS
#define NEEDS [require(ALL, shader5_sm_5_0)]

TERNARY(SMOOTH, fma, "fma", FLOAT, a, b, c)
TERNARY2(SMOOTH, mad, "mad", FLOAT, mvalue, avalue, bvalue)

#undef NEEDS
#define NEEDS [require(NOT_WGSL, shader5_sm_5_0)]

TERNARY_MATRIX(SMOOTH, mad, "mad", FLOAT, mvalue, avalue, bvalue)

#undef NEEDS
#define NEEDS [require(cpp_cuda_glsl_hlsl_spirv_llvm, shader5_sm_5_0)]

TERNARY2(SMOOTH, mad, "mad", INT, mvalue, avalue, bvalue)
TERNARY_MATRIX(SMOOTH, mad, "mad", INT, mvalue, avalue, bvalue)

#undef NEEDS
#define NEEDS [require(ALL)]

UNARY(SMOOTH, degrees, "degrees", FLOAT)
BINARY2(FLAT, divide, "div", FLOAT, x, y)

#undef NEEDS
#define NEEDS

TERNARY(SMOOTH, lerp, "lerp", FLOAT, x, y, s)

#undef NEEDS
#define NEEDS [require(ALL, sm_4_0_version)]

// The versions with a lower rank take the types that the others leave out.
#define EXTREMUM(NAME, OP, METHOD) \
    BINARY2(SMOOTH, NAME, OP, FLOAT, x, y) \
    BINARY2(SMOOTH, NAME, OP, INT, x, y) \
    NEEDS [Differentiable] [__op(OP)] matrix<T, N, M, L> NAME<T : FLOAT, let N : int, let M : int, let L : MatrixLayoutMode>(matrix<T, N, M, L> x, matrix<T, N, M, L> y); \
    NEEDS [__op(OP)] matrix<T, N, M, L> NAME<T : INT, let N : int, let M : int, let L : MatrixLayoutMode>(matrix<T, N, M, L> x, matrix<T, N, M, L> y); \
    NEEDS [OverloadRank(-1)] [__op(OP)] VECTOR NAME VECTORS(NUMBER)(VECTOR x, VECTOR y); \
    NEEDS [OverloadRank(-1)] [__op(OP)] matrix<T, N, M, L> NAME<T : NUMBER, let N : int, let M : int, let L : MatrixLayoutMode>(matrix<T, N, M, L> x, matrix<T, N, M, L> y); \
    NEEDS [OverloadRank(-11)] [Differentiable] T NAME<T : IFloat>(T x, T y) { return x.METHOD(y); } \
    [ForceInline] NEEDS [OverloadRank(-12)] T NAME<T : IInteger>(T x, T y) { return x.METHOD(y); }

EXTREMUM(max, "max", __max)
EXTREMUM(min, "min", __min)
// A comparison cannot tell which of two numbers is none, and it looks only at the first component of a vector.
#define EXTREMUM_OF_ANY(NAME, OP, WHOLE, IF_LESS, IF_NOT) \
    [__op(OP)] T WHOLE<T>(T x, T y); \
    NEEDS [OverloadRank(-13)] T NAME<T : IComparable>(T x, T y) \
    { \
        if (__isFloatingPoint<T>() || __isInt<T>()) \
            return WHOLE(x, y); \
        return x.lessThan(y) ? IF_LESS : IF_NOT; \
    }

EXTREMUM_OF_ANY(max, "max", __greatest, y, x)
EXTREMUM_OF_ANY(min, "min", __least, x, y)

[__op("sign")] T __sign<T>(T x);
int sign SCALARS(__BuiltinSignedArithmeticType)(T x) { return __cast<int>(__sign(x)); }
vector<int, N> sign VECTORS(__BuiltinSignedArithmeticType)(VECTOR x) { return __cast<vector<int, N>>(__sign(x)); }
NEEDS matrix<int, N, M> sign MATRICES(__BuiltinSignedArithmeticType)(MATRIX_ x) { return __cast<matrix<int, N, M>>(__sign(x)); }

// The bits of a float, for the two functions that look at them.
#define BITS vector<T.__Bits, N>

[require(ALL)]
[Differentiable]
T copysign SCALARS(FLOAT)(T x, T y)
{
    return copysign(vector<T, 1>(x), vector<T, 1>(y)).x;
}
[require(ALL)]
[Differentiable] [ForwardDerivative(__copysign_forward)] [BackwardDerivative(__copysign_backward)]
VECTOR copysign VECTORS(FLOAT)(VECTOR x, VECTOR y)
{
    BITS size = BITS(__cast<T.__Bits>(-1)) >> 1;
    return __bitCast<VECTOR>(__bitCast<BITS>(x) & size | __bitCast<BITS>(y) & ~size);
}

[require(NOT_WGSL, shader5_sm_4_0)]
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
[require(NOT_WGSL, shader5_sm_4_0)]
VECTOR nextafter VECTORS(FLOAT)(VECTOR x, VECTOR y)
{
    VECTOR result;
    for (int i = 0; i < N; i++)
        result[i] = nextafter(x[i], y[i]);
    return result;
}

NEEDS [Differentiable]
void sincos SCALARS(FLOAT)(T x, out T s, out T c)
{
    s = sin(x);
    c = cos(x);
}
NEEDS [Differentiable]
void sincos VECTORS(FLOAT)(VECTOR x, out VECTOR s, out VECTOR c)
{
    s = sin(x);
    c = cos(x);
}
NEEDS [Differentiable]
void sincos<T : FLOAT, let N : int, let M : int, let L1 : MatrixLayoutMode, let L2 : MatrixLayoutMode>(MATRIX_ x, out matrix<T, N, M, L1> s, out matrix<T, N, M, L2> c)
{
    s = sin(x);
    c = cos(x);
}

[__op("modf")] T __modf<T>(T x, out T whole);
NEEDS [__op("modf")] T modf SCALARS(FLOAT)(T x, out T ip);
NEEDS [__op("modf")] VECTOR modf VECTORS(FLOAT)(VECTOR x, out VECTOR ip);
[ForceInline] NEEDS MATRIX_ modf<T : FLOAT, let N : int, let M : int, let L : MatrixLayoutMode>(MATRIX_ x, out matrix<T, N, M, L> ip)
{
    MATRIX_ whole;
    MATRIX_ fraction = __modf(x, whole);
    ip = whole;
    return fraction;
}
[ForceInline] NEEDS T modf SCALARS(FLOAT)(T x, out int ip)
{
    T whole;
    T fraction = __modf(x, whole);
    ip = __cast<int>(whole);
    return fraction;
}
[ForceInline] NEEDS VECTOR modf VECTORS(FLOAT)(VECTOR x, out vector<int, N> ip)
{
    VECTOR whole;
    VECTOR fraction = __modf(x, whole);
    ip = __cast<vector<int, N>>(whole);
    return fraction;
}
[ForceInline] NEEDS MATRIX_ modf<T : FLOAT, let N : int, let M : int, let L : MatrixLayoutMode>(MATRIX_ x, out matrix<int, N, M, L> ip)
{
    MATRIX_ whole;
    MATRIX_ fraction = __modf(x, whole);
    ip = __cast<matrix<int, N, M, L>>(whole);
    return fraction;
}

NEEDS [__op("frexp")] T frexp SCALARS(FLOAT)(T x, out int exp);
NEEDS [__op("frexp")] VECTOR frexp VECTORS(FLOAT)(VECTOR x, out vector<int, N> exp);
[ForceInline] NEEDS MATRIX_ frexp<T : FLOAT, let N : int, let M : int, let L : MatrixLayoutMode>(MATRIX_ x, out matrix<int, N, M, L> exp)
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

[require(ALL)] [__op("cast")] bool any SCALARS(__BuiltinType)(T x);
[require(ALL)] bool any VECTORS(__BuiltinType)(VECTOR x) { return __any(__cast<vector<bool, N>>(x)); }
[require(ALL)] bool any MATRICES(__BuiltinType)(MATRIX_ x)
{
    bool result = false;
    for (int i = 0; i < N; i++)
        result = result || any(x[i]);
    return result;
}

[require(ALL)] [__op("cast")] bool all SCALARS(__BuiltinType)(T x);
[require(ALL)] bool all VECTORS(__BuiltinType)(VECTOR x) { return __all(__cast<vector<bool, N>>(x)); }
[require(ALL)] bool all MATRICES(__BuiltinType)(MATRIX_ x)
{
    bool result = true;
    for (int i = 0; i < N; i++)
        result = result && all(x[i]);
    return result;
}

[require(cpp_cuda_glsl_hlsl_spirv_wgsl, fragment)] void clip SCALARS(FLOAT)(T x)
{
    if (x < __cast<T>(0))
        discard;
}
[require(cpp_cuda_glsl_hlsl_spirv_wgsl, fragment)] void clip VECTORS(FLOAT)(VECTOR x)
{
    if (any(x < __cast<T>(0)))
        discard;
}
[require(cpp_cuda_glsl_hlsl_spirv_wgsl, fragment)] void clip MATRICES(FLOAT)(MATRIX_ x)
{
    if (any(x < __cast<T>(0)))
        discard;
}

// Geometry.

NEEDS [__op("dot")] T dot SCALARS(FLOAT)(T x, T y);
NEEDS [Differentiable] [__op("dot")] T dot VECTORS(FLOAT)(VECTOR x, VECTOR y);
NEEDS [__op("dot")] T dot VECTORS(INT)(VECTOR x, VECTOR y);
NEEDS [OverloadRank(-1)] [__op("dot")] T dot VECTORS(NUMBER)(VECTOR x, VECTOR y);

NEEDS [Differentiable] [__op("cross")] vector<T, 3> cross SCALARS(FLOAT)(vector<T, 3> left, vector<T, 3> right);
NEEDS vector<T, 3> cross SCALARS(INT)(vector<T, 3> left, vector<T, 3> right)
{
    return left.yzx * right.zxy - left.zxy * right.yzx;
}

NEEDS [__op("length")] T length SCALARS(FLOAT)(T x);
NEEDS [Differentiable] [__op("length")] T length VECTORS(FLOAT)(VECTOR x);
NEEDS [__op("distance")] T distance SCALARS(FLOAT)(T x, T y);
NEEDS [Differentiable] [__op("distance")] T distance VECTORS(FLOAT)(VECTOR x, VECTOR y);
NEEDS [__op("normalize")] T normalize SCALARS(FLOAT)(T x);
NEEDS [Differentiable] [__op("normalize")] VECTOR normalize VECTORS(FLOAT)(VECTOR x);
NEEDS [__op("reflect")] T reflect SCALARS(FLOAT)(T i, T n);
NEEDS [Differentiable] [__op("reflect")] VECTOR reflect VECTORS(FLOAT)(VECTOR i, VECTOR n);
NEEDS [__op("refract")] T refract SCALARS(FLOAT)(T i, T n, T eta);
NEEDS [Differentiable] [__op("refract")] VECTOR refract VECTORS(FLOAT)(VECTOR i, VECTOR n, T eta);
NEEDS [__op("faceforward")] VECTOR faceforward VECTORS(FLOAT)(VECTOR n, VECTOR i, VECTOR ng);

NEEDS [Differentiable] [__op("transpose")] matrix<T, M, N> transpose MATRICES(FLOAT)(MATRIX_ x);
NEEDS [__op("transpose")] matrix<T, M, N> transpose MATRICES(INT)(MATRIX_ x);
NEEDS [OverloadRank(-1)] [__op("transpose")] matrix<T, M, N> transpose MATRICES(LOGICAL)(MATRIX_ x);

[require(ALL)] [Differentiable] [__op("determinant")] T determinant VECTORS(FLOAT)(matrix<T, N, N> m);
[require(ALL)]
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

[require(NOT_WGSL, sm_4_0_version)] [__op("mul")] T mul SCALARS(NUMBER)(T x, T y);
[require(NOT_WGSL, sm_4_0_version)] [Differentiable] VECTOR mul VECTORS(NUMBER)(VECTOR x, T y) { return __product(x, VECTOR(y)); }
[require(NOT_WGSL, sm_4_0_version)] [Differentiable] VECTOR mul VECTORS(NUMBER)(T x, VECTOR y) { return __product(VECTOR(x), y); }
[require(NOT_WGSL, sm_4_0_version)] [Differentiable] MATRIX_ mul MATRICES(NUMBER)(MATRIX_ x, T y) { return __product(x, MATRIX_(y)); }
[require(NOT_WGSL, sm_4_0_version)] [Differentiable] MATRIX_ mul MATRICES(NUMBER)(T x, MATRIX_ y) { return __product(MATRIX_(x), y); }
NEEDS [__op("dot")] T mul VECTORS(FLOAT)(VECTOR x, VECTOR y);
NEEDS [__op("dot")] T mul VECTORS(INT)(VECTOR x, VECTOR y);
NEEDS [Differentiable] [__op("matmul")] vector<T, M> mul MATRICES(FLOAT)(VECTOR left, MATRIX_ right);
NEEDS [__op("matmul")] vector<T, M> mul MATRICES(INT)(VECTOR left, MATRIX_ right);
NEEDS [Differentiable] [__op("matmul")] VECTOR mul MATRICES(FLOAT)(MATRIX_ left, vector<T, M> right);
NEEDS [__op("matmul")] VECTOR mul MATRICES(INT)(MATRIX_ left, vector<T, M> right);
NEEDS [Differentiable] [__op("matmul")] matrix<T, R, C> mul<T : FLOAT, let R : int, let N : int, let C : int>(matrix<T, R, N> left, matrix<T, N, C> right);
NEEDS [__op("matmul")] matrix<T, R, C> mul<T : INT, let R : int, let N : int, let C : int>(matrix<T, R, N> left, matrix<T, N, C> right);

// For `bool`, a sum of products is an `or` of `and`s.

NEEDS [OverloadRank(-1)]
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
NEEDS [OverloadRank(-1)]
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
NEEDS [OverloadRank(-1)]
matrix<T, R, C> mul<T : LOGICAL, let R : int, let N : int, let C : int>(matrix<T, R, N> left, matrix<T, N, C> right)
{
    matrix<T, R, C> result;
    for (int r = 0; r < R; r++)
        result[r] = mul(left[r], right);
    return result;
}

// The same bits as another type.

#define SAME_BITS1(NAME, TO, FROM) \
    NEEDS [__op("bitcast")] TO NAME(FROM x);
#define SAME_BITS_VECTOR(NAME, TO, FROM) \
    NEEDS [__op("bitcast")] vector<TO, N> NAME<let N : int>(vector<FROM, N> x);
#define SAME_BITS2(NAME, TO, FROM) \
    SAME_BITS1(NAME, TO, FROM) \
    SAME_BITS_VECTOR(NAME, TO, FROM)
#define SAME_BITS_MATRIX(NAME, TO, FROM) \
    NEEDS matrix<TO, N, M> NAME<let N : int, let M : int>(matrix<FROM, N, M> x) \
    { \
        matrix<TO, N, M> result; \
        for (int i = 0; i < N; i++) \
            result[i] = NAME(x[i]); \
        return result; \
    }
#define SAME_BITS(NAME, TO, FROM) \
    SAME_BITS2(NAME, TO, FROM) \
    SAME_BITS_MATRIX(NAME, TO, FROM)
#define UNCHANGED(NAME, TYPE) \
    [__unsafeForceInlineEarly] TYPE NAME(TYPE x) { return x; } \
    [__unsafeForceInlineEarly] vector<TYPE, N> NAME<let N : int>(vector<TYPE, N> x) { return x; } \
    [__unsafeForceInlineEarly] matrix<TYPE, N, M> NAME<let N : int, let M : int>(matrix<TYPE, N, M> x) { return x; }

UNCHANGED(asfloat, float)
UNCHANGED(asint, int)
UNCHANGED(asuint, uint)
UNCHANGED(asfloat16, half)
UNCHANGED(asint16, int16_t)
UNCHANGED(asuint16, uint16_t)

#undef NEEDS
#define NEEDS [require(ALL, shader5_sm_4_0)]

SAME_BITS2(asfloat, float, int)
SAME_BITS2(asfloat, float, uint)
SAME_BITS2(asint, int, float)
SAME_BITS2(asint, int, uint)
SAME_BITS2(asuint, uint, float)
SAME_BITS2(asuint, uint, int)

#undef NEEDS
#define NEEDS [require(NOT_WGSL, shader5_sm_4_0)]

SAME_BITS_MATRIX(asint, int, float)
SAME_BITS_MATRIX(asint, int, uint)
SAME_BITS_MATRIX(asuint, uint, float)
SAME_BITS_MATRIX(asuint, uint, int)

#undef NEEDS
#define NEEDS [require(NOT_WGSL, shader5_sm_5_0)]

SAME_BITS_MATRIX(asfloat, float, int)
SAME_BITS_MATRIX(asfloat, float, uint)

#undef NEEDS
#define NEEDS

SAME_BITS(asint16, int16_t, uint16_t)
SAME_BITS(asuint16, uint16_t, int16_t)

#undef NEEDS
#define NEEDS [require(cuda_hlsl_metal_spirv)] [require(cpp_glsl, shader5_sm_5_0)]

SAME_BITS1(asfloat16, half, int16_t)
SAME_BITS1(asint16, int16_t, half)

#undef NEEDS
#define NEEDS [require(hlsl_spirv)] [require(metal)] [require(cpp_glsl, shader5_sm_5_0)] [require(cuda, shader5_sm_5_0)]

SAME_BITS_VECTOR(asfloat16, half, int16_t)

#undef NEEDS
#define NEEDS [require(hlsl_spirv)] [require(cpp_glsl, shader5_sm_5_0)] [require(cuda, shader5_sm_5_0)]

SAME_BITS_VECTOR(asfloat16, half, uint16_t)
SAME_BITS_MATRIX(asfloat16, half, uint16_t)
SAME_BITS_MATRIX(asfloat16, half, int16_t)

#undef NEEDS
#define NEEDS [require(hlsl)] [require(metal)] [require(cpp_cuda_glsl_spirv, shader5_sm_5_0)]

SAME_BITS_VECTOR(asint16, int16_t, half)

#undef NEEDS
#define NEEDS [require(hlsl)] [require(cpp_cuda_glsl_spirv, shader5_sm_5_0)]

SAME_BITS_MATRIX(asint16, int16_t, half)

#undef NEEDS
#define NEEDS [require(cpp_cuda_glsl_hlsl_spirv_llvm, shader5_sm_5_0)]

SAME_BITS1(asfloat16, half, uint16_t)
SAME_BITS2(asuint16, uint16_t, half)

NEEDS double asdouble(uint lowbits, uint highbits) { return __bitCast<double>(uint2(lowbits, highbits)); }
NEEDS double2 asdouble(uint2 lowbits, uint2 highbits)
{
    return double2(asdouble(lowbits.x, highbits.x), asdouble(lowbits.y, highbits.y));
}

#undef NEEDS
#define NEEDS [require(cpp_cuda_glsl_hlsl_spirv, shader5_sm_5_0)]

SAME_BITS_MATRIX(asuint16, uint16_t, half)

[require(cpp_cuda_glsl_hlsl_spirv_llvm, shader5_sm_4_0)]
void asuint(double value, out uint lowbits, out uint highbits)
{
    uint2 bits = __bitCast<uint2>(value);
    lowbits = bits.x;
    highbits = bits.y;
}

#undef NEEDS
#define NEEDS [require(ALL, shader5_sm_5_0)]

NEEDS [__op("f16tof32")] float f16tof32(uint value);
NEEDS [__op("f16tof32")] vector<float, N> f16tof32<let N : int>(vector<uint, N> value);
NEEDS [__op("cast")] float f16tof32(float16_t value);
NEEDS [__op("cast")] vector<float, N> f16tof32<let N : int>(vector<float16_t, N> value);
NEEDS [__op("f32tof16")] uint f32tof16(float value);
NEEDS [__op("f32tof16")] vector<uint, N> f32tof16<let N : int>(vector<float, N> value);
[require(cuda_glsl_metal_spirv_wgsl_llvm, shader5_sm_5_0)] [__op("cast")] float16_t f32tof16_(float value);
[require(cuda_glsl_metal_spirv_wgsl_llvm, shader5_sm_5_0)] [__op("cast")] vector<float16_t, N> f32tof16_<let N : int>(vector<float, N> value);

// Bits.

#define COUNT(NAME, OP) \
    NEEDS [__op(OP)] uint NAME SCALARS(INT)(T value); \
    NEEDS [__op(OP)] vector<uint, N> NAME VECTORS(INT)(VECTOR value);

COUNT(countbits, "countbits")
COUNT(firstbithigh, "firstbithigh")
COUNT(firstbitlow, "firstbitlow")
UNARY2(FLAT, reversebits, "reversebits", INT)

[__op("bitfield_extract")] T bitfieldExtract<T>(T value, uint offset, uint bits);
[__op("bitfield_insert")] T bitfieldInsert<T>(T base, T insert, uint offset, uint bits);

// Packing.

#undef NEEDS
#define NEEDS [require(ALL, pack_vector)]

NEEDS [__op("pack.unorm4x8")] uint packUnorm4x8(float4 unpackedValue);
NEEDS [__op("pack.snorm4x8")] uint packSnorm4x8(float4 unpackedValue);
NEEDS [__op("pack.unorm2x16")] uint packUnorm2x16(float2 unpackedValue);
NEEDS [__op("pack.snorm2x16")] uint packSnorm2x16(float2 unpackedValue);
NEEDS [__op("pack.half2x16")] uint packHalf2x16(float2 unpackedValue);
NEEDS [__op("pack.uint4x8")] uint packUint4x8(uint4 unpackedValue);
NEEDS [__op("pack.int4x8")] uint packInt4x8(int4 unpackedValue);
NEEDS [__op("pack.clamp_u8")] uint packUint4x8Clamp(int4 unpackedValue);
NEEDS [__op("pack.clamp_s8")] uint packInt4x8Clamp(int4 unpackedValue);
NEEDS [__op("unpack.unorm4x8")] float4 unpackUnorm4x8ToFloat(uint packedValue);
NEEDS [__op("unpack.snorm4x8")] float4 unpackSnorm4x8ToFloat(uint packedValue);
NEEDS [__op("unpack.unorm2x16")] float2 unpackUnorm2x16ToFloat(uint packedValue);
NEEDS [__op("unpack.snorm2x16")] float2 unpackSnorm2x16ToFloat(uint packedValue);
NEEDS [__op("unpack.half2x16")] float2 unpackHalf2x16ToFloat(uint packedValue);
NEEDS [__op("unpack.uint4x8")] uint4 unpackUint4x8ToUint32(uint packedValue);
NEEDS [__op("unpack.int4x8")] int4 unpackInt4x8ToInt32(uint packedValue);

NEEDS uint packUnorm4x8(half4 unpackedValue) { return packUnorm4x8(__cast<float4>(unpackedValue)); }
NEEDS uint packSnorm4x8(half4 unpackedValue) { return packSnorm4x8(__cast<float4>(unpackedValue)); }
NEEDS uint packUnorm2x16(half2 unpackedValue) { return packUnorm2x16(__cast<float2>(unpackedValue)); }
NEEDS uint packSnorm2x16(half2 unpackedValue) { return packSnorm2x16(__cast<float2>(unpackedValue)); }
NEEDS uint packHalf2x16(half2 unpackedValue) { return packHalf2x16(__cast<float2>(unpackedValue)); }
NEEDS uint packUint4x8(uint16_t4 unpackedValue) { return packUint4x8(__cast<uint4>(unpackedValue)); }
NEEDS uint packInt4x8(int16_t4 unpackedValue) { return packInt4x8(__cast<int4>(unpackedValue)); }
NEEDS uint packUint4x8Clamp(int16_t4 unpackedValue) { return packUint4x8Clamp(__cast<int4>(unpackedValue)); }
NEEDS uint packInt4x8Clamp(int16_t4 unpackedValue) { return packInt4x8Clamp(__cast<int4>(unpackedValue)); }
NEEDS half4 unpackUnorm4x8ToHalf(uint packedValue) { return __cast<half4>(unpackUnorm4x8ToFloat(packedValue)); }
NEEDS half4 unpackSnorm4x8ToHalf(uint packedValue) { return __cast<half4>(unpackSnorm4x8ToFloat(packedValue)); }
NEEDS half2 unpackUnorm2x16ToHalf(uint packedValue) { return __cast<half2>(unpackUnorm2x16ToFloat(packedValue)); }
NEEDS half2 unpackSnorm2x16ToHalf(uint packedValue) { return __cast<half2>(unpackSnorm2x16ToFloat(packedValue)); }
NEEDS half2 unpackHalf2x16ToHalf(uint packedValue) { return __cast<half2>(unpackHalf2x16ToFloat(packedValue)); }
NEEDS uint16_t4 unpackUint4x8ToUint16(uint packedValue) { return __cast<uint16_t4>(unpackUint4x8ToUint32(packedValue)); }
NEEDS int16_t4 unpackInt4x8ToInt16(uint packedValue) { return __cast<int16_t4>(unpackInt4x8ToInt32(packedValue)); }

typealias uint8_t4_packed = uint;
typealias int8_t4_packed = uint;

NEEDS [__op("pack.uint4x8")] uint8_t4_packed pack_u8(uint32_t4 unpackedValue);
NEEDS [__op("pack.int4x8")] int8_t4_packed pack_s8(int32_t4 unpackedValue);
NEEDS uint8_t4_packed pack_u8(uint16_t4 unpackedValue) { return packUint4x8(unpackedValue); }
NEEDS int8_t4_packed pack_s8(int16_t4 unpackedValue) { return packInt4x8(unpackedValue); }
NEEDS [__op("pack.clamp_u8")] uint8_t4_packed pack_clamp_u8(int32_t4 unpackedValue);
NEEDS [__op("pack.clamp_s8")] int8_t4_packed pack_clamp_s8(int32_t4 unpackedValue);
NEEDS uint8_t4_packed pack_clamp_u8(int16_t4 unpackedValue) { return packUint4x8Clamp(unpackedValue); }
NEEDS int8_t4_packed pack_clamp_s8(int16_t4 unpackedValue) { return packInt4x8Clamp(unpackedValue); }
NEEDS [__op("unpack.uint4x8")] uint32_t4 unpack_u8u32(uint8_t4_packed packed);
NEEDS [__op("unpack.int4x8")] int32_t4 unpack_s8s32(int8_t4_packed packed);
NEEDS uint16_t4 unpack_u8u16(uint8_t4_packed packed) { return unpackUint4x8ToUint16(packed); }
NEEDS int16_t4 unpack_s8s16(int8_t4_packed packed) { return unpackInt4x8ToInt16(packed); }

[require(ALL, sm_6_4)] uint dot4add_u8packed(uint x, uint y, uint acc)
{
    return dot(unpackUint4x8ToUint32(x), unpackUint4x8ToUint32(y)) + acc;
}
[require(ALL, sm_6_4)] int dot4add_i8packed(uint x, uint y, int acc)
{
    return dot(unpackInt4x8ToInt32(x), unpackInt4x8ToInt32(y)) + acc;
}
[ForceInline] [require(ALL, sm_6_4)] float dot2add(half2 x, half2 y, float acc) { return dot(x, y) + acc; }

// Small functions from earlier versions of HLSL.

[Differentiable]
vector<T, 4> dst SCALARS(FLOAT)(vector<T, 4> x, vector<T, 4> y)
{
    return vector<T, 4>(__cast<T>(1), x.y * y.y, x.z, y.w);
}
[require(NOT_WGSL, sm_4_0_version)] [Differentiable]
float4 lit(float n_dot_l, float n_dot_h, float m)
{
    bool dark = n_dot_l < 0 || n_dot_h < 0;
    return float4(1, max(n_dot_l, 0.0f), dark ? 0.0f : pow(n_dot_h, m), 1);
}
[require(ALL, sm_4_0_version)] int4 D3DCOLORtoUBYTE4(float4 color)
{
    // The factor lies slightly above 255, so that a full channel does not become 254 by rounding down.
    return __cast<int4>(color.zyxw * 255.001999f);
}
[require(cpp_cuda_glsl_hlsl_spirv_llvm, sm_4_0_version)] uint4 msad4(uint reference, uint2 source, uint4 accum)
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

#undef NEEDS
#define NEEDS [require(cpp_cuda_glsl_hlsl_metal_spirv_wgsl, fragmentprocessing)]

UNARY(FLAT, ddx, "ddx", FLOAT)
UNARY(FLAT, ddy, "ddy", FLOAT)

#undef NEEDS
#define NEEDS [require(glsl_hlsl_metal_spirv_wgsl, fragmentprocessing)]

UNARY(FLAT, fwidth, "fwidth", FLOAT)

#undef NEEDS
#define NEEDS [require(glsl_hlsl_spirv_wgsl, fragmentprocessing_derivativecontrol)]

UNARY(FLAT, ddx_coarse, "ddx.coarse", FLOAT)
UNARY(FLAT, ddx_fine, "ddx.fine", FLOAT)
UNARY(FLAT, ddy_coarse, "ddy.coarse", FLOAT)
UNARY(FLAT, ddy_fine, "ddy.fine", FLOAT)
UNARY(FLAT, fwidth_coarse, "fwidth.coarse", FLOAT)
UNARY(FLAT, fwidth_fine, "fwidth.fine", FLOAT)

// Threads.

#undef NEEDS
#define NEEDS [require(cuda_glsl_hlsl_metal_spirv_wgsl, memorybarrier)]

NEEDS [__op("barrier.shared.buffers.images.device")] void AllMemoryBarrier();
NEEDS [__op("barrier.sync.shared.buffers.images.device")] void AllMemoryBarrierWithGroupSync();
NEEDS [__op("barrier.buffers.images.device")] void DeviceMemoryBarrier();
NEEDS [__op("barrier.sync.buffers.images.device")] void DeviceMemoryBarrierWithGroupSync();
NEEDS [__op("barrier.shared")] void GroupMemoryBarrier();
NEEDS [__op("barrier.sync.shared")] void GroupMemoryBarrierWithGroupSync();

[require(glsl_hlsl_spirv, nonuniformqualifier)] [require(cpp_cuda_metal_wgsl)]
[__op("nonuniform")] T NonUniformResourceIndex SCALARS(NUMBER)(T index);
[deprecated("NonUniformResourceIndex on a type other than uint/int is deprecated and has no effect")] [__unsafeForceInlineEarly] T NonUniformResourceIndex<T>(T value) { return value; }
