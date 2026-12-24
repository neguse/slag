// The derivatives that a program gives for a method take the object in the way in which the method takes it.

struct Scale
{
    float by;

    [constref] [NoDiffThis]
    float apply(float x) { return by * x; }
}
extension Scale
{
    [constref] [NoDiffThis] [ForwardDerivativeOf(apply)]
    DifferentialPair<float> applyForward(DifferentialPair<float> x)
    {
        return diffPair(by * x.p, 100 * x.d);
    }
    [constref] [NoDiffThis] [BackwardDerivativeOf(apply)]
    void applyBackward(inout DifferentialPair<float> x, float d)
    {
        x = diffPair(x.p, 1000 * by * d);
    }
}

// Here the derivatives leave something in the object itself.
struct Table
{
    float entries[3];
    float gradients[3];

    [__ref] [NoDiffThis]
    float read(uint i, float x) { return entries[i] * x; }
}
extension Table
{
    [__ref] [NoDiffThis] [BackwardDerivativeOf(read)]
    void readBackward(uint i, inout DifferentialPair<float> x, float d)
    {
        gradients[i] += d * x.p;
        x = diffPair(x.p, d * entries[i]);
    }
    [__ref] [NoDiffThis] [ForwardDerivativeOf(read)]
    DifferentialPair<float> readForward(uint i, DifferentialPair<float> x)
    {
        gradients[i] += 1;
        return diffPair(entries[i] * x.p, entries[i] * x.d);
    }
}

static Table table = { { 2, 3, 4 }, { 0, 0, 0 } };

[Differentiable] float scaled(no_diff Scale s, float x) { return s.apply(x) * 2; }
[Differentiable] float looked(float x) { return table.read(1, x) + table.read(2, x * x); }

void main()
{
    Scale s = { 3 };
    let forward = fwd_diff(scaled)(s, diffPair(5.0f, 1.0f));
    printf("%f %f\n", forward.p, forward.d);
    var x = diffPair(5.0f);
    bwd_diff(scaled)(s, x, 1.0f);
    printf("%f\n", x.d);

    let read = fwd_diff(looked)(diffPair(2.0f, 1.0f));
    printf("%f %f\n", read.p, read.d);
    printf("%f %f %f\n", table.gradients[0], table.gradients[1], table.gradients[2]);
    var y = diffPair(2.0f);
    bwd_diff(looked)(y, 1.0f);
    printf("%f\n", y.d);
    printf("%f %f %f\n", table.gradients[0], table.gradients[1], table.gradients[2]);
}
