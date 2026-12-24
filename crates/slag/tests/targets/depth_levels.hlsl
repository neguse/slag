Texture2D<float> depths_0 : register(t0);

Texture2D<float> shadows_0 : register(t1);

Texture2D<float> both_texture_0 : register(t2);

SamplerComparisonState both_sampler_0 : register(s0);

SamplerState plain_0 : register(s1);

SamplerComparisonState comparing_0 : register(s2);

void _Texture_GetDimensions_0(uint mipLevel_0, out uint width_0, out uint height_0, out uint numberOfLevels_0)
{
    uint2 size_0;
    uint _S1;
    shadows_0.GetDimensions(mipLevel_0, size_0.x, size_0.y, _S1);
    width_0 = size_0.x;
    height_0 = size_0.y;
    uint _S2;
    uint _S3;
    uint _S4;
    shadows_0.GetDimensions(0U, _S3, _S4, _S2);
    numberOfLevels_0 = _S2;
}

float4 shade(float3 at_0 : AT) : SV_Target
{
    float compared_0 = depths_0.SampleCmp(comparing_0, at_0.xy, at_0.z) + shadows_0.SampleCmp(comparing_0, at_0.xy, at_0.z);
    float together_0 = both_texture_0.SampleCmp(both_sampler_0, at_0.xy, at_0.z);
    float level_0 = shadows_0.CalculateLevelOfDetail(plain_0, at_0.xy);
    uint width_1;
    uint height_1;
    uint levels_0;
    _Texture_GetDimensions_0(0U, width_1, height_1, levels_0);
    return float4(compared_0, together_0, level_0, float(levels_0));
}
