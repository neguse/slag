// targets: spirv metal glsl hlsl wgsl dxil
// Only the running shader knows which method gets the place. All threads count in the same one, so a copy would lose what the others add.

interface ICounter
{
    void count(inout int total);
}
struct Up : ICounter
{
    int step;
    void count(inout int total) { InterlockedAdd(total, step); }
}
struct Down : ICounter
{
    int step;
    void count(inout int total) { InterlockedAdd(total, -step); }
}

ICounter counter(int kind)
{
    if (kind == 0)
        return Up(3);
    return Down(2);
}

RWStructuredBuffer<int> totals;
groupshared int own[2];
uniform int kind;

[shader("compute")]
[numthreads(8, 1, 1)]
void compute_main(uint index : SV_GroupIndex)
{
    if (index == 0)
        own[1] = 6;
    GroupMemoryBarrierWithGroupSync();
    let chosen = counter(kind);
    chosen.count(own[1]);
    chosen.count(totals[2]);
    GroupMemoryBarrierWithGroupSync();
    if (index == 0)
        totals[0] = own[1];
}
