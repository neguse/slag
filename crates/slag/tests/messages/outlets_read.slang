// targets: spirv hlsl metal
// The vertices of a mesh can only be written, also by an instruction that does both at once.

struct Corner { float4 position : SV_Position; int number : NUMBER; }

[numthreads(1, 1, 1)]
[outputtopology("triangle")]
[shader("mesh")]
void counted(OutputVertices<Corner, 3> corners, OutputIndices<uint3, 1> faces)
{
    SetMeshOutputCounts(3, 1);
    corners[0] = {};
    InterlockedAdd(corners[0].number, 1);
    corners[1].number += 2;
}
