// Derivatives in the direction of the computation.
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
    return r / length(r) + cross(a, r);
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
struct S : IDifferentiable { float a; int k; float3 v; }
[Differentiable] S mk(float x) { S s; s.a = x * 2; s.k = 3; s.v = float3(x, x * x, 1); return s; }
[Differentiable] float use(S s) { return s.a * s.v.y + s.k * s.v.x; }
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
    let a = fwd_diff(poly)(diffPair(2.0, 1.0), diffPair(3.0, 0.5)); printf("%f %f\n", a.p, a.d);
    let v = fwd_diff(vec)(diffPair(float3(1,2,3), float3(1,0,0.5)), diffPair(2.0, 1.0));
    printf("%f %f %f %f %f %f\n", v.p.x, v.p.y, v.p.z, v.d.x, v.d.y, v.d.z);
    let m = fwd_diff(math)(diffPair(0.625, 1.0)); printf("%f %f\n", m.p, m.d);
    DifferentialPair<float> y, z = diffPair(3.0, 1.0);
    fwd_diff(outs)(diffPair(2.0, 1.0), y, z);
    printf("%f %f %f %f\n", y.p, y.d, z.p, z.d);
    let l = fwd_diff(loops)(diffPair(2.0, 1.0)); printf("%f %f\n", l.p, l.d);
    let e = fwd_diff(early)(diffPair(2.0, 1.0)); printf("%f %f\n", e.p, e.d);
    let c = fwd_diff(chain)(diffPair(2.0, 1.0)); printf("%f %f\n", c.p, c.d);
    let t = fwd_diff(mat)(diffPair(float3(1,2,3), float3(1,0,0.5))); printf("%f %f\n", t.p, t.d);
    let r = fwd_diff(arr)(diffPair(2.0, 1.0)); printf("%f %f\n", r.p, r.d);
    M o = {3.0}; M.Differential od = {1.0};
    let q = fwd_diff(M::eval)(diffPair(o, od), diffPair(2.0, 1.0)); printf("%f %f\n", q.p, q.d);
    var op = diffPair(o, od);
    fwd_diff(M::add)(op, diffPair(2.0, 1.0));
    printf("%f %f\n", op.p.w, op.d.w);
    let n = fwd_diff(nodiff)(diffPair(2.0, 1.0)); printf("%f %f\n", n.p, n.d);
    {
    printf("%f %f %f\n", d1(3.0), d2(3.0), fwd_diff(d2)(diffPair(3.0, 1.0)).d);
    printf("%f\n", fwd_diff(gen<float>)(diffPair(3.0, 1.0)).d);
    printf("%f\n", fwd_diff(gen)(diffPair(3.0, 1.0)).d);
    let v = fwd_diff(gv)(diffPair(float2(1, 2), float2(1, 0))); printf("%f %f\n", v.d.x, v.d.y);
    A a = {4};
    let c = fwd_diff(callit<A>)(a, diffPair(3.0, 1.0)); printf("%f %f\n", c.p, c.d);
    let c2 = fwd_diff(addm<Pair>)(diffPair<Pair>({1, 2}, {3, 4}));
    printf("%f %f\n", c2.p.y, c2.d.y);
    let o = fwd_diff(opt)(diffPair(3.0, 1.0)); printf("%f %f\n", o.p, o.d);
    for (int i = 0; i < 4; i++) { let s = fwd_diff(sw)(diffPair(2.0, 1.0), i); printf("%f %f\n", s.p, s.d); }
    let q = fwd_diff(qq)(diffPair(2.0, 1.0)); printf("%f %f\n", q.p, q.d);
    }

}
