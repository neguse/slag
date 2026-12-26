// No hardware adds an offset of this size to the coordinate of a texel, so the shader does it.

Texture2D<float4> image;
Texture2DArray<float> images;
Texture3D<int4> solid;
RWStructuredBuffer<float4> results;

[shader("compute")]
[numthreads(4, 1, 1)]
void compute(uint3 id : SV_DispatchThreadID)
{
    float4 sum = image.Load(int3(id.xy, 0), int2(8, -9));
    sum += images.Load(int4(id, 1), int2(-100, 0));
    sum += solid.Load(int4(id, 0), int3(1, 2, 300));
    // These fit.
    sum += image.Load(int3(id.xy, 1), int2(-8, 7));
    results[id.x] = sum;
}
