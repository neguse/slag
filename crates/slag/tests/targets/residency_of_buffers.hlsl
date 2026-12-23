StructuredBuffer<float3> items_0 : register(t0);

ByteAddressBuffer raw_0 : register(t1);

RWStructuredBuffer<float4> result_0 : register(u0);

float3 Load_0(uint location_0, out uint status_0)
{
    uint _S1;
    float3 _S2 = items_0.Load(location_0, _S1);
    status_0 = _S1;
    return _S2;
}

[shader("compute")]
[numthreads(1, 1, 1)]
void gather(uint3 id_0 : SV_DispatchThreadID)
{
    uint a_0;
    float3 _S3 = Load_0(id_0.x, a_0);
    uint b_0;
    uint _S4 = raw_0.Load(int(id_0.x) * 4L, b_0);
    float4 sum_0 = float4(_S3, 1.0f) + float(_S4);
    uint c_0;
    uint3 _S5 = raw_0.Load3(id_0.y * 4U, c_0);
    float4 sum_1 = sum_0;
    sum_1.xyz = sum_0.xyz + float3(_S5);
    if(CheckAccessFullyMapped(a_0) && CheckAccessFullyMapped(b_0) && CheckAccessFullyMapped(c_0))
    {
        result_0[id_0.x] = sum_1;
    }
}
