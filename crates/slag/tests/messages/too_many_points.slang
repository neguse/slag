// targets: hlsl
struct Corner { float4 at : POS; };
struct Parts { float edges[3] : SV_TessFactor; float inner : SV_InsideTessFactor; };

Parts parts(InputPatch<Corner, 3> corners) { return { { 1, 1, 1 }, 1 }; }

[shader("hull")]
[domain("tri")]
[partitioning("integer")]
[outputtopology("triangle_cw")]
[outputcontrolpoints(3)]
[patchconstantfunc("parts")]
Corner hull(InputPatch<Corner, 40> corners, uint i : SV_OutputControlPointID)
{
    return corners[i];
}

[shader("domain")]
[domain("tri")]
float4 domain(Parts parts, float3 weights : SV_DomainLocation, OutputPatch<Corner, 50> points) : SV_Position
{
    return points[0].at * weights.x + points[1].at * parts.inner;
}
