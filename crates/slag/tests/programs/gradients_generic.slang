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
struct Plain { float k;
  [NoDiffThis] [BackwardDerivative(b)] [ForwardDerivative(f)] float ev(float x) { return x * k; }
  void b(inout DifferentialPair<float> x, float d) { x = diffPair(x.p, d * k * 10); }
  DifferentialPair<float> f(DifferentialPair<float> x) { return diffPair(x.p * k, x.d * k * 20); }
}
struct Generic<T : __BuiltinFloatingPointType> { T k;
  [NoDiffThis] [BackwardDerivative(b)] [ForwardDerivative(f)] T ev(T x) { return x * k; }
  void b(inout DifferentialPair<T> x, T.Differential d) {
      x = diffPair(x.p, T.Differential.dadd(d, d));
  }
  DifferentialPair<T> f(DifferentialPair<T> x) {
      return diffPair(x.p * k, T.Differential.dadd(x.d, x.d));
  }
}
[Differentiable] float plain(Plain l, float x) { return l.ev(x); }
[Differentiable] float generic(Generic<float> l, float x) { return l.ev(x); }
interface IStart { __init(); [Differentiable] float scaled(float x); }
struct Seven : IStart {
    float v;
    __init() {
        v = 7;
    }
    [Differentiable] [NoDiffThis] float scaled(float x) {
        return v * x * x;
    }
}
[Differentiable] float started<T : IStart>(float x) { T t; return t.scaled(x); }
[Differentiable] float last<let N : uint>(Array<float, N> x) { return x[N - 1] * x[0]; }
[Differentiable] float outer<let N : uint>(Array<float, N> x) { return last(x) * 2; }

// The compiler fills arrays of unknown length and type one element after the other.
struct Many<T : IDifferentiable, let N : int> : IDifferentiable { T data[N]; }
[Differentiable] T filled<T : __BuiltinFloatingPointType, let N : int>(T x) { T m[N] = {}; m[1] = x; return m[0] + m[1] * x; }
[Differentiable] T made<T : __BuiltinFloatingPointType, let N : int>(T x) { Many<T, N> m = Many<T, N>(); m.data[1] = x; return m.data[0] + m.data[1] * x; }

void main()
{
    {
        T1(s1) T1(s2) T1(s3) T1(s4) T1(s6) T1(s7) T1(s8) T2(s1) T2(s2) T2(s4) T2(s6) T2(s7)
    }
    {
 Plain l = {3};
 Generic<float> g = {3};
 var p = diffPair(2.0);
 bwd_diff(plain)(l, p, 1.0);
 printf("%f %f\n", p.d, fwd_diff(plain)(l, diffPair(2.0, 1.0)).d);
  p = diffPair(2.0);
  bwd_diff(generic)(g, p, 1.0);
  printf("%f %f\n", p.d, fwd_diff(generic)(g, diffPair(2.0, 1.0)).d);
    }
    {
    printf("%f\n", fwd_diff(started<Seven>)(diffPair(3.0, 1.0)).d);
    float a[3] = { 1, 2, 3 };
    var p = diffPair(a); bwd_diff(outer<3>)(p, 1.0); printf("%f %f %f\n", p.d[0], p.d[1], p.d[2]);
    }
    {
        var p = diffPair(3.0);
        bwd_diff(filled<float, 2>)(p, 1.0);
        printf("%f %f\n", p.d, fwd_diff(filled<float, 3>)(diffPair(3.0, 1.0)).d);
        p = diffPair(3.0);
        bwd_diff(made<float, 2>)(p, 1.0);
        printf("%f %f\n", p.d, fwd_diff(made<float, 3>)(diffPair(3.0, 1.0)).d);
    }
}
