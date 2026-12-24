// targets: hlsl-6.10
using namespace linalg;

typealias Sum = CoopMat<float, MemoryScope.Subgroup, 4, 4, CoopMatMatrixUse.MatrixAccumulator>;

groupshared float tile[16];

[shader("compute")]
[numthreads(32, 1, 1)]
void sums_that_stop(uint3 id : SV_GroupThreadID)
{
    let a = CoopMat<float, MemoryScope.Subgroup, 4, 4, CoopMatMatrixUse.MatrixA>(1);
    let b = CoopMat<float, MemoryScope.Subgroup, 4, 4, CoopMatMatrixUse.MatrixB>(1);
    coopMatMulAdd<float, true>(a, b, Sum(1)).Store<CoopMatMatrixLayout.RowMajor>(tile, 0, 4);
    let alone = CoopMat<float, MemoryScope.Invocation, 4, 4, CoopMatMatrixUse.MatrixAccumulator>(1);
    tile[0] = alone[1];
}

// Matrices of a whole device, of numbers that HLSL does not have, and of a scope that only SPIR-V knows.
[shader("compute")]
[numthreads(32, 1, 1)]
void types_that_are_missing()
{
    tile[0] = CoopMat<float, MemoryScope.Device, 4, 4, CoopMatMatrixUse.MatrixAccumulator>(1)[1];
    tile[1] = CoopMat<float, MemoryScope.QueueFamily, 4, 4, CoopMatMatrixUse.MatrixAccumulator>(1)[1];
    tile[2] = float(CoopMat<BFloat16, MemoryScope.Subgroup, 4, 4, CoopMatMatrixUse.MatrixAccumulator>(BFloat16(1.0))[1]);
}
