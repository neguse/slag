// targets: spirv glsl metal hlsl
// Only Khronos has variables between stages with numbers of 64 bits. The others pass both halves.
struct Vertex
{
    float4 position : SV_Position;
    uint64_t id : ID;
    int64_t2 place : PLACE;
    uint64_t marks[2] : MARKS;
}

[shader("vertex")]
Vertex place(uint id : SV_VertexID, uint64_t mark : MARK)
{
    Vertex v = {};
    v.id = mark + id;
    v.place = int64_t2(id, -1);
    v.marks[1] = mark;
    return v;
}

[shader("fragment")]
float4 shade(Vertex v) : SV_Target
{
    return float4(v.id, v.place.x, v.place.y, v.marks[0] + v.marks[1]);
}
