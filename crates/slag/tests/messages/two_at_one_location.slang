// targets: spirv metal hlsl
struct Corner
{
    [[vk::location(0)]] float4 color : COLOR;
    [[vk::location(0)]] float4 light : LIGHT;
    float4 at : SV_Position;
};

[shader("vertex")]
Corner corner(uint i : SV_VertexID)
{
    return { float4(i), 1, 0 };
}

struct Uvs { float2 first : TEXCOORD0; float2 second : TEXCOORD1; };

[shader("fragment")]
float4 paint(Uvs uvs, float2 own : TEXCOORD1) : SV_Target
{
    return float4(uvs.first + uvs.second, own);
}
