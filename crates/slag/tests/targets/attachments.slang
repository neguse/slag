// targets: spirv glsl hlsl metal
// What earlier subpasses have written for the pixel, read directly and through functions.

[[vk::input_attachment_index(0)]] SubpassInput<int4> ids;
[[vk::input_attachment_index(2)]] SubpassInput<float> depths;
[[vk::input_attachment_index(1)]] SubpassInput albedo;
Texture2D<float4> tints;

float3 read(SubpassInput t, float scale)
{
    return t.SubpassLoad().xyz * scale;
}

float2 both(float2 more)
{
    return more + depths.SubpassLoad();
}

[shader("fragment")]
float4 resolve(float4 place : SV_Position, float2 uv : UV) : SV_Target
{
    let id = ids.SubpassLoad();
    return float4(read(albedo, uv.x), id.y) + tints.Load(int3(int2(place.xy), id.x)) + both(uv).xyxy;
}
