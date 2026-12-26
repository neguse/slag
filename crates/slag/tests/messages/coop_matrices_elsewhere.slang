// targets: hlsl-6.9
// A shader model that is too low has no such matrices.
using namespace linalg;

groupshared float tile[16];

[shader("compute")]
[numthreads(32, 1, 1)]
void run()
{
    CoopMat<float, MemoryScope.Subgroup, 4, 4, CoopMatMatrixUse.MatrixAccumulator>(1).Store<CoopMatMatrixLayout.RowMajor>(tile, 0, 4);
}
