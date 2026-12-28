// targets: spirv glsl metal hlsl dxil
// A gather takes an offset that nobody knows before the program runs.
Texture2D<float4> image;
Texture2DArray<float4> images;
Texture2D<float> depths;
SamplerState smooth;
SamplerComparisonState nearer;

[shader("fragment")]
float4 shade(float2 uv : UV, nointerpolation int4 offset : OFFSET) : SV_Target
{
    float4 sum = image.GatherGreen(smooth, uv, offset.xy);
    sum += images.Gather(smooth, float3(uv, 1), offset.zw);
    return sum + depths.GatherCmp(nearer, uv, 0.5, offset.yz);
}
