// An index can turn out to be a number that leads nowhere only after a function is put in the place of its call.
// The compilers behind this one refuse such a number, so nothing with it is in the output.
struct Pack { float list[3]; float2 pair; float3x3 grid; }
RWStructuredBuffer<float> result;
RWStructuredBuffer<Pack> packs;
groupshared float shared[4];

[ForceInline] float read(Pack p, int i) { return p.list[i] + p.pair[i] + p.grid[i][i]; }
[ForceInline] void write(inout Pack p, int i) { p.list[i] = 1; p.pair[i] = 2; p.grid[i] = float3(3); p.grid[i][1] = 4; }
[ForceInline] float keep(int i) { shared[i] = 1; return shared[i]; }
[ForceInline] void set(inout float x) { x += 1; }
[ForceInline] void hand(inout Pack p, int i) { set(p.list[i]); }
[ForceInline] float open(int i) { result[i] = 5; return result[i] + packs[i].list[1]; }

[shader("compute")]
[numthreads(1, 1, 1)]
void compute(uint3 id : SV_DispatchThreadID)
{
    Pack p = packs[id.x];
    write(p, 7);
    write(p, 1);
    hand(p, 7);
    hand(p, 1);
    packs[id.x] = p;
    write(packs[id.y], 9);
    result[0] = read(p, 5) + read(p, 1);
    result[1] = keep(9) + keep(2);
    result[2] = open(-1) + open(3);
}
