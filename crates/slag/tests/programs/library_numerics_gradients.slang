// The derivatives of every function and operator of the module `numerics.differentiable`, for scalars, vectors, matrices and cooperative vectors.
#lang 2026
import slang.numerics.differentiable;

void show(float x) { printf("%.4g ", x == 0.0 ? 0.0 : x); }
void show<let N : int>(vector<float, N> v) { for (int i = 0; i < N; i++) show(v[i]); }
void show<let N : int>(CoopVec<float, N> v) { for (int i = 0; i < N; i++) show(v[i]); }
void show<let R : int, let C : int>(matrix<float, R, C> v) { for (int i = 0; i < R; i++) show(v[i]); }

[Differentiable]
T one<T : IDifferentiableReal>(int turn, T x, T y)
{
    switch (turn)
    {
    case 0: return abs(x);
    case 1: return rcp(y);
    case 2: return exp(x);
    case 3: return exp2(x);
    case 4: return exp10(x);
    case 5: return log(y);
    case 6: return log2(y);
    case 7: return log10(y);
    case 8: return sin(x);
    case 9: return cos(x);
    case 10: return tan(x);
    case 11: return asin(rcp(y));
    case 12: return acos(rcp(y));
    case 13: return atan(x);
    case 14: return sinh(x);
    case 15: return cosh(x);
    case 16: return tanh(x);
    case 17: return asinh(x);
    case 18: return acosh(y);
    case 19: return atanh(rcp(y));
    case 20: return sqrt(y);
    case 21: return rsqrt(y);
    case 22: return atan2(x, y);
    case 23: return pow(y, x);
    case 24: return powr(y, x);
    case 25: { T s; T c; sincos(x, s, c); return s - c * x; }
    case 26: return min(x, y);
    case 27: return max(x, y);
    case 28: return min3(x, y, x * y);
    default: return max3(x, y, x * y);
    }
}
[Differentiable]
T two<T : IDifferentiableReal>(int turn, T x, T y)
{
    switch (turn)
    {
    case 0: return median3(x, y, x * y);
    case 1: return clamp(x, -y, y);
    case 2: return saturate(x * y);
    case 3: return fdim(x, y);
    case 4: return divide(x, y);
    case 5: return lerp(x, y, rcp(y));
    case 6: return smoothstep(-y, y * y, x);
    case 7: return x + y;
    case 8: return x - y;
    case 9: return x * y;
    case 10: return x / y;
    case 11: return -x;
    case 12: { T z = x + y; z = z * y; z = z - x; z = z / y; return z; }
    case 13: return select(x < y, x * x, y);
    default: return x.multipliedBy(y).plus(T.one());
    }
}
// Cooperative vectors have none of these.
[Differentiable]
T three<T : IDifferentiableReal & IDifferentiableFloatingPoint>(int turn, T x, T y)
{
    switch (turn)
    {
    case 0: return frac(x);
    case 1: return fract(x * y);
    case 2: return fmod(x, y);
    case 3: return x % y;
    case 4: return copysign(y, x);
    case 5: return fmin(x, y);
    case 6: return fmax(x, y);
    case 7: return fmin3(x, y, x * y);
    case 8: return fmax3(x, y, x * y);
    default: return fmedian3(x, y, x * y);
    }
}
// Numbers that become a value of the type.
[Differentiable]
T made<T : IDifferentiableReal>(float x, T y) { return T(x * x) * y + T.fromScalar(T.Scalar(x)); }

[Differentiable]
T.Scalar product<T : IDifferentiableDotProduct & IDifferentiableFractional>(T x, T y) { return dot(x * y, y); }

#define PRINT \
    { \
        show(f.d); \
        printf("| "); \
        show(a.d); \
        printf("| "); \
        show(b.d); \
        printf("\n"); \
    }
#define CHECK(FUNCTION, COUNT, T) \
    for (int turn = 0; turn < COUNT; turn++) \
    { \
        printf(#FUNCTION " %d: ", turn); \
        let f = fwd_diff(FUNCTION<T>)(turn, diffPair(x, dx), diffPair(y, dy)); \
        var a = diffPair(x); \
        var b = diffPair(y); \
        bwd_diff(FUNCTION<T>)(turn, a, b, d); \
        PRINT \
    }
#define CHECK_ALL(T) \
    { \
        printf(#T "\n"); \
        CHECK(one, 30, T) \
        CHECK(two, 15, T) \
        let f = fwd_diff(made<T>)(diffPair(1.5, 0.5), diffPair(y, dy)); \
        var a = diffPair(1.5); \
        var b = diffPair(y); \
        bwd_diff(made<T>)(a, b, d); \
        PRINT \
    }
#define CHECK_DOT(T) \
    { \
        let f = fwd_diff(product<T>)(diffPair(x, dx), diffPair(y, dy)); \
        var a = diffPair(x); \
        var b = diffPair(y); \
        bwd_diff(product<T>)(a, b, 2.0); \
        PRINT \
    }

void main()
{
    {
        float x = -0.75, y = 1.25, dx = 1.0, dy = 0.5, d = 2.0;
        CHECK_ALL(float)
        CHECK(three, 10, float)
        CHECK_DOT(float)
    }
    {
        float2 x = { 0.5, -2.25 }, y = { 2.0, 1.5 }, dx = { 1.0, 0.5 }, dy = { 0.25, 1.0 }, d = { 1.0, 2.0 };
        CHECK_ALL(float2)
        CHECK(three, 10, float2)
        CHECK_DOT(float2)
    }
    {
        float2x2 x = { 0.5, -2.25, 1.75, 0.25 }, y = { 2.0, 1.5, 1.25, 3.0 }, dx = { 1.0, 0.5, 0.0, 2.0 }, dy = { 0.25, 1.0, 2.0, 0.0 }, d = { 1.0, 2.0, 3.0, 4.0 };
        CHECK_ALL(float2x2)
        CHECK(three, 10, float2x2)
    }
    {
        typealias V = CoopVec<float, 3>;
        V x = { 0.5, -2.25, 1.75 }, y = { 2.0, 1.5, 1.25 }, dx = { 1.0, 0.5, 2.0 }, dy = { 0.25, 1.0, 0.0 }, d = { 1.0, 2.0, 3.0 };
        CHECK_ALL(V)
    }
}
