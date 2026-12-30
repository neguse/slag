// What 'no_diff' cannot stand in front of. A conversion to the same type is no conversion.
struct Pair : IDifferentiable
{
    float a;
    property float b { [Differentiable] get { return a * a; } }
}
[Differentiable]
float sum(float x, Pair p, float2 v)
{
    float y = no_diff (x * x);
    y += no_diff -x;
    y += no_diff p.a;
    y += no_diff p.b;
    y += no_diff v.x;
    y += no_diff float(y);
    y += (no_diff (x > 0)) ? x : 1;
    y += no_diff 2.0;
    return y;
}
