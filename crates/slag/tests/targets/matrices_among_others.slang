// targets: spirv hlsl-6.10 dxil-6.10 metal
// Cooperative matrices in arrays of other numbers. The program counts elements of the array, and Direct3D the numbers of the matrix.
using namespace linalg;

typealias Small = CoopMat<half, MemoryScope.Subgroup, 8, 8, CoopMatMatrixUse.MatrixAccumulator>;
typealias Whole = CoopMat<float, MemoryScope.Subgroup, 8, 8, CoopMatMatrixUse.MatrixAccumulator>;

ByteAddressBuffer given;
RWByteAddressBuffer found;
groupshared uint words[256];
groupshared half halves[256];

[shader("compute")]
[numthreads(32, 1, 1)]
void run(uint3 group : SV_GroupID)
{
    let small = Small.Load<CoopMatMatrixLayout.RowMajor>(given, 0, 16);
    small.Store<CoopMatMatrixLayout.RowMajor>(words, 32, 4);
    small.Store<CoopMatMatrixLayout.RowMajor>(words, group.x * 32, group.y);
    small.Store<CoopMatMatrixLayout.RowMajor>(halves, 64, 8);
    let whole = Whole.Load<CoopMatMatrixLayout.ColumnMajor>(given, 256, 32);
    whole.Store<CoopMatMatrixLayout.ColumnMajor>(words, 128, 8);
    GroupMemoryBarrierWithGroupSync();
    Small.Load<CoopMatMatrixLayout.RowMajor>(words, 32, 4).Store<CoopMatMatrixLayout.RowMajor>(found, 0, 16);
    Small.Load<CoopMatMatrixLayout.RowMajor>(halves, 64, 8).Store<CoopMatMatrixLayout.RowMajor>(found, 256, 16);
    Whole.Load<CoopMatMatrixLayout.ColumnMajor>(words, 128, 8).Store<CoopMatMatrixLayout.ColumnMajor>(found, 512, 32);
}
