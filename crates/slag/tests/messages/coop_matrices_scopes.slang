// targets: spirv
// Vulkan knows cooperative matrices of subgroups and workgroups only.
using namespace linalg;

typealias Sum<let S : MemoryScope> = CoopMat<float, S, 4, 4, CoopMatMatrixUse.MatrixAccumulator>;

RWStructuredBuffer<float> numbers;

[shader("compute")]
[numthreads(32, 1, 1)]
void scopes()
{
    Sum<MemoryScope.Subgroup>(1).Store<CoopMatMatrixLayout.RowMajor>(numbers, 0, 4);
    Sum<MemoryScope.Workgroup>(1).Store<CoopMatMatrixLayout.RowMajor>(numbers, 0, 4);
    Sum<MemoryScope.Device>(1).Store<CoopMatMatrixLayout.RowMajor>(numbers, 0, 4);
}
