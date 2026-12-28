// targets: metal-3.1 wgsl
globallycoherent RWStructuredBuffer<int> result;

[shader("compute")]
[numthreads(1, 1, 1)]
void fill()
{
    result[0] = 1;
}
