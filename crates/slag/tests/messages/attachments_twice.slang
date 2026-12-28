[[vk::input_attachment_index(1)]] SubpassInput<float4> color;
[[vk::input_attachment_index(1)]] SubpassInput<float4> light;

[shader("fragment")]
float4 paint() : SV_Target0
{
    return color.SubpassLoad() + light.SubpassLoad();
}
