// Derivatives of derivatives.
[Differentiable] float a1(float x) {
    Conditional<float, true> c = x * x;
    if (let v = c.get()) return v * x;
    return x;
}
[Differentiable] float a2(float x) {
    Conditional<float, true> c = x;
    c.set(x * x);
    if (let v = c.get()) return v * x;
    return x;
}
[Differentiable] float a3(float x) {
    Optional<float> c = x * x;
    if (let v = c) return v * x;
    return x;
}
[Differentiable] float a4(float x) { float c = x; c = x * x; return c * x; }
[Differentiable] float a5(float x) { Optional<float> c = x * x; return c.value * x; }
struct P : IDifferentiable { float a; float b; }
[Differentiable] float a6(float x) { P p = { x * x, x }; return p.a * p.b; }
[Differentiable] void s(inout float y, float x) { y = x * x; }
[Differentiable] float a7(float x) { float y = x; s(y, x); return y * x; }
[Differentiable] float a8(float x) {
    Tuple<float, float> t = makeTuple(x * x, x);
    return t._0 * t._1;
}

#define D(F) [Differentiable] float d##F(float x) { return fwd_diff(F)(diffPair(x, 1.0)).d; }
D(a1) D(a2) D(a3) D(a4) D(a5) D(a6) D(a7) D(a8)
#define T(F) { var p = diffPair(3.0); bwd_diff(d##F)(p, 1.0); var q = diffPair(3.0); bwd_diff(F)(q, 1.0); printf("%f %f %f %f\n", d##F(3.0), fwd_diff(d##F)(diffPair(3.0, 1.0)).d, p.d, q.d); }
[Differentiable] float c3(Conditional<float, true> c) { return c.get().value * 2; }
[Differentiable] Optional<float> c4(Conditional<float, true> c) { return c.get(); }
[Differentiable] Conditional<float, true> c5(float x) { return Conditional<float, true>(x * x); }
[Differentiable] float dc3(float x) {
    return fwd_diff(c3)(diffPair(Conditional<float, true>(1.0), Conditional<float, true>(x))).d;
}
[Differentiable] float dc4(float x) {
    return fwd_diff(c4)(diffPair(Conditional<float, true>(1.0), Conditional<float, true>(x))).d.value;
}
[Differentiable] Conditional<float, true> dc5(float x) { return fwd_diff(c5)(diffPair(x, 1.0)).d; }
[Differentiable] Conditional<float, true> dc6(float x) {
    return diffPair(Conditional<float, true>(1.0), Conditional<float, true>(x)).d;
}
[Differentiable] float r(float x) { return x * x * x; }
[Differentiable] float h(float x) { return fwd_diff(r)(diffPair(x, 1.0)).d; }
[Differentiable] float h2(float x) { return fwd_diff(h)(diffPair(x, 1.0)).d; }
float pl(float x) { var p = diffPair(x); bwd_diff(r)(p, 1.0); return p.d; }
[Differentiable] float viaplain(float x) { return x * no_diff pl(x); }
// The square of `cosh` is too large for the type long before `x` is.
[Differentiable] float flat(float x) { return tanh(x); }
[Differentiable] float2 flat2(float2 x) { return tanh(x); }
[Differentiable] float slope(float x) { return fwd_diff(flat)(diffPair(x, 1.0)).d; }
[Differentiable] float2 slope2(float2 x) { return fwd_diff(flat2)(diffPair(x, float2(1.0))).d; }
void bend(float x) {
    var p = diffPair(x);
    bwd_diff(slope)(p, 1.0);
    let v = fwd_diff(slope2)(diffPair(float2(x, -x), float2(1.0))).d;
    printf("%f %f %f %f %f\n", slope(x), fwd_diff(slope)(diffPair(x, 1.0)).d, p.d, v.x, v.y);
}

void main()
{
    {
        T(a1) T(a2) T(a3) T(a4) T(a5) T(a6) T(a7) T(a8)
    }
    {
 printf("%f\n", fwd_diff(dc3)(diffPair(3.0, 1.0)).d);
 printf("%f\n", fwd_diff(dc4)(diffPair(3.0, 1.0)).d);
 printf("%f\n", fwd_diff(dc5)(diffPair(3.0, 1.0)).d.get().value);
 printf("%f\n", fwd_diff(dc6)(diffPair(3.0, 1.0)).d.get().value);
    }
    {
 var p = diffPair(3.0);
 bwd_diff(h)(p, 1.0);
 printf("%f\n", p.d);
 p = diffPair(3.0);
 bwd_diff(h2)(p, 1.0);
 printf("%f\n", p.d);
 printf("%f\n", fwd_diff(viaplain)(diffPair(3.0, 1.0)).d);
 p = diffPair(3.0);
 bwd_diff(viaplain)(p, 1.0);
 printf("%f\n", p.d);
    }
    bend(0.0); bend(0.5); bend(-1.25); bend(50.0); bend(-100.0); bend(1e30);
}
