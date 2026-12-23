// Loads and stores that say more about an address than its type does. `validate.py` does not find this file, because not every target can compile it.

struct Point
{
    float3 at;
    float weight;
    float3x3 turn;
}

struct Roots
{
    Point* points;
    LayoutPtr<float4, DefaultDataLayout> colors;
}

ConstantBuffer<Roots> roots;

float weight<let bytes : int>(Point* from)
{
    return loadAligned<bytes * 2>(from).weight;
}

[numthreads(1, 1, 1)]
void compute_main(uint3 id : SV_DispatchThreadID)
{
    Point p = loadAligned<16>(roots.points + id.x);
    p.weight += weight<4>(roots.points);
    storeAligned<32>(roots.points, p);
    float4 color = loadAligned<16>(roots.colors);
    storeAligned<8>(roots.colors + 1, color);
    *roots.colors = color.wzyx;
}
