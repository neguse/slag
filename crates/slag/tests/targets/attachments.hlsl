[[vk::input_attachment_index(3)]]
SubpassInput<int4> ids_0 : register(t0);

[[vk::input_attachment_index(2)]]
SubpassInput<float> depths_0 : register(t1);

[[vk::input_attachment_index(1)]]
SubpassInput<float4> albedo_0 : register(t2);

Texture2D<float4> tints_0 : register(t3);

float3 read_0(float scale_0)
{
    return albedo_0.SubpassLoad().xyz * scale_0;
}

float4 Load_0(int3 location_0)
{
    return tints_0.Load(location_0.xyz);
}

float2 both_0(float2 more_0)
{
    return more_0 + depths_0.SubpassLoad();
}

float4 resolve(float4 place_0 : SV_Position, float2 uv_0 : UV) : SV_Target
{
    int4 id_0 = ids_0.SubpassLoad();
    return float4(read_0(uv_0.x), float(id_0.y)) + Load_0(int3(int2(place_0.xy), id_0.x)) + both_0(uv_0).xyxy;
}
