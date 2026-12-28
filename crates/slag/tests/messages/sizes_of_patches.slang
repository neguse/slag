// targets: spirv hlsl
// A patch has a number of points, and they are at least one.

struct Vertex
{
    float4 place : SV_Position;
}

struct Factors
{
    float edges[3] : SV_TessFactor;
    float inside : SV_InsideTessFactor;
}

Factors divide(InputPatch<Vertex, 0> v) { return { { 1, 1, 1 }, 1 }; }

[shader("hull")]
[domain("tri")]
[partitioning("integer")]
[outputtopology("triangle_cw")]
[outputcontrolpoints(3)]
[patchconstantfunc("divide")]
Vertex receive(InputPatch<Vertex, 0> v, uint i : SV_OutputControlPointID) { return v[i]; }

[shader("domain")]
[domain("tri")]
Vertex place(Factors f, float3 at : SV_DomainLocation, const OutputPatch<Vertex, -1> v)
{
    return { v[0].place * at.x };
}

[shader("geometry")]
[maxvertexcount(3)]
void right(InputPatch<Vertex, 3> v, inout TriangleStream<Vertex> stream)
{
    stream.Append(v[2]);
}
