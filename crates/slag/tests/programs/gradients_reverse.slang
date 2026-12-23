// Derivatives against the direction of the computation.
[Differentiable] float sq(float x) { return x * x; }
[Differentiable] float poly(float x, float y) {
    float a = x * y;
    a += sq(x);
    if (y > 1) a = a * 2;
    else a = a - x;
    return a / y;
}
[Differentiable] float3 vec(float3 a, float s) {
    float3 r = a * s;
    r.xy = a.yx;
    r.z = dot(a, r);
    return normalize(r) + cross(a, r);
}
[Differentiable] float math(float x) {
    return sin(x) * exp(x) + sqrt(x) + pow(x, 1.5) + log(x) + atan2(x, 2.0) + max(x, 1.0) + clamp(x, 0.0, 3.0) + lerp(x, 2.0, 0.25 * x) + abs(-x) + frac(x) + saturate(x) + rcp(x) + rsqrt(x) + tan(x) + tanh(x);
}
[Differentiable] void outs(float x, out float y, inout float z) { y = x * z; z = z * z; }
[Differentiable] float loops(float x) {
    float r = 1;
    for (int i = 0; i < 4; i++) {
        if (i == 2) continue;
        r = r * x + i;
    }
    return r;
}
[Differentiable] float early(float x) { for (int i = 0; i < 10; i++) { x = x * 1.5; if (x > 10) return x * x; } return x; }
struct Mixed : IDifferentiable { float a; int k; float3 v; }
[Differentiable] Mixed mk(float x) {
    Mixed s;
    s.a = x * 2;
    s.k = 3;
    s.v = float3(x, x * x, 1);
    return s;
}
[Differentiable] float use(Mixed s) { return s.a * s.v.y + s.k * s.v.x; }
[Differentiable] float chain(float x) { return use(mk(x)); }
[Differentiable] float mat(float3 v) {
    float3x3 m = float3x3(v, v * 2, v.yzx);
    float3 w = mul(m, v) + mul(v, m);
    return dot(w, v) + determinant(m);
}
[Differentiable] float arr(float x) {
    float a[3] = { x, x * x, 1 };
    a[1] += a[0];
    float s = 0;
    for (int i = 0; i < 3; i++) s += a[i];
    return s;
}
struct M : IDifferentiable {
    float w;
    [Differentiable] float eval(float x) {
        return w * x;
    }
    [mutating] [Differentiable] void add(float x) {
        w += x * x;
    }
}
float nd(float x) { return x * 5; }
[Differentiable] float nodiff(float x) { return x * no_diff nd(x) + detach(x); }
[Differentiable] float cube(float x) { return x * x * x; }
[Differentiable] float d1(float x) { return fwd_diff(cube)(diffPair(x, 1.0)).d; }
[Differentiable] float d2(float x) { return fwd_diff(d1)(diffPair(x, 1.0)).d; }
[Differentiable] T gen<T : __BuiltinFloatingPointType>(T x) { return x * x * T(2) + sin(x); }
[Differentiable] vector<T, N> gv<T : __BuiltinFloatingPointType, let N : int>(vector<T, N> x) {
    return x * x + dot(x, x);
}
interface IF { [Differentiable] float f(float x); }
struct A : IF { float k; [Differentiable] [NoDiffThis] float f(float x) { return k * x * x; } }
[Differentiable] float callit<T : IF>(T t, float x) { return t.f(x) * 2; }
[Differentiable] T addm<T : IDifferentiable>(T a) { return a; }
[Differentiable] float opt(float x) {
    Optional<float> o = x;
    if (x > 1) o = x * x;
    return o.value + (o.hasValue ? x : 0);
}
[Differentiable] float sw(float x, int k) {
    float r = 0;
    switch (k) {
        case 0: r = x;
        break;
        case 1: r = x * x;
        break;
        case 2: r += 3 * x;
        break;
        default: return x * x * x;
    }
    return r * r;
}
struct Pair : IDifferentiable { float x, y; }
struct Q<T : IDifferentiable> : IDifferentiable {
    T t;
    float s;
    [Differentiable] __init(T a, float b) {
        t = a;
        s = b;
    }
}
[Differentiable] float qq(float x) {
    Pair p = { x, x * x };
    Q<Pair> q = Q<Pair>(p, x);
    q.t.y *= q.s;
    return q.t.x + q.t.y;
}
void main()
{
    var x = diffPair(2.0);
    var y = diffPair(3.0);
    bwd_diff(poly)(x, y, 1.0);
    printf("%f %f %f\n", x.p, x.d, y.d);
    var v = diffPair(float3(1,2,3));
    var s = diffPair(2.0);
    bwd_diff(vec)(v, s, float3(1, 0.5, 2));
    printf("%f %f %f %f\n", v.d.x, v.d.y, v.d.z, s.d);
    var m = diffPair(0.625); bwd_diff(math)(m, 1.0); printf("%f\n", m.d);
    var z = diffPair(3.0, 1.0);
    x = diffPair(2.0);
    bwd_diff(outs)(x, 1.0, z);
    printf("%f %f %f\n", x.d, z.p, z.d);
    x = diffPair(2.0); bwd_diff(loops)(x, 1.0); printf("%f\n", x.d);
    x = diffPair(2.0); bwd_diff(early)(x, 1.0); printf("%f\n", x.d);
    x = diffPair(2.0); bwd_diff(chain)(x, 1.0); printf("%f\n", x.d);
    Mixed t = {1, 2, float3(3, 4, 5)};
    DifferentialPair<Mixed> ts = diffPair(t);
    bwd_diff(use)(ts, 1.0);
    printf("%f %f %f %f\n", ts.d.a, ts.d.v.x, ts.d.v.y, ts.d.v.z);
    v = diffPair(float3(1,2,3)); bwd_diff(mat)(v, 1.0); printf("%f %f %f\n", v.d.x, v.d.y, v.d.z);
    x = diffPair(2.0); bwd_diff(arr)(x, 1.0); printf("%f\n", x.d);
    M o = {3.0}; var om = diffPair(o); x = diffPair(2.0);
    bwd_diff(M::eval)(om, x, 1.0); printf("%f %f\n", om.d.w, x.d);
    M.Differential od = {1.0};
    om = diffPair(o, od);
    bwd_diff(M::add)(om, x);
    printf("%f %f %f\n", om.p.w, om.d.w, x.d);
    x = diffPair(2.0); bwd_diff(nodiff)(x, 1.0); printf("%f\n", x.d);
    {
    var x = diffPair(3.0); bwd_diff(d1)(x, 1.0); printf("%f\n", x.d);
    x = diffPair(3.0); bwd_diff(d2)(x, 1.0); printf("%f\n", x.d);
    x = diffPair(3.0); bwd_diff(gen<float>)(x, 1.0); printf("%f\n", x.d);
    x = diffPair(3.0); bwd_diff(gen<float>)(x, 1.0); printf("%f\n", x.d);
    var v = diffPair(float2(1, 2)); bwd_diff(gv)(v, float2(1, 0)); printf("%f %f\n", v.d.x, v.d.y);
    A a = {4};
    x = diffPair(3.0); bwd_diff(callit<A>)(a, x, 1.0); printf("%f\n", x.d);
    x = diffPair(3.0); bwd_diff(opt)(x, 1.0); printf("%f\n", x.d);
    for (int i = 0; i < 4; i++) { x = diffPair(2.0); bwd_diff(sw)(x, i, 1.0); printf("%f\n", x.d); }
    x = diffPair(2.0); bwd_diff(qq)(x, 1.0); printf("%f\n", x.d);
    }

}
