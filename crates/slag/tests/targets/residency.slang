// targets: spirv hlsl-6.8 dxil-6.8
// Loads and samples that also tell whether all of their texels were in memory. Where a smallest level can be given, HLSL wants it before the status, and a cube has no offset.

Texture2D<float4> colors;
Texture2D<float> depths;
Texture2DMS<float2> samples;
TextureCube<float4> around;
SamplerState s;
SamplerComparisonState c;

[shader("fragment")]
float4 shade(float2 uv : UV, float4 p : SV_Position) : SV_Target
{
    uint codes[9];
    float4 sum = colors.Sample(s, uv, int2(1, 0), 0.5, codes[0]);
    sum += colors.SampleLevel(s, uv, 2, int2(0, 0), codes[1]);
    sum += depths.SampleCmpLevelZero(c, uv, 0.5, int2(0, 0), codes[2]);
    sum += colors.Load(int3(int2(p.xy), 0), int2(1, 1), codes[3]);
    sum.xy += samples.Load(int2(p.xy), 1, int2(1, 1), codes[4]);
    sum += depths.SampleCmpBias(c, uv, 0.5, 0.25, int2(1, 1), codes[5]);
    sum += depths.SampleCmpGrad(c, uv, 0.5, ddx(uv), ddy(uv), int2(1, 1), codes[6]);
    sum += around.Sample(s, p.xyz, int2(0, 0), 0.5, codes[7]);
    sum += around.SampleLevel(s, p.xyz, 2, int2(0, 0), codes[8]);
    bool all = true;
    for (int i = 0; i < 9; i++)
        all = all && CheckAccessFullyMapped(codes[i]);
    return all ? sum : float4(0);
}
