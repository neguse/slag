// targets: hlsl
// Textures that note how another one is sampled.

FeedbackTexture2D<SAMPLER_FEEDBACK_MIN_MIP> levels;
FeedbackTexture2DArray<SAMPLER_FEEDBACK_MIP_REGION_USED> regions;
Texture2D<float> plain;
Texture2DArray<float4> layered;
SamplerState s;

[shader("fragment")]
float4 shade(float3 uv : UV) : SV_Target
{
    uint width, height;
    levels.GetDimensions(width, height);
    levels.WriteSamplerFeedback(plain, s, uv.xy);
    levels.WriteSamplerFeedbackBias(plain, s, uv.xy, 0.5, 4);
    levels.WriteSamplerFeedbackLevel(plain, s, uv.xy, 6);
    regions.WriteSamplerFeedback(layered, s, uv, 4);
    regions.WriteSamplerFeedbackGrad(layered, s, uv, ddx(uv), ddy(uv));
    return float4(width, height, 0, 1);
}
