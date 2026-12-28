StructuredBuffer<float> ones_0 : register(t0);

StructuredBuffer<float3[1L]> wide_0 : register(t1);

StructuredBuffer<float[3L]> tall_0 : register(t2);

StructuredBuffer<int> counts_0 : register(t3);

StructuredBuffer<int2[1L]> pairs_0 : register(t4);

RWStructuredBuffer<float4> result_0 : register(u0);

[shader("compute")]
[numthreads(1, 1, 1)]
void multiply(uint3 id_0 : SV_DispatchThreadID)
{
    uint i_0 = id_0.x;
    result_0[int(0)].xyz = ones_0[i_0] * wide_0[i_0][0U];
    result_0[1L].xyz = ones_0[i_0] * float3(tall_0[i_0][0U], tall_0[i_0][1U], tall_0[i_0][2U]);
    result_0[2L].xy = float2(counts_0[i_0] * pairs_0[i_0][0U]);
    float1x1 _S1 = mul(float1x3(wide_0[i_0][0U]), float3x1(tall_0[i_0][0U], tall_0[i_0][1U], tall_0[i_0][2U]));
    result_0[3L].x = ones_0[i_0] * _S1[0U].x;
}
