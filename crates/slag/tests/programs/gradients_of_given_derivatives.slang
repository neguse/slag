// The derivative that a function names is a function like any other, so it can name one for itself.
// The numbers in those are wrong on purpose, to show that nobody makes others from the body.

typealias Pair = DifferentialPair<float>;

[ForwardDerivative(forward_of_square)]
[BackwardDerivative(backward_of_square)]
float square(float x) { return x * x; }

[BackwardDerivative(backward_of_forward)]
[ForwardDerivative(forward_of_forward)]
Pair forward_of_square(Pair x) { return diffPair(x.p * x.p, 2 * x.p * x.d); }

void backward_of_square(inout Pair x, float d) { x = diffPair(x.p, 2 * x.p * d); }

void backward_of_forward(inout DifferentialPair<Pair> x, Pair.Differential d)
{
    x = diffPair(x.p, diffPair(50.0 * d.d, 7.0 * d.d));
}
DifferentialPair<Pair> forward_of_forward(DifferentialPair<Pair> x)
{
    return diffPair(forward_of_square(x.p), diffPair(30.0, 40.0 + x.d.p));
}

// This one says only how to go forward, but what it names can go back.
[ForwardDerivative(forward_of_cube)]
float cube(float x) { return x * x * x; }

[Differentiable]
Pair forward_of_cube(Pair x) { return diffPair(x.p * x.p * x.p, 3 * x.p * x.p * x.d); }

[Differentiable]
float slope_of_square(float x) { return fwd_diff(square)(diffPair(x, 1.0)).d; }

[Differentiable]
float slope_of_cube(float x) { return fwd_diff(cube)(diffPair(x, 1.0)).d; }

// The second argument has no derivative in the function, but it has one in what the function names.
[ForwardDerivative(forward_of_scaled)]
float scaled(float x, no_diff float by) { return x * by; }

[Differentiable]
Pair forward_of_scaled(Pair x, float by) { return diffPair(x.p * by, x.d * by); }

[Differentiable]
float slope_of_scaled(float x) { return fwd_diff(scaled)(diffPair(x, 1.0), x * x).d; }

float back(float at)
{
    var p = diffPair(at);
    bwd_diff(slope_of_square)(p, 1.0);
    return p.d;
}

void main()
{
    printf("%f %f\n", slope_of_square(3), back(3));
    printf("%f\n", fwd_diff(slope_of_square)(diffPair(3.0, 1.0)).d);

    var p = diffPair(2.0);
    bwd_diff(slope_of_cube)(p, 1.0);
    printf("%f %f\n", slope_of_cube(2), p.d);
    printf("%f\n", fwd_diff(slope_of_cube)(diffPair(2.0, 1.0)).d);

    p = diffPair(5.0);
    bwd_diff(slope_of_scaled)(p, 1.0);
    printf("%f %f\n", slope_of_scaled(5), p.d);

    // Without a function around.
    var twice = diffPair(diffPair(3.0, 1.0), diffPair(1.0, 0.0));
    printf("%f\n", fwd_diff(fwd_diff(square))(twice).d.d);
    bwd_diff(fwd_diff(square))(twice, diffPair(0.0, 2.0));
    printf("%f %f\n", twice.d.p, twice.d.d);
}
