struct Vertex
{
    float4 place : SV_Position;
}

struct Factors
{
    float edges[5] : SV_TessFactor;
    float inside : SV_InsideTessFactor;
}

Factors divide() { return { { 1, 1, 1, 1, 1 }, 1 }; }

[shader("hull")]
[domain("tri")]
[partitioning("integer")]
[outputtopology("triangle_cw")]
[outputcontrolpoints(3)]
[patchconstantfunc("divide")]
Vertex run(InputPatch<Vertex, 3> v, uint i : SV_OutputControlPointID) { return v[i]; }
