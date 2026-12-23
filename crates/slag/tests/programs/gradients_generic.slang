// Derivatives of generic functions, for scalars and for vectors.
[Differentiable] T s1<T : IFloat>(T x, T y) { return x + y; }
[Differentiable] T s2<T : IFloat>(T x, T y) { return x * y - x / y; }
[Differentiable] T s3<T : __BuiltinFloatingPointType>(T x, T y) { return x * y - x / y; }
[Differentiable] T s4<T : IFloat>(T x, T y) { return x.mul(y).sub(x.div(y)); }
[Differentiable] T s6<T : IFloat>(T x, T y) { x = x + y; x = x * y; return x; }
[Differentiable] T s7<T : IFloat>(T x, T y) { return x * T(3) + y.scale(2.0) * T(2.5); }
[Differentiable] float s8<T : IFloat>(T x, T y) { return x.toFloat() * y.toFloat(); }
#define T1(F) { let r = fwd_diff(F<float>)(diffPair(3.0, 1.0), diffPair(2.0, 0.5)); printf("%f %f\n", float(r.p), float(r.d)); var a = diffPair(3.0); var b = diffPair(2.0); bwd_diff(F<float>)(a, b, 1.0); printf("%f %f\n", a.d, b.d); }
#define T2(F) { let r = fwd_diff(F<float2>)(diffPair(float2(3.0, 4.0), float2(1.0, 0.0)), diffPair(float2(2.0, 5.0), float2(1.0, 2.0))); printf("%f %f\n", r.p.x, r.d.y); var a = diffPair(float2(3.0, 4.0)); var b = diffPair(float2(2.0, 5.0)); bwd_diff(F<float2>)(a, b, float2(1.0, 2.0)); printf("%f %f\n", a.d.x, b.d.y); }

void main()
{
    {
        T1(s1) T1(s2) T1(s3) T1(s4) T1(s6) T1(s7) T1(s8) T2(s1) T2(s2) T2(s4) T2(s6) T2(s7)
    }
}
