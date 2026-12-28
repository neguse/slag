struct Vertex
{
    float4 place : SV_Position;
    float2 uv : UV;
}

[shader("mesh")]
[numthreads(1, 1, 1)]
void without_topology(out vertices Vertex v[3], out indices uint3 n[1])
{
    SetMeshOutputCounts(3, 1);
}

[shader("mesh")]
[outputtopology("triangle")]
[numthreads(1, 1, 1)]
void said_twice(out vertices OutputVertices<Vertex, 3> v, out indices uint3 n[1])
{
    SetMeshOutputCounts(3, 1);
}
