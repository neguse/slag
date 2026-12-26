// targets: spirv-1.2
// Before SPIR-V 1.3 only the threads of a group can wait for each other.

RWStructuredBuffer<uint> counts;

[shader("fragment")]
float4 paint(float4 color : COLOR) : SV_Target
{
    counts[0] = 1;
    AllMemoryBarrierWithWaveSync();
    return color * counts[1];
}
