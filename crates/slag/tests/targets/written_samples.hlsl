RWTexture2DMS<float4> image_0 : register(u0);

RWTexture2DMSArray<uint> numbers_0 : register(u1);

RWTexture2DMS<float2, 4> pairs_0 : register(u2);

[shader("compute")]
[numthreads(1, 1, 1)]
void main(uint3 id_0 : SV_DispatchThreadID)
{
    image_0.sample[int(id_0.z)][id_0.xy] = image_0.sample[1L][int2(id_0.xy)] + 1.0f;
    numbers_0.sample[2L][id_0] = numbers_0.sample[1L][id_0] + 3U;
    pairs_0.sample[3L][id_0.xy] = float2(1.0f, 2.0f);
}
