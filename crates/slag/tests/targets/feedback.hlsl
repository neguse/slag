FeedbackTexture2D<SAMPLER_FEEDBACK_MIN_MIP> levels_0 : register(u1);

FeedbackTexture2DArray<SAMPLER_FEEDBACK_MIP_REGION_USED> regions_0 : register(u2);

Texture2D<float> plain_0 : register(t0);

Texture2DArray<float4> layered_0 : register(t1);

SamplerState s_0 : register(s0);

float4 shade(float3 uv_0 : UV) : SV_Target
{
    levels_0.WriteSamplerFeedback(plain_0, s_0, uv_0.xy);
    levels_0.WriteSamplerFeedbackBias(plain_0, s_0, uv_0.xy, 0.5f, 4.0f);
    levels_0.WriteSamplerFeedbackLevel(plain_0, s_0, uv_0.xy, 6.0f);
    regions_0.WriteSamplerFeedback(layered_0, s_0, uv_0, 4.0f);
    regions_0.WriteSamplerFeedbackGrad(layered_0, s_0, uv_0, ddx(uv_0), ddy(uv_0));
    return (float4)1.0f;
}
