// targets: spirv
using namespace linalg;

typealias Sum<let M : int, let N : int> = CoopMat<float, MemoryScope.Subgroup, M, N, CoopMatMatrixUse.MatrixAccumulator>;

RWStructuredBuffer<Sum<4, 4>> matrices;

[shader("compute")]
[numthreads(32, 1, 1)]
void memory(uint3 id : SV_GroupThreadID)
{
    matrices[id.x] = Sum<4, 4>(1);
}
