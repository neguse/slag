module surfaces;
import shades;

public struct Glossy : IShade
{
    public float a;
    public float b;
    [mutating] public void fill(float x, float y) { a = x; b = y; }
    [Differentiable] public float shade(float x) { return a * x * x + b; }
}
export public struct Mat : IShade = Glossy;

public struct Lots<T : IShade, let N : int> : IShade
{
    public T items[N];
    public float g;
    [mutating] public void fill(float a, float b)
    {
        for (int i = 0; i < N; i++)
            items[i].fill((i + 1) * a, i + 1);
        g = b;
    }
    [Differentiable]
    public float shade(float x)
    {
        float s = g * x;
        [ForceUnroll]
        for (int i = 0; i < N; i++)
            s += items[i].shade(x);
        return s;
    }
}
export public struct Many<T : IShade, let N : int> : IShade = Lots<T, N>;

/// It has a derivative, but the users of `Knob` cannot know that.
public struct Dial : IKnob, IDifferentiable
{
    public float v;
    [mutating] public void fill(float x) { v = x; }
    [Differentiable] public float scaled(float x) { return v * x; }
}
export public struct Knob : IKnob = Dial;

export public static const int count = 3;
export public [Differentiable] float curve(float x) { return x * x * x; }
export public float steep(float x) { return x * 2; }

export public struct Mixed
{
    public float x;
    public int k;
    public float2 y;
}
public extension Mixed : IDifferentiable {}
export public struct Two<T : IFloat> : IDifferentiable
{
    public T a;
    public T b;
}
