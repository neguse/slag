// Functions whose forward derivative is zero, but that say how to go back.

[HasTrivialForwardDerivative]
[BackwardDerivative(squareBack)]
float square(float x) { return no_diff(product(x, x)); }
void squareBack(inout DifferentialPair<float> x, float change) { x = diffPair(x.p, 20 * x.p * change); }
float product(float a, float b) { return a * b; }

interface IScale : IDifferentiable
{
    [Differentiable] float scaled(float x);
}
struct Scale : IScale
{
    float by;

    [HasTrivialForwardDerivative]
    [BackwardDerivative(scaledBack)]
    float scaled(float x) { return by * x; }
    static void scaledBack(inout DifferentialPair<Scale> scale, inout DifferentialPair<float> x, float change)
    {
        x = diffPair(x.p, 10 * scale.p.by * change);
    }
}

[Differentiable] float sum(float x) { return square(x) + x; }
[Differentiable] float scale<T : IScale>(T t, float x) { return t.scaled(x) * 2; }

void main()
{
    var x = diffPair(3.0f);
    bwd_diff(square)(x, 1.0);
    printf("%g\n", x.d);
    x = diffPair(3.0f);
    bwd_diff(sum)(x, 1.0);
    printf("%g\n", x.d);
    printf("%g\n", fwd_diff(sum)(diffPair(3.0f, 1.0f)).d);

    Scale s = { 5 };
    var t = diffPair(s);
    x = diffPair(3.0f);
    bwd_diff(scale<Scale>)(t, x, 1.0);
    printf("%g\n", x.d);
}
