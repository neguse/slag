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
public extern static const int count;
public extern [Differentiable] float curve(float x);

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
