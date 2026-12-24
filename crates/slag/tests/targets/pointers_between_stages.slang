// targets: spirv glsl metal
// No variable between stages can be a pointer, so its number goes there. Metal passes only numbers of 32 bits.
struct Item { float3 color; int next; }
struct Vertex
{
    float4 position : SV_Position;
    Ptr<Item> item;
    Ptr<Item> others[2][3];
    float weight;
}
uniform Ptr<Item> items;

[shader("vertex")]
Vertex place(uint id : SV_VertexID)
{
    Vertex v = {};
    v.item = items + id;
    v.others[1][2] = v.item + 1;
    v.weight = id;
    return v;
}

[shader("fragment")]
float4 shade(Vertex v) : SV_Target
{
    return float4(v.item.color + v.others[1][2].color, v.weight);
}
