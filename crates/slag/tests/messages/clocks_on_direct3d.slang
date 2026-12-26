// targets: hlsl-6.8
// Other than what is written for Vulkan, nothing can take the place of a clock.

RWStructuredBuffer<uint> results;

[shader("compute")]
[numthreads(1, 1, 1)]
void measures(uint i : SV_GroupIndex)
{
    results[i] = getRealtimeClockLow();
}
