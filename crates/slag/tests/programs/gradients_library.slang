// The derivatives of the functions of the library, in both directions.
void show(float x) { printf("%.3f ", x); }
void show<let N : int>(vector<float, N> x) { for (int i = 0; i < N; i++) show(x[i]); }
void show<let N : int, let M : int>(matrix<float, N, M> x) { for (int i = 0; i < N; i++) show(x[i]); }
float fill(float like, float x) { return x; }
vector<float, N> fill<let N : int>(vector<float, N> like, float x) { return x; }
matrix<float, N, M> fill<let N : int, let M : int>(matrix<float, N, M> like, float x) { return matrix<float, N, M>(x); }
#define BEGIN(F) { printf(#F ": ");
#define END printf("\n"); }
#define ONE(F, X) BEGIN(F) \
    let x = X; let r = F(x); \
    var a = fwd_diff(F)(diffPair(x, fill(x, 1))); var b = diffPair(x); bwd_diff(F)(b, fill(r, 1)); \
    show(a.p); show(a.d); show(b.d); END
#define TWO(F, X, Y) BEGIN(F) \
    let x = X; let y = Y; let r = F(x, y); \
    var a = fwd_diff(F)(diffPair(x, fill(x, 1)), diffPair(y, fill(y, 0.5))); \
    var b = diffPair(x); var c = diffPair(y); bwd_diff(F)(b, c, fill(r, 1)); \
    show(a.p); show(a.d); show(b.d); show(c.d); END
#define THREE(F, X, Y, Z) BEGIN(F) \
    let x = X; let y = Y; let z = Z; let r = F(x, y, z); \
    var a = fwd_diff(F)(diffPair(x, fill(x, 1)), diffPair(y, fill(y, 0.5)), diffPair(z, fill(z, -0.25))); \
    var b = diffPair(x); var c = diffPair(y); var d = diffPair(z); bwd_diff(F)(b, c, d, fill(r, 1)); \
    show(a.p); show(a.d); show(b.d); show(c.d); show(d.d); END
#define UNARY(F, X) ONE(F, X) ONE(F, float2x2(X, X * 0.8 + 0.4, X * 0.9 + 0.2, X * 0.5 + 0.7))
#define BINARY2(F, X, Y) TWO(F, X, Y) TWO(F, float2(X, Y), float2(0.3, 0.6))
#define BINARY(F, X, Y) BINARY2(F, X, Y) TWO(F, float2x2(X, Y, 0.3, 0.6), float2x2(Y, Y, X, 0.2))
#define TERNARY(F, X, Y, Z) THREE(F, X, Y, Z) THREE(F, float2(X, Y), float2(Z, X), float2(Y, Z))
void main()
{
    UNARY(abs, -0.4f) UNARY(acos, 0.4f) UNARY(acosh, 1.4f) UNARY(asin, 0.4f) UNARY(asinh, 0.4f) UNARY(atan, 0.4f) UNARY(atanh, 0.4f)
    UNARY(cos, 0.4f) UNARY(cosh, 0.4f) UNARY(degrees, 0.4f) UNARY(exp, 0.4f) UNARY(exp2, 0.4f) UNARY(exp10, 0.4f) UNARY(frac, 1.4f)
    UNARY(log, 0.4f) UNARY(log10, 0.4f) UNARY(log2, 0.4f) UNARY(radians, 40.0f) UNARY(rcp, 0.4f) UNARY(rsqrt, 0.4f)
    UNARY(saturate, 0.4f) UNARY(saturate, 1.4f) UNARY(sin, 0.4f) UNARY(sinh, 0.4f) UNARY(sqrt, 0.4f) UNARY(tan, 0.4f) UNARY(tanh, 0.4f)
    BINARY(atan2, 0.4f, 0.7f) BINARY(fmod, 1.4f, 0.6f) BINARY(pow, 0.4f, 1.7f) BINARY(max, 0.4f, 0.7f) BINARY(min, 0.4f, 0.7f)
    BINARY2(copysign, 0.4f, -0.7f)
    THREE(clamp, 0.4f, 0.1f, 0.7f) THREE(clamp, float2(0.4, 0.9), float2(0.5, 0.1), float2(0.7, 0.8)) TERNARY(lerp, 0.4f, 0.7f, 0.3f) TERNARY(mad, 0.4f, 0.7f, 0.3f) TERNARY(fma, 0.4f, 0.7f, 0.3f)
    let u = float3(0.4, -0.3, 0.8); let v = float3(0.1, 0.9, -0.5);
    TWO(dot, u, v) TWO(cross, u, v) ONE(length, u) TWO(distance, u, v) ONE(normalize, u) TWO(reflect, u, v)
    THREE(refract, u, v, 0.6f)
    let m = float2x2(0.4, 0.7, -0.3, 0.9); let n = float2x3(u, v); let w = float2(0.2, 0.5);
    ONE(transpose, n) ONE(determinant, m) TWO(mul, m, w) TWO(mul, w, n) TWO(mul, m, n)
}
