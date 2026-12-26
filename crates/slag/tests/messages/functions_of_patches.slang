// targets: spirv hlsl
// The function for a whole patch runs in the hull stage too.

struct Factors
{
    float edges[3] : SV_TessFactor;
    float inside : SV_InsideTessFactor;
}

struct Corner
{
    float4 place : SV_Position;
}

StructuredBuffer<float> details;

float slope(uint i)
{
    return ddx(details[i]);
}

Factors fold(uint patch : SV_PrimitiveID)
{
    return { { 1, 1, 1 }, slope(patch) };
}

[shader("hull")]
[domain("tri")]
[partitioning("integer")]
[outputtopology("triangle_cw")]
[outputcontrolpoints(3)]
[patchconstantfunc("fold")]
Corner shape(InputPatch<Corner, 3> from, uint i : SV_OutputControlPointID)
{
    return from[i];
}
