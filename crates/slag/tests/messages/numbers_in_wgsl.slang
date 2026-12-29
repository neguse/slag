// targets: wgsl
// In Vulkan a texture and a sampler can share a binding, and WebGPU refuses it.
Texture2D picture : register(t1);
SamplerState smooth : register(s1);
[[vk::binding(3)]] Sampler2D below;
[[vk::binding(4)]] Sampler2D above;

[shader("fragment")]
float4 apart(float2 at : AT) : SV_Target
{
    return picture.Sample(smooth, at);
}

[shader("fragment")]
float4 combined(float2 at : AT) : SV_Target
{
    return below.Sample(at) + above.Sample(at);
}

// This one uses each binding once.
[shader("fragment")]
float4 single(float2 at : AT) : SV_Target
{
    return picture.Load(int3(0)) + above.Sample(at);
}
