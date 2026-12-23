// targets: hlsl dxil
// Only HLSL tells whether what a buffer gives was in memory.

StructuredBuffer<float3> items;
ByteAddressBuffer raw;
RWStructuredBuffer<float4> result;

[shader("compute")]
[numthreads(1, 1, 1)]
void gather(uint3 id : SV_DispatchThreadID)
{
    uint a, b, c;
    float4 sum = float4(items.Load(id.x, a), 1);
    sum += float(raw.Load(int(id.x) * 4, b));
    sum.xyz += float3(raw.Load3(id.y * 4, c));
    if (CheckAccessFullyMapped(a) && CheckAccessFullyMapped(b) && CheckAccessFullyMapped(c))
        result[id.x] = sum;
}
