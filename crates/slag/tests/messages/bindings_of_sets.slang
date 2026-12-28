struct Material
{
    float4 color;
}

[[vk::binding(1, 0)]] ParameterBlock<Material> material;

[shader("fragment")]
float4 paint() : SV_Target
{
    return material.color;
}
