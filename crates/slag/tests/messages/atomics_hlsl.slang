// targets: hlsl
RWStructuredBuffer<half> halves;
RWStructuredBuffer<float> floats;

[shader("compute")]
[numthreads(1, 1, 1)]
void exchange(uint id : SV_DispatchThreadID)
{
    __atomic_compare_exchange(floats[id], 1.0, 2.0);
    __atomic_compare_exchange(halves[id], 1.0h, 2.0h);
}
