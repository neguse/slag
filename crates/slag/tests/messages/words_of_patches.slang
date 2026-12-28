struct Vertex
{
    float4 place : SV_Position;
}

struct Factors
{
    float edges[3] : SV_TessFactor;
    float inside : SV_InsideTessFactor;
}

Factors divide() { return { { 1, 1, 1 }, 1 }; }

[shader("hull")]
[domain("cube")]
[partitioning("integer")]
[outputtopology("triangle_cw")]
[outputcontrolpoints(3)]
[patchconstantfunc("divide")]
Vertex unknown_domain(InputPatch<Vertex, 3> v, uint i : SV_OutputControlPointID) { return v[i]; }

[shader("hull")]
[domain("tri")]
[partitioning("half")]
[outputtopology("triangle_cw")]
[outputcontrolpoints(3)]
[patchconstantfunc("divide")]
Vertex unknown_partitioning(InputPatch<Vertex, 3> v, uint i : SV_OutputControlPointID) { return v[i]; }

[shader("hull")]
[domain("tri")]
[partitioning("integer")]
[outputtopology("square")]
[outputcontrolpoints(3)]
[patchconstantfunc("divide")]
Vertex unknown_topology(InputPatch<Vertex, 3> v, uint i : SV_OutputControlPointID) { return v[i]; }
