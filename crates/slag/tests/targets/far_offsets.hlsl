Texture2D<float4> image_0 : register(t0);

Texture2DArray<float> images_0 : register(t1);

Texture3D<int4> solid_0 : register(t2);

RWStructuredBuffer<float4> results_0 : register(u0);

[shader("compute")]
[numthreads(4, 1, 1)]
void compute(uint3 id_0 : SV_DispatchThreadID)
{
    results_0[id_0.x] = image_0.Load(int3(int2(id_0.xy) + int2(8L, int(-9)), int(0))) + images_0.Load(int4(int3(id_0) + int3(int(-100), int(0), int(0)), 1L)) + float4(solid_0.Load(int4(int3(id_0) + int3(1L, 2L, 300L), int(0)))) + image_0.Load(int3(int2(id_0.xy), 1L), int2(int(-8), 7L));
}
