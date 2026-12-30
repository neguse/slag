// 'no_diff' says that a function without a derivative is called on purpose.
// It takes no derivative away from anything else, so nobody should believe that it does.
float plain(float x) { return x * x; }
[Differentiable] float square(float x) { return x * x; }
[Differentiable] void twice(inout float x) { x *= 2; }
struct Pair : IDifferentiable
{
    float a;
    [Differentiable] float at(float x) { return a * x; }
    __subscript(int i) -> float { [Differentiable] get { return a * i; } }
}
interface IShape { [Differentiable] float marked(float x); float unmarked(float x); }
[Differentiable] float by_shape<T : IShape>(T shape, float x) { return no_diff shape.marked(x) + no_diff shape.unmarked(x); }

[Differentiable]
float gives(float x, Pair p, float2 v)
{
    let fixed = v;
    float y = no_diff square(x);
    y += no_diff exp(x);
    y += no_diff p.at(x);
    y += no_diff p[1];
    y += no_diff fixed[0];
    y += no_diff half(x);
    y += no_diff (x > 0 ? x : y);
    y += (no_diff Pair(x)).a;
    no_diff twice(y);
    no_diff y *= x;
    return y;
}
// Here it says something, or nothing could have a derivative.
[Differentiable]
float stops(float x, float2 v, int i)
{
    float y = no_diff plain(x) + no_diff floor(x) + no_diff v[0];
    y += no_diff square(2);
    y += no_diff float(i) + no_diff float(int(x)) + no_diff asfloat(asuint(x));
    return y;
}
