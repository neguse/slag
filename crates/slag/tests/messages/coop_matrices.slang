// targets: spirv
using namespace linalg;

typealias Sum<let M : int, let N : int> = CoopMat<float, MemoryScope.Subgroup, M, N, CoopMatMatrixUse.MatrixAccumulator>;
typealias Left = CoopMat<float, MemoryScope.Subgroup, 4, 8, CoopMatMatrixUse.MatrixA>;
typealias Right = CoopMat<float, MemoryScope.Subgroup, 6, 4, CoopMatMatrixUse.MatrixB>;

[shader("compute")]
[numthreads(32, 1, 1)]
void shapes()
{
    // The columns of the first factor are not the rows of the second one.
    let product = coopMatMulAdd<float, false>(Left(1), Right(1), Sum<4, 4>(0));
    let sum = Sum<4, 4>(1) + Sum<4, 8>(1);
    let kind = CoopMat<bool, MemoryScope.Subgroup, 4, 4, CoopMatMatrixUse.MatrixA>(true);
    TensorLayout<6, CoopMatClampMode.Undefined> layout;
}
