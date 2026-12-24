// targets: spirv glsl hlsl metal dxil
// The languages have several types for textures with depths. What a program asks a texture for must not depend on them.
Texture2D<float> depths;
DepthTexture2D shadows;
Sampler2DShadow both;
SamplerState plain;
SamplerComparisonState comparing;

[shader("fragment")]
float4 shade(float3 at : AT) : SV_Target
{
    float compared = depths.SampleCmp(comparing, at.xy, at.z) + shadows.SampleCmp(comparing, at.xy, at.z);
    float together = both.SampleCmp(at.xy, at.z);
    float level = shadows.CalculateLevelOfDetail(plain, at.xy);
    uint width, height, levels;
    shadows.GetDimensions(0, width, height, levels);
    return float4(compared, together, level, levels);
}
