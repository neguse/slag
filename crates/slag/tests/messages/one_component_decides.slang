// `int + float3` keeps the fractions, but `int1 + float3` does not.
StructuredBuffer<int1> counts;
StructuredBuffer<float3> sizes;
RWStructuredBuffer<float3> results;

[shader("compute")]
[numthreads(1, 1, 1)]
void main()
{
    results[0] = counts[0] + sizes[0];
    results[1] = sizes[1] * counts[1];
    results[2] = counts[2].x + sizes[2];
    float2x2 turned = float2x2(1, 2, 3, 4) * counts[3];
    results[3] = float3(turned[0], 0);
}
