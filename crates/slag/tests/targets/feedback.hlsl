FeedbackTexture2D<SAMPLER_FEEDBACK_MIN_MIP> levels_0 : register(u0);

FeedbackTexture2DArray<SAMPLER_FEEDBACK_MIP_REGION_USED> regions_0 : register(u1);

Texture2D<float> plain_0 : register(t0);

Texture2DArray<float4> layered_0 : register(t1);

SamplerState s_0 : register(s0);

void GetDimensions_0(out uint width_0, out uint height_0)
{
    uint2 size_0;
    levels_0.GetDimensions(size_0.x, size_0.y);
    width_0 = size_0.x;
    height_0 = size_0.y;
}

float4 shade(float3 uv_0 : UV) : SV_Target
{
    uint width_1;
    uint height_1;
    GetDimensions_0(width_1, height_1);
    levels_0.WriteSamplerFeedback(plain_0, s_0, uv_0.xy);
    levels_0.WriteSamplerFeedbackBias(plain_0, s_0, uv_0.xy, 0.5f, 4.0f);
    levels_0.WriteSamplerFeedbackLevel(plain_0, s_0, uv_0.xy, 6.0f);
    regions_0.WriteSamplerFeedback(layered_0, s_0, uv_0, 4.0f);
    regions_0.WriteSamplerFeedbackGrad(layered_0, s_0, uv_0, ddx(uv_0), ddy(uv_0));
    return float4(float(width_1), float(height_1), 0.0f, 1.0f);
}
