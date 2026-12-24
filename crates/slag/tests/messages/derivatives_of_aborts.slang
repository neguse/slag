// targets: spirv
RWStructuredBuffer<float> output;

[Differentiable]
float square(float x)
{
    if (x > 100) abort("%f is too large", x);
    return x * x;
}

[shader("compute")] [numthreads(1, 1, 1)]
void slopes()
{
    var pair = diffPair(2.0, 0.0);
    bwd_diff(square)(pair, 1.0);
    output[0] = pair.d;
}
