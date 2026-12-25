// targets: spirv
struct Vertex
{
    [[vk::location(1)]] double3 offset;
    [[vk::location(2)]] float4 place;
}
[shader("vertex")]
float4 overlapping(Vertex v) : SV_Position { return v.place + float(v.offset.z); }
