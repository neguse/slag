// The offset of a lookup has to be a constant, and here it is one as soon as the loop that chooses it is written out.
Texture2D<float4> image;
Texture2DArray<float> images;
SamplerState smooth;

static const int2 around[4] = { int2(-1, 0), int2(1, 0), int2(0, -1), int2(0, 1) };

struct Tap
{
    int2 offset;
    float weight;
}
static const Tap taps[3] = { { int2(-1, -1), 0.25 }, { int2(0, 0), 0.5 }, { int2(1, 1), 0.25 } };

[shader("fragment")]
float4 blur(float2 uv : UV, float4 at : SV_Position) : SV_Target
{
    float4 sum = 0;
    for (int i = 0; i < 4; i++)
        sum += image.SampleLevel(smooth, uv, 0, around[i]);
    for (int i = 0; i < 3; i++)
        sum += images.SampleLevel(smooth, float3(uv, i), 0, taps[i].offset) * taps[i].weight;
    int2 local[2] = { int2(2, 3), int2(-2, -3) };
    for (int i = 0; i < 2; i++)
        sum += image.Load(int3(int2(at.xy), 0), local[i]);
    return sum;
}
