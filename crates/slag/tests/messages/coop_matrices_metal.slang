// targets: metal
// Metal has only matrices of 8 rows and 8 columns.
using namespace linalg;

typealias Sum<T : ICoopElement, let N : int> = CoopMat<T, MemoryScope.Subgroup, N, N, CoopMatMatrixUse.MatrixAccumulator>;
RWStructuredBuffer<float> numbers;

[shader("compute")]
[numthreads(32, 1, 1)]
void shapes()
{
    Sum<float, 16>(1).Store<CoopMatMatrixLayout.RowMajor>(numbers, 0, 16);
    let whole = Sum<int, 8>(1);
    let group = CoopMat<float, MemoryScope.Workgroup, 8, 8, CoopMatMatrixUse.MatrixAccumulator>(1);
    group.Store<CoopMatMatrixLayout.RowMajor>(numbers, 0, 8);
}

[shader("compute")]
[numthreads(32, 1, 1)]
void sums()
{
    let a = CoopMat<float, MemoryScope.Subgroup, 8, 8, CoopMatMatrixUse.MatrixA>(1);
    let b = CoopMat<float, MemoryScope.Subgroup, 8, 8, CoopMatMatrixUse.MatrixB>(1);
    let sum = coopMatMulAdd<float, true>(a, b, Sum<float, 8>(1));
    (sum + sum).Store<CoopMatMatrixLayout.RowMajor>(numbers, 0, 8);
}
