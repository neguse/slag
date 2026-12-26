// targets: spirv glsl hlsl metal wgsl dxil
// The inner functions take every type, but devices only change numbers at once.
struct Entry { uint count; float weight; }

RWStructuredBuffer<uint> found;
RWStructuredBuffer<bool> flags;
RWStructuredBuffer<Entry> entries;
RWStructuredBuffer<float2x2> turns;
RWStructuredBuffer<uint[2]> pairs;
groupshared bool isDone;

[shader("compute")]
[numthreads(4, 1, 1)]
void run(uint3 id : SV_DispatchThreadID)
{
    uint pair[2] = { 1, 2 };
    found[0] = uint(__atomic_exchange(flags[id.x], true));
    found[1] = uint(__atomic_exchange(isDone, true));
    found[2] = __atomic_exchange(entries[id.x], Entry(1, 2)).count;
    found[3] = uint(__atomic_exchange(turns[id.x], float2x2(1, 2, 3, 4))[0][0]);
    found[4] = __atomic_exchange(pairs[id.x], pair)[0];
}
