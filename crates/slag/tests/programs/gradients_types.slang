// Derivatives of values that consist of others: structs, matrices, optionals, tuples, and numbers of a generic type.
struct A : IDifferentiable { float x; no_diff float3 n; int k; float2 y; }
struct B : IDifferentiable { float x; float2 y; }
[Differentiable] float mh(float3x3 x, float3x2 y) {
    let res = mul(x, y);
    return dot(mul(res, float2(1.0)), float3(1.0));
}
[Differentiable] float mg(float3x2 y) { return dot(mul(y, float2(1.0)), float3(1.0)); }
[Differentiable] float3x2 mk2(float3x3 x, float3x2 y) { return mul(x, y); }
[Differentiable] float3x2 mk(float a) { return float3x2(2 * a, 0.0, 0.0, 3 * a, 0.0, 5 * a); }
[Differentiable] float mq(float3 a, float3x2 y) { return dot(mul(a, y), float2(1.0, 2.0)); }
void print(float3x2 m) {
    printf("%f %f %f %f %f %f\n", m[0][0], m[0][1], m[1][0], m[1][1], m[2][0], m[2][1]);
}
[Differentiable] Optional<float> f(Optional<float> a, Optional<float> b)
{
    if (let x = a) { if (let y = b) return x * x + y * y; else return x * x; }
    else if (let y = b) return y * y;
    return none;
}
[Differentiable] float g(Optional<float> a) { if (let x = a) return x * x; return 2; }
[Differentiable] float h(float a) { return g(a * 2); }
void print(Optional<float> a) { if (a.hasValue) printf("%f\n", a.value); else printf("none\n"); }
typealias Nested = Tuple<float, Tuple<float, float>>;
[Differentiable] Nested tf(Nested a) {
    Nested o;
    o._1._1 = 2 * a._1._0;
    o._1._1 = o._1._1 + 2 * a._1._0;
    o._1._0 = o._1._1 + 5 * a._1._0;
    o._0 = a._0 * a._1._1;
    return o;
}
[Differentiable] float tg(float x) { Tuple<float, int> t = makeTuple(x * x, 3); return t._0 * x; }
[Differentiable] float th(float x) { let t = makeTuple(x * x, float3(x)); return t._0 * t._1.y; }
[Differentiable] float tk(Tuple<float, float3> t) { return t._0 * t._1.y; }

void main()
{
    {
    A.Differential d = A.dzero();
    d.x = 2; d.y = float2(3, 4);
    A.Differential e = A.dadd(d, d);
    printf("%f %f %f\n", e.x, e.y.x, e.y.y);
    B b = B.dadd({1, float2(2,3)}, B.dzero());
    printf("%f %f %f\n", b.x, b.y.x, b.y.y);
    A a = {1, float3(1,2,3), 4, float2(5,6)}; DifferentialPair<A> p = diffPair(a, d);
    printf("%f %d %f\n", p.p.x, p.v.k, p.d.y.x);
    let q = diffPair(1.0f, 2.0f);
    printf("%f %f\n", q.p, q.getDifferential());
    }
    {
    let y = float3x2(1, 2, 3, 4, 5, 6); let x = float3x3(1, 2, 3, 4, 5, 6, 7, 8, 9);
    var py = diffPair(y); var px = diffPair(x);
    bwd_diff(mg)(py, 1.0); print(py.d);
    py = diffPair(y);
    bwd_diff(mk2)(px, py, y);
    print(py.d);
    printf("%f %f %f\n", px.d[0][0], px.d[1][0], px.d[2][1]);
    var a = diffPair(2.0); bwd_diff(mk)(a, y); printf("%f\n", a.d);
    var v = diffPair(float3(1, 2, 3));
    py = diffPair(y);
    bwd_diff(mq)(v, py, 1.0);
    print(py.d);
    printf("%f %f %f\n", v.d.x, v.d.y, v.d.z);
    py = diffPair(y);
    px = diffPair(x);
    bwd_diff(mh)(px, py, 1.0);
    print(py.d);
    printf("%f %f %f\n", px.d[0][0], px.d[1][0], px.d[2][1]);
    }
    {
    var x = diffPair(3.0); bwd_diff(h)(x, 1.0); printf("%f\n", x.d);
    var a = diffPair<Optional<float>>(3.0f, none); bwd_diff(g)(a, 1.0); print(a.d);
    a = diffPair<Optional<float>>(none, none); bwd_diff(g)(a, 1.0); print(a.d);
    a = diffPair<Optional<float>>(3.0f, none); var b = diffPair<Optional<float>>(4.0f, none);
    bwd_diff(f)(a, b, 1.0f); print(a.d); print(b.d);
    a = diffPair<Optional<float>>(3.0f, none); b = diffPair<Optional<float>>(4.0f, none);
    bwd_diff(f)(a, b, none); print(a.d); print(b.d);
    a = diffPair<Optional<float>>(none, none); b = diffPair<Optional<float>>(4.0f, none);
    bwd_diff(f)(a, b, 1.0f); print(a.d); print(b.d);
    a = diffPair<Optional<float>>(none, none); b = diffPair<Optional<float>>(none, none);
    bwd_diff(f)(a, b, 1.0f); print(a.d); print(b.d);
    }
    {
  let a = makeTuple(2.0, makeTuple(3.0, 4.0)); let o = makeTuple(1.0, makeTuple(10.0, 100.0));
  let r = fwd_diff(tf)(diffPair(a, o)); printf("%f %f %f\n", r.d._0, r.d._1._0, r.d._1._1);
  var p = diffPair(a); bwd_diff(tf)(p, o); printf("%f %f %f\n", p.d._0, p.d._1._0, p.d._1._1);
  printf("%f %f\n", fwd_diff(tg)(diffPair(3.0, 1.0)).d, fwd_diff(th)(diffPair(3.0, 1.0)).d);
  var q = diffPair(3.0);
  bwd_diff(tg)(q, 1.0);
  printf("%f\n", q.d);
  q = diffPair(3.0);
  bwd_diff(th)(q, 1.0);
  printf("%f\n", q.d);
  var t = diffPair(makeTuple(2.0, float3(3, 4, 5)));
  bwd_diff(tk)(t, 1.0);
  printf("%f %f\n", t.d._0, t.d._1.y);
    }
}
