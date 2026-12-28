// targets: wgsl
RWStructuredBuffer<uint> result;

[shader("compute")]
[numthreads(8, 8, 1)]
[WaveSize(32)]
void sum(uint3 id : SV_DispatchThreadID)
{
    result[id.x] = WaveActiveSum(id.x);
}
