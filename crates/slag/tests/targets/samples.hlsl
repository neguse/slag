[[vk::input_attachment_index(1)]]
SubpassInputMS<float2> flows_0 : register(t0);

float4 resolve(uint i_0 : SV_SampleIndex) : SV_Target
{
    return flows_0.SubpassLoad(int(i_0)).xyxy;
}
