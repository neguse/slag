// targets: spirv metal hlsl dxil wgsl
// A constant offset that is too far for the hardware. Loads and gathers can add it to the coordinate, but nothing can stand for that of a sample.

Texture2D<float4> image;
Texture2DArray<float4> images;
SamplerState smooth;
SamplerComparisonState compares;
Texture2D<float> depth;

[shader("fragment")]
float4 near(float2 at : AT) : SV_Target
{
    return image.Sample(smooth, at, int2(-8, 7)) + image.Load(int3(int2(at), 0), int2(100, -100));
}

[shader("fragment")]
float4 far(float2 at : AT) : SV_Target
{
    return image.Sample(smooth, at, int2(0, 8)) + images.SampleLevel(smooth, float3(at, 1), 0, int2(-9, 3));
}

[shader("fragment")]
float4 compared(float2 at : AT) : SV_Target
{
    return depth.SampleCmpLevelZero(compares, at, 0.5, int2(20, 20));
}

[shader("fragment")]
float4 gathered(float2 at : AT) : SV_Target
{
    return image.Gather(smooth, at, int2(31, -32)) + image.Gather(smooth, at, int2(32, 0));
}
