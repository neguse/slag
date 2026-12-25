// targets: spirv glsl hlsl dxil
// More distances in one array than Direct3D has registers for them. Each is a value of its own there.

struct Cut
{
    float4 at : SV_Position;
    float planes[5] : SV_ClipDistance;
};

uniform float4 planes[5];

[shader("vertex")]
Cut cuts(float4 at : POSITION)
{
    Cut v;
    v.at = at;
    for (int i = 0; i < 5; i++)
        v.planes[i] = dot(at, planes[i]);
    return v;
}

[shader("mesh")]
[numthreads(3, 1, 1)]
[outputtopology("triangle")]
void builds(uint i : SV_GroupThreadID, OutputVertices<Cut, 3> vertices, OutputIndices<uint3, 1> indices)
{
    SetMeshOutputCounts(3, 1);
    vertices[i].at = planes[i];
    for (int k = 0; k < 5; k++)
        vertices[i].planes[k] = dot(planes[i], planes[k]);
    indices[0] = uint3(0, 1, 2);
}

[shader("fragment")]
float4 colors(Cut v, uint which : WHICH) : SV_Target
{
    return v.planes[which] * v.planes[4];
}
