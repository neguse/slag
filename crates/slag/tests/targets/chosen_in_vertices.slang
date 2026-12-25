// targets: spirv glsl hlsl dxil
// A mesh shader writes to elements that it chooses while it runs, where a vertex has no array of them.

struct Blob
{
    float3 at;
    float2 sizes[2];
};

struct Vertex
{
    float4 at : SV_Position;
    Blob blobs[2][2] : BLOBS;
};

struct Primitive
{
    nointerpolation uint2 marks[2] : MARKS;
    Blob middle[2] : MIDDLE;
};

uniform int which;

[shader("mesh")]
[numthreads(3, 1, 1)]
[outputtopology("triangle")]
void builds(
    uint i : SV_GroupThreadID,
    OutputVertices<Vertex, 3> vertices,
    OutputPrimitives<Primitive, 1> primitives,
    OutputIndices<uint3, 1> indices)
{
    SetMeshOutputCounts(3, 1);
    indices[0] = uint3(0, 1, 2);

    Vertex v = {};
    v.at = float4(i, 0, 0, 1);
    vertices[i] = v;
    // Two numbers are chosen here, and a part of what they lead to is written.
    vertices[i].blobs[i & 1][which].at.yz = float2(10, i);
    vertices[i].blobs[which][1].sizes[i & 1] = float2(20, i);
    vertices[i].blobs[1][which] = Blob(float3(30, 31, 32), { float2(33, 34), float2(35, i) });

    if (i == 0)
    {
        primitives[0].marks = { uint2(1, 2), uint2(3, 4) };
        primitives[0].marks[which].y = 5;
        primitives[0].middle[0] = Blob(float3(6), { float2(7), float2(8) });
        primitives[0].middle[1] = Blob(float3(60), { float2(70), float2(80) });
        primitives[0].middle[1 - which].sizes[1] = float2(9);
    }
}
