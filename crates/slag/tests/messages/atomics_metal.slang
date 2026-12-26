// targets: metal-2.4 metal-3.2
// What Metal does not have in its instructions on memory that threads share.
RWStructuredBuffer<Atomic<float>> floats;
RWStructuredBuffer<Atomic<half>> halves;
RWStructuredBuffer<uint64_t> wide;
RWTexture2D<float> image;
RWStructuredBuffer<uint64_t> output;
groupshared Atomic<float> shared;

[shader("compute")] [numthreads(4, 1, 1)]
void of_buffers(uint3 id : SV_DispatchThreadID)
{
    floats[0].add(1.0);
    floats[0].max(1.0);
    halves[0].store(1.0h);
    InterlockedAdd(wide[0], 1);
}

[shader("compute")] [numthreads(4, 1, 1)]
void of_others(uint3 id : SV_DispatchThreadID)
{
    float old;
    shared.store(1.0);
    InterlockedExchange(image[id.xy], 1.0, old);
    output[id.x] = WaveActiveSum(output[id.x]);
}
