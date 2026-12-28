// targets: spirv
Texture2D<float4> color : register(t0);
AppendStructuredBuffer<uint> list : register(u0);
[[vk::binding(1, 0)]] ConstantBuffer<float4> tint;

struct Mixed
{
    Texture2D<float4> texture;
    float4 color;
}

ConstantBuffer<Mixed> mixed : register(b2);

[shader("fragment")]
float4 paint() : SV_Target
{
    list.Append(1);
    return color.Load(int3(0)) + tint + mixed.color + mixed.texture.Load(int3(0));
}
