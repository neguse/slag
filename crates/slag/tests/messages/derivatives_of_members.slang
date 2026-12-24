// targets: spirv
struct Plain
{
    float by;
    [Differentiable] float times(float x) { return by * x; }
}
RWStructuredBuffer<float> output;

[Differentiable]
float twice(float x)
{
    Plain plain = { 2 };
    return plain.times(x);
}

[shader("compute")] [numthreads(1, 1, 1)]
void slopes()
{
    output[0] = fwd_diff(twice)(diffPair(1.0, 1.0)).d;
}
