// targets: metal
[[vk::input_attachment_index(2)]] SubpassInputMS<float4> samples;

struct Material
{
    [[vk::input_attachment_index(3)]] SubpassInput<float4> old;
}

ParameterBlock<Material> material;

[shader("fragment")]
float4 paint(int i : SV_SampleIndex) : SV_Target0
{
    return samples.SubpassLoad(i);
}

[shader("fragment")]
float4 paint_over() : SV_Target0
{
    return material.old.SubpassLoad();
}
