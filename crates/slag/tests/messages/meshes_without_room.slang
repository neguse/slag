// targets: spirv metal glsl
// An output of a mesh shader without elements gets room for one, because no target can declare it otherwise.
struct Vertex { float4 at : SV_Position; }

[shader("mesh")]
[numthreads(1, 1, 1)]
[outputtopology("triangle")]
void nothing(out vertices Vertex points[0], out indices uint3 triangles[0])
{
    SetMeshOutputCounts(0, 0);
}
