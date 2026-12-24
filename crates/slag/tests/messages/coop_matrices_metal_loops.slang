// targets: metal
// Comparing needs single numbers, which Metal does not give.
using namespace linalg;

RWStructuredBuffer<float> numbers;

[shader("compute")]
[numthreads(32, 1, 1)]
void comparisons()
{
    let sum = CoopMat<float, MemoryScope.Subgroup, 8, 8, CoopMatMatrixUse.MatrixAccumulator>(1);
    numbers[0] = sum.equals(sum) ? 1 : 0;
}
