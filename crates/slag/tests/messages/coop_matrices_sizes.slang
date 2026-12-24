// targets: spirv
using namespace linalg;

typealias Sum<let M : int, let N : int> = CoopMat<float, MemoryScope.Subgroup, M, N, CoopMatMatrixUse.MatrixAccumulator>;

RWStructuredBuffer<float> numbers;

[shader("compute")]
[numthreads(32, 1, 1)]
void sizes()
{
    let none = Sum<0, 4>(1);
    let everywhere = CoopMat<float, MemoryScope.CrossDevice, 4, 4, CoopMatMatrixUse.MatrixA>(1);
    TensorView<2, false, 1, 1> twice;
    TensorLayout<2, CoopMatClampMode.Undefined> layout;
    Sum<4, 4>(none[0] + everywhere[0]).Store(numbers, 0, layout, twice);
}
