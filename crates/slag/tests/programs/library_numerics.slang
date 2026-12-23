// Every function and operator of the module `numerics`, for scalars, vectors and matrices.
#lang 2026
import slang.numerics;

void show(float x) { printf("%.4g ", x); }
void show(half x) { printf("%.3g ", float(x)); }
void show(double x) { printf("%.4g ", x); }
void show(int x) { printf("%d ", x); }
void show(bool x) { printf("%d ", int(x)); }
void show<let N : int>(vector<float, N> v) { for (int i = 0; i < N; i++) show(v[i]); }
void show<let N : int>(vector<int, N> v) { for (int i = 0; i < N; i++) show(v[i]); }
void show<let N : int>(vector<bool, N> v) { for (int i = 0; i < N; i++) show(v[i]); }
void show<let R : int, let C : int>(matrix<float, R, C> v) { for (int i = 0; i < R; i++) show(v[i]); }
void show<let R : int, let C : int>(matrix<int, R, C> v) { for (int i = 0; i < R; i++) show(v[i]); }
void show<let R : int, let C : int>(matrix<bool, R, C> v) { for (int i = 0; i < R; i++) show(v[i]); }

static int turn;
T one<T : IReal>(T x, T y)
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
    case 25: { T s; T c; sincos(x, s, c); return s - c; }
    case 26: return min(x, y);
    case 27: return max(x, y);
    case 28: return min3(x, y, x * y);
    case 29: return max3(x, y, x * y);
    case 30: return median3(x, y, x * y);
    case 31: return clamp(x, -T.one(), T.one());
    case 32: return saturate(x);
    case 33: return fdim(x, y);
    case 34: return divide(x, y);
    case 35: return lerp(x, y, rcp(y));
    case 36: return smoothstep(x, y, T.one());
    case 37: return step(x, y);
    case 38: return x + y;
    case 39: return x - y;
    case 40: return x * y;
    case 41: return x / y;
    case 42: return -x;
    case 43: return +x;
    case 44: { T z = x; z += y; z *= y; z -= x; z /= y; return z; }
    case 45: { T z = x; T a = z++; T b = ++z; return a * b; }
    case 46: { T z = x; T a = z--; T b = --z; return a * b; }
    case 47: return select(x < y, x, y);
    case 48: return select(x >= y, x, y);
    case 49: return select(x == y, x, y);
    case 50: return select(x != y, x, y);
    case 51: return T(3);
    case 52: return T(2.5);
    case 53: return T.fromScalar(T.Scalar(7));
    default: return T.zero();
    }
}
T two<T : IFloatingPoint & INumericExtrema>(T x, T y)
{
    switch (turn)
    {
    case 0: return floor(x);
    case 1: return ceil(x);
    case 2: return round(x + y);
    case 3: return rint(x);
    case 4: return trunc(x);
    case 5: return frac(x);
    case 6: return fract(x);
    case 7: return fmod(x, y);
    case 8: return copysign(y, x);
    case 9: { T whole; T part = modf(x, whole); return part * whole; }
    case 10: { T whole; T part = modf(x, whole); return whole; }
    case 11: return x % y;
    case 12: { T z = x; z %= y; return z; }
    case 13: return fmin(x, y);
    case 14: return fmax(x, y);
    case 15: return fmin3(x, y, x * y);
    case 16: return fmax3(x, y, x * y);
    case 17: return fmedian3(x, y, x * y);
    default: return T.zero();
    }
}
T.Mask tests<T : IFloatingPoint & IComponentwiseOrdered>(T x, T y)
{
    switch (turn)
    {
    case 0: return isnan(x / (x - x));
    case 1: return isfinite(x);
    case 2: return isinf(x / (x - x));
    case 3: return x < y;
    case 4: return x <= y;
    case 5: return x > y;
    case 6: return x >= y;
    case 7: return x == y;
    case 8: return x != y;
    case 9: return (x < y).logicalNot();
    case 10: return (x < y).logicalAnd(x == x);
    case 11: return (x < y).logicalOr(x == x);
    case 12: return isnan((x - x) / (x - x));
    default: return x == y;
    }
}
int masks<T : IFloatingPoint & IComponentwiseOrdered>(T x, T y)
{
    return int(any(x < y)) + 2 * int(all(x < y)) + 4 * int(any(x == y)) + 8 * int(all(x == x)) + 16 * int(all(x != x));
}
T whole<T : IIntegerType & INumericExtrema>(T x, T y, T.ShiftAmount n)
{
    switch (turn)
    {
    case 0: return x / y;
    case 1: return x % y;
    case 2: return x & y;
    case 3: return x | y;
    case 4: return x ^ y;
    case 5: return ~x;
    case 6: return x << n;
    case 7: return x >> n;
    case 8: { T z = x; z /= y; z += x; z %= y; z |= x; return z; }
    case 9: { T z = x; z &= y; z ^= x; z <<= n; z >>= n; return z; }
    case 10: return min(x, y);
    case 11: return max(x, y);
    case 12: return median3(x, y, x * y);
    case 13: return clamp(x, T.zero(), T.one());
    case 14: return x + y - x * y;
    case 15: { T z = x; z++; ++z; z--; return z; }
    case 16: return T(9);
    case 17: return select(x < y, x, y);
    case 18: return select(x >= y, x, y);
    default: return T.zero();
    }
}
T split<T : IFloatingPointWithIntegerPart>(T x, out T.IntegerPart n) { return modf(x, n); }

