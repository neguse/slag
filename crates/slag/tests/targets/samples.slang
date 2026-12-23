// targets: spirv glsl hlsl metal
// A subpass input with several samples for each pixel.

[[vk::input_attachment_index(1)]] SubpassInputMS<float2> flows;

[shader("fragment")]
float4 resolve(uint i : SV_SampleIndex) : SV_Target
{
    return flows.SubpassLoad(int(i)).xyxy;
}
