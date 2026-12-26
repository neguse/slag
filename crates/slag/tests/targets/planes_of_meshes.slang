// targets: spirv metal glsl
// Metal has a size of points only in a mesh that is made of them, and takes the planes only in an array of C.

struct Corner
{
    float4 place : SV_Position;
    float size : SV_PointSize;
    float near : SV_ClipDistance0;
    float far[2] : SV_ClipDistance1;
    float3 color : COLOR;
};

[shader("mesh")]
[numthreads(1, 1, 1)]
[outputtopology("point")]
void points(OutputVertices<Corner, 1> vertices, OutputIndices<uint, 1> indices)
{
    SetMeshOutputCounts(1, 1);
    vertices[0] = { float4(1), 2, 3, { 4, 5 }, float3(6) };
    indices[0] = 0;
}

[shader("mesh")]
[numthreads(3, 1, 1)]
[outputtopology("triangle")]
void triangles(uint i : SV_GroupThreadID, OutputVertices<Corner, 3> vertices, OutputIndices<uint3, 1> indices)
{
    SetMeshOutputCounts(3, 1);
    vertices[i] = { float4(i), 1, i, { 2 * i, 3 * i }, float3(i) };
    indices[0] = uint3(0, 1, 2);
}

[shader("fragment")]
float4 shade(float3 color : COLOR) : SV_Target
{
    return float4(color, 1);
}
