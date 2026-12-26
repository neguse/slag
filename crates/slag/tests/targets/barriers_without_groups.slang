// targets: spirv glsl hlsl dxil metal-2.4
// The memory of a group is left out where there is no group.

RWStructuredBuffer<uint> counts;
RWTexture2D<float4> painted;

void order()
{
    AllMemoryBarrier();
}

[shader("fragment")]
float4 fragment(float4 at : SV_Position) : SV_Target
{
    counts[0] = 1;
    painted[uint2(at.xy)] = 1;
    order();
    DeviceMemoryBarrier();
    return counts[1];
}

[shader("compute")]
[numthreads(4, 1, 1)]
void compute(uint i : SV_GroupIndex)
{
    counts[i] = 1;
    order();
    counts[i + 4] = counts[i ^ 1];
}
