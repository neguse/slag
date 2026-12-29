// targets: metal wgsl hlsl
// Direct3D moves four texels by up to 32. Metal uses only four bits of an offset that is no constant, and WebGPU refuses it.

Texture2D<float4> image;
Texture2DArray<float> layers;
Texture2D<float> depth;
SamplerState near;
SamplerComparisonState compares;
StructuredBuffer<int2> offsets;
RWStructuredBuffer<float4> result;

[shader("compute")]
[numthreads(1, 1, 1)]
void main(uint3 id : SV_DispatchThreadID)
{
    float2 at = float2(id.xy) / 64;
    result[0] = image.GatherGreen(near, at, offsets[id.x]);
    result[1] = layers.GatherRed(near, float3(at, 2), offsets[id.y]);
    result[2] = depth.GatherCmp(compares, at, 0.5, offsets[id.z]);
    // A constant that is too far, and four of which one is.
    result[3] = image.Gather(near, at, int2(12, -20));
    result[4] = image.GatherRed(near, at, int2(0, 1), int2(7, -8), int2(8, 0), int2(-3, 2));
    // These are always near enough.
    result[5] = image.Gather(near, at, int2(id.xy & 7));
    for (int k = 0; k < 4; k++)
        result[6] += image.Gather(near, at, int2(k, k - 2));
}
