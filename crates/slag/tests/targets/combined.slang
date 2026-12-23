// Textures with their own samplers.

Sampler2D<float4> base;
Sampler2D<float4> layers[3];
Sampler2DShadow shadow;
Texture2D<float4> plain;
SamplerState smooth;
RWStructuredBuffer<float4> colors;

float4 read(Sampler2D<float4> t, float2 at)
{
    uint width, height;
    t.GetDimensions(width, height);
    return t.SampleLevel(at, 0) + t.Load(int3(int2(at * float2(width, height)), 0));
}

[shader("compute")]
[numthreads(4, 1, 1)]
void mix_both(uint3 id : SV_DispatchThreadID)
{
    float2 at = float2(id.xy) * 0.25;
    float4 c = read(base, at) + read(layers[1], at);
    c += read(__makeCombinedTextureSampler(plain, smooth), at);
    colors[id.x] = c * shadow.SampleCmpLevelZero(at, 0.5);
}
