// targets: spirv-1.6 metal wgsl hlsl-6.8
// Only a compute shader can ask for the size of its waves on most targets. With Vulkan the host does it for every stage.

RWStructuredBuffer<uint> results;

[shader("compute")]
[numthreads(4, 1, 1)]
[WaveSize(4)]
void counts(uint i : SV_GroupIndex)
{
    results[i] = WaveActiveSum(i);
}

[shader("fragment")]
[WaveSize(8)]
float4 paints(float4 at : AT) : SV_Target
{
    return at;
}

[shader("vertex")]
[WaveSize(16)]
float4 places(float4 at : AT) : SV_Position
{
    return at;
}
