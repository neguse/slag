Texture2D<float4> image_0 : register(t0);

Texture2DArray<float4> images_0 : register(t1);

Texture2D<float> depths_0 : register(t2);

SamplerState smooth_0 : register(s0);

SamplerComparisonState nearer_0 : register(s1);

float4 shade(float2 uv_0 : UV, nointerpolation int4 offset_0 : OFFSET) : SV_Target
{
    return image_0.GatherGreen(smooth_0, uv_0, offset_0.xy) + images_0.Gather(smooth_0, float3(uv_0, 1.0f), offset_0.zw) + depths_0.GatherCmp(nearer_0, uv_0, 0.5f, offset_0.yz);
}
