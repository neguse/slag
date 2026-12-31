// targets: spirv metal
// Generic code can have an array without elements next to cooperative matrices. What goes there is lost.
using namespace linalg;

typealias Small = CoopMat<half, MemoryScope.Subgroup, 8, 8, CoopMatMatrixUse.MatrixAccumulator>;
static const int SPARE = 0;
RWByteAddressBuffer found;
groupshared uint spare[SPARE];

[shader("compute")]
[numthreads(32, 1, 1)]
void run(uint3 group : SV_GroupID)
{
    let small = Small.Load<CoopMatMatrixLayout.RowMajor>(found, 0, 16);
    small.Store<CoopMatMatrixLayout.RowMajor>(spare, 32, 4);
    if (group.x > 1000) Small.Load<CoopMatMatrixLayout.RowMajor>(spare, 32, 4).Store<CoopMatMatrixLayout.RowMajor>(found, 256, 16);
    small.Store<CoopMatMatrixLayout.RowMajor>(found, 0, 16);
}
