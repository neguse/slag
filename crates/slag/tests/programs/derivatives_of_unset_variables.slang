// What a function leaves without a value is zero in its derivatives, although it is undefined in the function itself.
// That holds for parts of variables and for results.
// A variable that is only set as a whole has no value there either, but its derivative is zero.
struct P : IDifferentiable { float a; float b; }

[Differentiable] float parts(float x, no_diff float c) { P s; if (c > 0) s.a = x; else s.b = x; return (s.a + 1) * (s.b + 2) * x; }
[Differentiable] float components(float x, no_diff float c) { float3 s; if (c > 0) s.y = x; else s.xz = float2(x, 2); return dot(s, float3(x, 10, 100)); }
[Differentiable] float elements(float x, no_diff float c) { float v[4]; [MaxIters(3)] for (int i = 0; i < 3; i++) { if (c > i) v[i + 1] = x * (i + 1); } return v[0] * x + v[1] + v[2] * x + v[3]; }
// Every round has a new variable.
[Differentiable] float rounds(float x, no_diff float c) { float s = 0; [MaxIters(3)] for (int i = 0; i < 3; i++) { float v[2]; if (i == 0) v[int(c)] = x; s += v[int(c)] * (i + 1); } return s; }
// What the caller had before is gone, as after every other call.
[Differentiable] void give(float x, no_diff float c, out float r) { if (c > 0) r = x * x; }
[Differentiable] float given(float x, no_diff float c) { float r = 5 * x; give(x, c, r); return r * x + x; }
[Differentiable] void giveParts(float x, no_diff float c, out P r) { if (c > 0) { r.a = x * x; return; } r.b = x; }
[Differentiable] float givenParts(float x, no_diff float c) { P r = { 5 * x, 7 * x }; giveParts(x, c, r); return r.a * 100 + r.b; }

[Differentiable] float whole(float x, no_diff float c) { float v; if (c > 0) v = x * x; return v; }

#define SHOW(f, c) { var p = diffPair(3.0); bwd_diff(f)(p, c, 1.0); let d = fwd_diff(f)(diffPair(3.0, 1.0), c); printf("%g %g %g\n", d.p, d.d, p.d); }

void main()
{
    for (int i = 0; i < 2; i++)
    {
        float c = i;
        SHOW(parts, c)
        SHOW(components, c)
        SHOW(elements, c)
        SHOW(rounds, c)
        SHOW(given, c)
        SHOW(givenParts, c)
        DifferentialPair<float> r = diffPair(8.0, 9.0);
        fwd_diff(give)(diffPair(3.0, 1.0), c, r);
        printf("%g %g\n", r.p, r.d);
        printf("%g\n", fwd_diff(whole)(diffPair(3.0, 1.0), c).d);
    }
}
