struct Colors
{
    [[vk::location(0), vk::index(0)]] float4 color : SV_Target0;
    [[vk::location(0), vk::index(2)]] float4 factor : SV_Target1;
}

[shader("fragment")]
Colors paint() { return { 1, 0.5 }; }

struct Vertex
{
    float4 place : SV_Position;
    [[vk::location(1), vk::index(1)]] float3 light : LIGHT;
}

[shader("vertex")]
Vertex move(float3 at : AT) { return { float4(at * 2, 1), at }; }
