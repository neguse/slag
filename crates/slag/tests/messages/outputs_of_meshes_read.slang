struct Vertex
{
    float4 place : SV_Position;
    float2 uv : UV;
}

[shader("mesh")]
[outputtopology("triangle")]
[numthreads(1, 1, 1)]
void read_again(out vertices Vertex v[3], out indices uint3 n[1])
{
    SetMeshOutputCounts(3, 1);
    v[0].uv = 1;
    v[1].uv = v[0].uv;
    v[2].uv += 1;
}
