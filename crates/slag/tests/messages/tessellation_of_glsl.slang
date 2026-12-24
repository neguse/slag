// targets: glsl
// GLSL reads these settings only in the domain shader, so they are lost here.
struct Point { float4 place : POSITION; }
struct Factors { float edges[3] : SV_TessFactor; float inside : SV_InsideTessFactor; }

Factors divide(InputPatch<Point, 3> from)
{
    return { { 1, 1, 1 }, 1 };
}

[shader("hull")]
[domain("tri")]
[partitioning("fractional_odd")]
[outputtopology("triangle_cw")]
[outputcontrolpoints(3)]
[patchconstantfunc("divide")]
Point keep(InputPatch<Point, 3> from, uint id : SV_OutputControlPointID)
{
    return from[id];
}