void main()
{
    float a = -1.75; float b = 2.5;
    float3 v = { -1.75, 0.0, 1.5 }; float3 w = { 2.5, 1.0, 1.5 };
    float2x3 m = { -1.75, 0.0, 3.25, 0.5, -2.5, 1.25 }; float2x3 n = { 2.5, 1.0, 1.5, 4.0, 2.0, 1.25 };
    for (turn = 0; turn < 55; turn++)
    {
        printf("one %d: ", turn);
        show(one(a, b)); show(one(v, w)); show(one(m, n)); show(one(half(a), half(b))); show(one(double(a), double(b)));
        printf("\n");
    }
    for (turn = 0; turn < 19; turn++)
    {
        printf("two %d: ", turn);
        show(two(a, b)); show(two(v, w)); show(two(m, n)); show(two(half(a), half(b))); show(two(double(a), double(b)));
        printf("\n");
    }
    for (turn = 0; turn < 14; turn++)
    {
        printf("tests %d: ", turn);
        show(tests(a, b)); show(tests(v, w)); show(tests(m, n)); show(tests(half(a), half(b))); show(tests(double(a), double(b)));
        printf("\n");
    }
    printf("%d %d %d\n", masks(a, b), masks(v, w), masks(m, n));
    int3 i = { -7, 5, 100 }; int3 j = { 3, 5, 7 }; int3 k = { 1, 2, 3 };
    for (turn = 0; turn < 20; turn++)
    {
        printf("whole %d: ", turn);
        show(whole(-7, 3, 2)); show(whole(i, j, k)); show(int(whole(7u, 3u, 2))); show(int(whole(int16_t(-7), int16_t(3), 2))); show(int(whole(uint8_t(200), uint8_t(3), 2)));
        show(int(whole(int64_t(-7), int64_t(3), 2)));
        printf("\n");
    }
    int p; int3 q; int2x3 r;
    show(split(a, p)); show(p); show(split(v, q)); show(q); show(split(m, r)); show(r);
    printf("\n");
    show(dot(a, b)); show(dot(v, w)); show(dot(i, j)); show(dot(2, 3)); show(abs(-3)); show(abs(i));
    show(convertBuiltinScalar<bool>(0.25)); show(convertBuiltinScalar<int>(-2.75)); show(convertBuiltinVector<int>(v)); show(convertBuiltinVector<bool>(v));
    show(convertBuiltinMatrix<int>(m)); show(convertBuiltinMatrix<bool>(m));
    printf("\n");
}
