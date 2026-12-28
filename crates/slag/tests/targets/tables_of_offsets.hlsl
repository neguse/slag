Texture2D<float4> image_0 : register(t0);

Texture2DArray<float> images_0 : register(t1);

SamplerState smooth_0 : register(s0);

float4 blur(float2 uv_0 : UV, float4 at_0 : SV_Position) : SV_Target
{
    float4 sum_0 = 0.0f + image_0.SampleLevel(smooth_0, uv_0, 0.0f, int2(int(-1), int(0))) + image_0.SampleLevel(smooth_0, uv_0, 0.0f, int2(1L, int(0))) + image_0.SampleLevel(smooth_0, uv_0, 0.0f, int2(int(0), int(-1))) + image_0.SampleLevel(smooth_0, uv_0, 0.0f, int2(int(0), 1L));
    float4 sum_1 = sum_0 + images_0.SampleLevel(smooth_0, float3(uv_0, 0.0f), 0.0f, (int2)int(-1)) * 0.25f + images_0.SampleLevel(smooth_0, float3(uv_0, 1.0f), 0.0f, (int2)int(0)) * 0.5f + images_0.SampleLevel(smooth_0, float3(uv_0, 2.0f), 0.0f, (int2)1L) * 0.25f;
    int2 _S1 = int2(at_0.xy);
    return sum_1 + image_0.Load(int3(_S1, int(0)), int2(2L, 3L)) + image_0.Load(int3(_S1, int(0)), int2(int(-2), int(-3)));
}
