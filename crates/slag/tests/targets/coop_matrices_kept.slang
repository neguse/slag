// targets: spirv hlsl-6.10 metal dxil-6.10
// Cooperative matrices inside of other values, in constants and in variables that live as long as the thread.
using namespace linalg;

typealias Sum = CoopMat<float, MemoryScope.Subgroup, 8, 8, CoopMatMatrixUse.MatrixAccumulator>;

struct Step
{
    Sum sum;
    int count;
}
static Step last = {};
static const Sum fixed[2] = { Sum(1), Sum(2) };
groupshared float tile[64];

Optional<Sum> find(uint k)
{
    if (k > 3)
        return none;
    return fixed[k & 1];
}

[shader("compute")]
[numthreads(32, 1, 1)]
void run(uint3 group : SV_GroupID)
{
    if (let sum = find(group.x))
        last.sum = sum;
    last.count++;
    Step steps[2] = {};
    steps[group.y & 1] = last;
    steps[0].sum.Store<CoopMatMatrixLayout.RowMajor>(tile, 0, 8);
}
