// targets: spirv hlsl-6.10 metal dxil-6.10
// Cooperative matrices with what all languages that have them can do.
using namespace linalg;

typealias Sum = CoopMat<float, MemoryScope.Subgroup, 8, 8, CoopMatMatrixUse.MatrixAccumulator>;
typealias Left = CoopMat<float, MemoryScope.Subgroup, 8, 8, CoopMatMatrixUse.MatrixA>;
typealias Right = CoopMat<float, MemoryScope.Subgroup, 8, 8, CoopMatMatrixUse.MatrixB>;

ByteAddressBuffer given;
RWByteAddressBuffer found;
groupshared float tile[256];

struct Pair
{
    Sum sum;
    float scale;
    Left factors[2];
}
Pair make(float x, uint k)
{
    Pair p;
    p.sum = Sum(0);
    p.scale = x;
    for (int i = 0; i < 2; ++i)
        p.factors[i] = Left(x + i);
    p.factors[k] = Left.Load<CoopMatMatrixLayout.RowMajor>(given, 64 * k, 8);
    return p;
}
Sum choose(bool first, Sum a, Sum b) { return first ? a : b; }

[shader("compute")]
[numthreads(32, 1, 1)]
void run(uint3 group : SV_GroupID)
{
    let p = make(group.x, group.y & 1);
    let right = Right.Load<CoopMatMatrixLayout.ColumnMajor>(given, 256, 8);
    var sum = coopMatMulAdd<float, false>(p.factors[group.z & 1], right, p.sum);
    let once = sum;
    for (uint i = 0; i < group.y; ++i)
        sum = coopMatMulAdd<float, false>(p.factors[1], right, sum);
    sum = choose(p.scale > 3, sum, once);
    sum.Store<CoopMatMatrixLayout.RowMajor>(tile, group.x, 8);
    let again = Sum.Load<CoopMatMatrixLayout.RowMajor>(tile, 64, 8);
    // A place that is not known has the least alignment.
    again.Store<CoopMatMatrixLayout.ColumnMajor>(found, 64, 8);
    again.Store<CoopMatMatrixLayout.ColumnMajor>(found, group.x, 8);
}
