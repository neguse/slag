// targets: glsl metal wgsl
// Each language has a last number for what the source can number, and its compiler refuses what comes after it.
[vk::constant_id(4294967294)] const int LATE = 1;
[vk::binding(1, 63)] ConstantBuffer<float4> tint;

struct Colors
{
    float4 near : SV_Target7;
    float4 far : SV_Target32;
}

[shader("fragment")]
Colors paint([[vk::location(4095)]] float4 light : LIGHT)
{
    return { light * LATE, tint };
}
