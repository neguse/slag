// targets: spirv
struct Plain
{
    float by;
    [Differentiable] float times(float x) { return by * x; }
}
// Whoever gives the derivative from outside knows what it leaves out.
struct Quiet
{
    float by;
    float times(float x) { return by * x; }
}
__func_extension fwd_diff(Quiet.times)(no_diff Quiet self, DifferentialPair<float> x) -> DifferentialPair<float>
{
    return diffPair(self.times(x.p), self.by * x.d);
}
RWStructuredBuffer<float> output;

[ForwardDifferentiable]
float twice(float x)
{
    Plain plain = { 2 };
    Quiet quiet = { 3 };
    return plain.times(x) + quiet.times(x);
}

[shader("compute")] [numthreads(1, 1, 1)]
void slopes()
{
    output[0] = fwd_diff(twice)(diffPair(1.0, 1.0)).d;
}
