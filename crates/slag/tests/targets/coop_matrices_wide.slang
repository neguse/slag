// targets: spirv hlsl-6.10 dxil-6.10
// The numbers of a matrix by themselves, and calculations that HLSL makes one by one.
using namespace linalg;

typealias Sum = CoopMat<float, MemoryScope.Workgroup, 4, 16, CoopMatMatrixUse.MatrixAccumulator>;

RWByteAddressBuffer numbers;
RWStructuredBuffer<uint> found;

[shader("compute")]
[numthreads(32, 1, 1)]
void run(uint3 id : SV_GroupThreadID)
{
    var m = Sum.Load<CoopMatMatrixLayout.RowMajor>(numbers, 0, 16);
    for (int i = 0; i < m.getCount(); ++i)
        m[i] += id.x;
    m = -(m * 2 + m / Sum(4));
    let halves = CoopMat<half, MemoryScope.Workgroup, 4, 16, CoopMatMatrixUse.MatrixAccumulator>(m);
    halves.Store<CoopMatMatrixLayout.RowMajor>(numbers, 256, 16);
    found[id.x] = m < Sum(1) ? Sum.GetLength() : Sum.GetRowCount();
}
