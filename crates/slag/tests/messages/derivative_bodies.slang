// Derivatives of functions that nobody has written.
[Differentiable] float left(float x);
[Differentiable] extern float later(float x);
[Differentiable] float inside(float x) { return later(x) * x; }

// The derivative that is given does not need the body.
[ForwardDerivative(forKnown)] [Differentiable] float known(float x);
DifferentialPair<float> forKnown(DifferentialPair<float> x) { return diffPair(x.p, 3 * x.d); }

RWStructuredBuffer<float> numbers;

[shader("compute")]
[numthreads(1, 1, 1)]
void main()
{
    var p = diffPair(numbers[0], 1.0);
    numbers[0] = fwd_diff(known)(p).d + fwd_diff(left)(p).d;
    bwd_diff(left)(p, 1.0);
    bwd_diff(inside)(p, 1.0);
    numbers[1] = p.d + inside(2);
}
