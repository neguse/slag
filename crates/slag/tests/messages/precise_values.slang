// targets: metal wgsl
RWStructuredBuffer<float> result;

[shader("compute")]
[numthreads(1, 1, 1)]
void sum(uint3 id : SV_DispatchThreadID)
{
    precise float all = result[0] + result[1] + result[2];
    result[3] = all;
}
