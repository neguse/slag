module shades;

public interface IShade : IDifferentiable
{
    [mutating] void fill(float a, float b);
    [Differentiable] float shade(float x);
}
/// Nothing here says that such a value has a derivative.
public interface IKnob
{
    [mutating] void fill(float v);
    [Differentiable] float scaled(float x);
}
public extern struct Mat : IShade;
public extern struct Many<T : IShade, let N : int> : IShade;
public extern struct Knob : IKnob;
/// `Mat` means the definition where that is imported too.
public typedef Mat Shown;
public typedef Knob Turner;
public extern static const int count;
public extern [Differentiable] float curve(float x);
/// Nobody uses or supplies this one.
public extern [Differentiable] float curve(float2 x);

public struct Holder : IDifferentiable
{
    public Mat m;
    public float w;
}

[Differentiable]
public float twice(Mat m, float x)
{
    float y = m.shade(x);
    return y * m.shade(y);
}
[Differentiable]
public float turned(Knob k, float x) { return k.scaled(x) * x; }
[Differentiable]
public float held(Holder h, float x)
{
    Holder g = h;
    g.w = h.w * x;
    return g.m.shade(g.w);
}
[Differentiable]
public float power(float x)
{
    float y = x;
    [MaxIters(count)]
    for (int i = 0; i < count; i++)
        y = y * x;
    return y;
}
/// Only the declaration is known here.
public float slope(float x) { return fwd_diff(curve)(diffPair(x, 1.0)).d; }
public float slopeBack(float x)
{
    var p = diffPair(x);
    bwd_diff(curve)(p, 1.0);
    return p.d;
}

/// The derivative is known, and the body is left to another module.
[ForwardDerivative(steepForward)]
public extern float steep(float x);
public DifferentialPair<float> steepForward(DifferentialPair<float> x)
{
    return diffPair(x.p * 2, 7.0 * x.d);
}
[ForwardDifferentiable]
public float hill(float x) { return steep(x) * x; }

/// Both modules have the fields of these, so the derivatives have the same fields in both too.
public extern struct Mixed : IDifferentiable
{
    public float x;
    public int k;
    public float2 y;
}
public extern struct Two<T : IFloat> : IDifferentiable
{
    public T a;
    public T b;
}
public typedef Mixed Blend;
public typealias Couple<T : IFloat> = Two<T>;
[Differentiable]
public float mix(Mixed s, float t) { return s.x * t + s.y.y * s.y.x * s.k; }
public float mixForward(Mixed s, float t)
{
    Mixed.Differential d = {};
    d.x = 2;
    d.y = float2(1, 0);
    return fwd_diff(mix)(diffPair(s, d), diffPair(t, 1.0)).d;
}
public Mixed.Differential mixBack(Mixed s, float t)
{
    var p = diffPair(s);
    var q = diffPair(t);
    bwd_diff(mix)(p, q, 1.0);
    return p.d;
}
[Differentiable]
public T join<T : IFloat>(Two<T> g)
{
    Two<T> h = g;
    h.a = g.a * g.b;
    return h.a * h.b;
}
