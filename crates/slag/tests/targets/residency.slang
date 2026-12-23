// targets: spirv hlsl dxil
// Loads and samples that also tell whether all of their texels were in memory.

Texture2D<float4> colors;
Texture2D<float> depths;
Texture2DMS<float2> samples;
SamplerState s;
SamplerComparisonState c;

[shader("fragment")]
float4 shade(float2 uv : UV, float4 p : SV_Position) : SV_Target
{
    uint codes[5];
    float4 sum = colors.Sample(s, uv, int2(1, 0), 0.5, codes[0]);
    sum += colors.SampleLevel(s, uv, 2, int2(0, 0), codes[1]);
    sum += depths.SampleCmpLevelZero(c, uv, 0.5, int2(0, 0), codes[2]);
    sum += colors.Load(int3(int2(p.xy), 0), int2(1, 1), codes[3]);
    sum.xy += samples.Load(int2(p.xy), 1, int2(1, 1), codes[4]);
    bool all = true;
    for (int i = 0; i < 5; i++)
        all = all && CheckAccessFullyMapped(codes[i]);
    return all ? sum : float4(0);
}
