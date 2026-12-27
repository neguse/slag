StructuredBuffer<float3> items_0 : register(t0);

ByteAddressBuffer raw_0 : register(t1);

RWStructuredBuffer<float4> result_0 : register(u0);

[shader("compute")]
[numthreads(1, 1, 1)]
void gather(uint3 id_0 : SV_DispatchThreadID)
{
    uint a_0;
    float3 _S1 = items_0.Load(id_0.x, a_0);
    uint b_0;
    uint _S2 = raw_0.Load(int(id_0.x * 4U), b_0);
    float4 sum_0 = float4(_S1, 1.0f) + float(_S2);
    uint c_0;
    uint3 _S3 = raw_0.Load3(id_0.y * 4U, c_0);
    float4 sum_1 = sum_0;
    sum_1.xyz = sum_0.xyz + float3(_S3);
    if(CheckAccessFullyMapped(a_0) && CheckAccessFullyMapped(b_0) && CheckAccessFullyMapped(c_0))
    {
        result_0[id_0.x] = sum_1;
    }
}
