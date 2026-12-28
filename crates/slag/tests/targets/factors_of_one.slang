// A vector with one component is a number in the code, so its product with a matrix is a scaled row or column.
StructuredBuffer<float1> ones;
StructuredBuffer<float1x3> wide;
StructuredBuffer<float3x1> tall;
StructuredBuffer<int1> counts;
StructuredBuffer<int1x2> pairs;
RWStructuredBuffer<float4> result;

[shader("compute")]
[numthreads(1, 1, 1)]
void multiply(uint3 id : SV_DispatchThreadID)
{
    uint i = id.x;
    result[0].xyz = mul(ones[i], wide[i]);
    result[1].xyz = mul(tall[i], ones[i]);
    result[2].xy = mul(counts[i], pairs[i]);
    result[3].x = mul(ones[i], mul(wide[i], tall[i])).x;
}
