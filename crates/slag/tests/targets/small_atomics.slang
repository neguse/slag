// targets: spirv glsl
// Atomic instructions on several small floats at once, and an atomic load that keeps the sign of a zero.

RWStructuredBuffer<half> ones;
RWStructuredBuffer<half2> twos;
RWStructuredBuffer<half4> fours;
RWStructuredBuffer<Atomic<float>> numbers;
RWStructuredBuffer<float> result;

[shader("compute")]
[numthreads(1, 1, 1)]
void run(uint3 id : SV_DispatchThreadID)
{
    uint i = id.x;
    result[0] = __atomic_add(ones[i], 1.0h);
    result[1] = __atomic_add(twos[i], half2(1, 2)).y;
    result[2] = __atomic_add(fours[i], half4(1)).w;
    result[3] = __atomic_max(twos[i], half2(1, 2)).y;
    result[4] = __atomic_min(fours[i], half4(1)).w;
    result[5] = __atomic_exchange(twos[i], half2(1)).x;
    result[6] = numbers[i].load();
}
