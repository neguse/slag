// targets: spirv glsl metal hlsl dxil
// The size of `Item` is a multiple of 8, also in Direct3D, so `tail` is at 16 and the elements are 40 bytes apart.
struct Item
{
    uint64_t id;
    half weight;
}
struct Pair
{
    Item first;
    float tail;
    Item last;
}
struct Turn
{
    bool on;
    float3x3 by;
    half part;
}

StructuredBuffer<Pair> pairs;
StructuredBuffer<Turn> turns;
RWStructuredBuffer<Item> items;
RWStructuredBuffer<Turn> copies;

[shader("compute")]
[numthreads(4, 1, 1)]
void gather(uint i : SV_DispatchThreadID)
{
    Pair p = pairs[i];
    items[i].id = p.first.id + p.last.id;
    items[i].weight = half(p.tail + p.first.weight + p.last.weight);
    copies[i] = turns[i];
}
