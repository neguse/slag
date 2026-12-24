// targets: spirv-1.6
// capabilities: spvBindlessTextureNV
// The device has a number for each image and sampler, which stands for it without a binding.

struct Scene
{
    Texture2D<float4>.Handle base;
    SamplerState.Handle smooth;
    Sampler2D.Handle both;
    RWTexture2D<float4>.Handle target;
    StructuredBuffer<float4>.Handle tints;
}

ConstantBuffer<Scene> scene;
RWStructuredBuffer<uint2> found;

[shader("compute")]
[numthreads(4, 4, 1)]
void fill(uint3 at : SV_DispatchThreadID)
{
    float2 uv = float2(at.xy) / 4;
    float4 color = scene.base.SampleLevel(scene.smooth, uv, 0) + scene.both.SampleLevel(uv, 0);
    scene.target[at.xy] = color * scene.tints[at.x];
    let chosen = (at.x & 1) != 0 ? scene.base : Texture2D<float4>.Handle(uint2(1, 2));
    found[at.x] = uint2(chosen);
    found[at.y] = uint2(uint64_t(chosen) == 5 ? 1 : 0);
}
