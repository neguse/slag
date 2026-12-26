// An extension can make whole numbers and truth values differentiable. That changes no derivative of what is calculated with them.
extension int : IDifferentiable { }
extension uint : IDifferentiable { }
extension bool : IDifferentiable { }
struct Held : IDifferentiable { float v; int2 at; int n; }

[Differentiable] float one(float x) { int2 m = int2(3, 4); m.x = m.y; return x * m.x; }
[Differentiable] float several(float x) { int3 m = int3(3, 4, 5); m.zx = m.xy; return x * m.x + x * m.z; }
[Differentiable] float rows(float x) { int2x2 k = {}; k[0] = int2(1, 2); k[1][0] = 3; k[1].y = 4; return x * k[0][1] + x * k[1][0] + x * k[1][1]; }
[Differentiable] void next(inout int2 a, int by) { a.x += by; a[1] = a.x * 2; }
[Differentiable] float through(float x) { int2 a = int2(1, 2); next(a, 3); next(a, 1); return x * a.x * a.y; }
[Differentiable] Held step(Held h) { h.at.x += 1; h.at[1] = h.n; h.n *= 2; h.v *= h.at.x; return h; }
[Differentiable] float held(float x) { Held h = { x, int2(1, 2), 3 }; h = step(h); h = step(h); return h.v * h.at.y; }
[Differentiable] float again(float x) { int2 c = int2(0, 1); float s = 0; for (int i = 0; i < 4; i++) { c = c.yx + int2(1, 0); c.y ^= 1; s += x * c.x; } return s; }
[Differentiable] float truths(float x) { bool2 b = bool2(true, false); b.y = !b.y; b[0] = b.y && x > 100; return x * (b.x ? 2.0 : 3.0) + (b.y ? x * x : 0); }
[Differentiable] float listed(float x) { int2 all[3] = { int2(1, 2), int2(3, 4), int2(5, 6) }; all[1].y = all[2].x; all[0] = all[1]; float s = 0; for (int i = 0; i < 3; i++) s += x * all[i].y; return s; }
[Differentiable] float bits(float x) { uint2 u = uint2(asuint(x), 1u); u.y += u.x; return x * asfloat(u.y - 1u); }
[Differentiable] T same<T : IDifferentiable>(T a) { T b = a; return b; }
[Differentiable] float generic(float x) { int2 a = same(int2(2, 3)); int b = same(a.y); a[0] = same(b); return x * a.x + same(x) * a.y; }
[Differentiable] float converted(float x) { int k = int(x); int2 a = int2(int(x), int(x + 1)); a.x = k; float2 r = float2(a); return dot(r, float2(x, x)); }
[Differentiable] float functions(float x) { int2 a = int2(1, 2); a += int2(1, 1) * a.yx; a <<= 1; a = max(a, a.yx); a = clamp(a, int2(0), int2(5)); return x * (a.x + a.y); }
[Differentiable] float maybe(float x) { Optional<int2> t = none; if (x > 1) t = int2(4, 5); int2 r = t.hasValue ? t.value : int2(0); r.y = 2; return x * r.x * r.y; }
[Differentiable] float chosen(float3 v, int i, bool is_square) { return is_square ? v[i] * v[i] : v[i]; }

#define SHOW(f) { var p = diffPair(3.0); bwd_diff(f)(p, 1.0); printf("%f %f %f\n", f(3.0), p.d, fwd_diff(f)(diffPair(3.0, 1.0)).d); }

void main()
{
    SHOW(one)
    SHOW(several)
    SHOW(rows)
    SHOW(through)
    SHOW(held)
    SHOW(again)
    SHOW(truths)
    SHOW(listed)
    SHOW(bits)
    SHOW(generic)
    SHOW(converted)
    SHOW(functions)
    SHOW(maybe)
    var v = diffPair(float3(1, 2, 3));
    var i = diffPair(1);
    var is_square = diffPair(true);
    bwd_diff(chosen)(v, i, is_square, 1.0);
    let d = v.d;
    printf("%f %f %f\n", d.x, d.y, d.z);
}
