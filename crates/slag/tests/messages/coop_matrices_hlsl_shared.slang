// targets: hlsl-6.10
using namespace linalg;

typealias Sum = CoopMat<float, MemoryScope.Subgroup, 4, 4, CoopMatMatrixUse.MatrixAccumulator>;

groupshared float tiles[2][16];

[shader("compute")]
[numthreads(32, 1, 1)]
void part_of_shared_memory(uint3 id : SV_GroupThreadID)
{
    Sum(1).Store<CoopMatMatrixLayout.RowMajor>(tiles[1], 0, 4);
}
