// targets: spirv
using namespace linalg;

RWByteAddressBuffer bytes;

[shader("compute")]
[numthreads(32, 1, 1)]
void raw_memory()
{
    let sum = CoopMat<float, MemoryScope.Subgroup, 8, 8, CoopMatMatrixUse.MatrixAccumulator>(1);
    bytes.Store(0, sum);
}
