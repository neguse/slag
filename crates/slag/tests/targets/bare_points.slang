// targets: spirv glsl hlsl dxil
// Points and vertices that are single values. The compiler of DirectX takes only structs, so HLSL gets some.

struct Factors
{
    float edges[4] : SV_TessFactor;
    float inside[2] : SV_InsideTessFactor;
};

Factors divide(InputPatch<float4, 4> from : FROM, OutputPatch<float3, 4> made : MADE)
{
    Factors f;
    for (int i = 0; i < 4; i++)
        f.edges[i] = from[i].w;
    f.inside[0] = made[0].x;
    f.inside[1] = made[3].y;
    return f;
}

[shader("hull")]
[domain("quad")]
[partitioning("integer")]
[outputtopology("triangle_cw")]
[outputcontrolpoints(4)]
[patchconstantfunc("divide")]
float3 points(InputPatch<float4, 4> from : FROM, uint i : SV_OutputControlPointID) : MADE
{
    return from[i].xyz;
}

[shader("domain")]
[domain("quad")]
float4 surface(
    float edges[4] : SV_TessFactor,
    float inside[2] : SV_InsideTessFactor,
    float2 shift[2] : SHIFT,
    float2 at : SV_DomainLocation,
    const OutputPatch<float3, 4> made : MADE) : SV_Position
{
    let low = lerp(made[0], made[1], at.x);
    let high = lerp(made[2], made[3], at.x);
    return float4(lerp(low, high, at.y), edges[1]) + shift[1].xyxy;
}

[shader("geometry")]
[maxvertexcount(1)]
void corner(triangle float4 from[3] : FROM, inout PointStream<float4> made : SV_Position)
{
    made.Append(from[1]);
}

[shader("mesh")]
[outputtopology("triangle")]
[numthreads(3, 1, 1)]
void face(
    uint i : SV_DispatchThreadID,
    OutputIndices<uint3, 1> sides,
    OutputVertices<float4, 3> corners : SV_Position,
    OutputPrimitives<uint, 1> number : NUMBER)
{
    SetMeshOutputCounts(3, 1);
    corners[i] = float4(i, 0, 0, 1);
    if (i == 0)
    {
        sides[0] = uint3(0, 1, 2);
        number[0] = 7;
    }
}
