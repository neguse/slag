struct Vertex
{
    float4 place : SV_Position;
    float2 uv : UV;
}

[shader("mesh")]
[outputtopology("square")]
[numthreads(1, 1, 1)]
void unknown_topology(out vertices Vertex v[3], out indices uint3 n[1])
{
    SetMeshOutputCounts(3, 1);
}
