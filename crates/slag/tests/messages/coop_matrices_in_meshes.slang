// targets: hlsl-6.10
// Direct3D computes with these matrices only in compute shaders.
using namespace linalg;

[shader("mesh")]
[outputtopology("triangle")]
[numthreads(1, 1, 1)]
void run(out vertices float4 places[3] : SV_Position, out indices uint3 corners[1])
{
    let m = CoopMat<float, MemoryScope.Subgroup, 4, 4, CoopMatMatrixUse.MatrixA>(1);
    SetMeshOutputCounts(3, 1);
    for (int i = 0; i < 3; i++)
        places[i] = m[i];
    corners[0] = uint3(0, 1, 2);
}
