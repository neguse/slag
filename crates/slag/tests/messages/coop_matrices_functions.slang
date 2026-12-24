// targets: spirv
using namespace linalg;

typealias Sum<let M : int, let N : int> = CoopMat<float, MemoryScope.Subgroup, M, N, CoopMatMatrixUse.MatrixAccumulator>;

RWStructuredBuffer<float> numbers;

struct Reads : IFunc<float, uint, uint, float>
{
    RWStructuredBuffer<float> from;
    float operator()(uint row, uint column, float x) { return x + from[row]; }
}

[shader("compute")]
[numthreads(32, 1, 1)]
void functions(uint3 id : SV_GroupThreadID)
{
    Reads f;
    f.from = numbers;
    let mapped = Sum<4, 4>(1).MapElement(f);
    mapped.Store<CoopMatMatrixLayout.RowMajor>(numbers, 0, 4);
}

[shader("compute")]
[numthreads(32, 1, 1)]
void lambdas(uint3 id : SV_GroupThreadID)
{
    let from = numbers;
    let mapped = Sum<4, 4>(1).MapElement((uint row, uint column, float x) => x + from[column]);
    mapped.Store<CoopMatMatrixLayout.RowMajor>(numbers, 0, 4);
}
