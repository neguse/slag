// targets: spirv glsl
// In the scalar layout the next field follows the last one of a struct directly. Here `tail` is at 12, and `next` at 44.
struct Item
{
    uint64_t id;
    float weight;
}
struct Line
{
    Item first;
    float tail;
    Item[2] items;
    float next;
}

StructuredBuffer<Line, ScalarDataLayout> lines;
RWStructuredBuffer<Item, ScalarDataLayout> results;

[shader("compute")]
[numthreads(4, 1, 1)]
void gather(uint i : SV_DispatchThreadID)
{
    results[i].id = lines[i].first.id + lines[i].items[1].id;
    results[i].weight = lines[i].tail + lines[i].next;
}
