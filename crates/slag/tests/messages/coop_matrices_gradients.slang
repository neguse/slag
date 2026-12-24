// targets: spirv
using namespace linalg;

typealias Sum = CoopMat<float, MemoryScope.Subgroup, 4, 4, CoopMatMatrixUse.MatrixAccumulator>;

Sum filled(float x) { return Sum(x); }
[Differentiable]
void grow(inout Sum sum, inout float x)
{
    sum[0] += 1;
    x *= 2;
}

[Differentiable]
float square(float x)
{
    let known = Sum(detach(x)) + no_diff Sum(x);
    Sum sum = Sum(x);
    sum[1] = x;
    sum = filled(x);
    grow(sum, x);
    return x * x * known[0] + sum[1];
}

RWStructuredBuffer<float> numbers;

[shader("compute")]
[numthreads(32, 1, 1)]
void main(uint3 id : SV_GroupThreadID)
{
    var x = diffPair(numbers[id.x]);
    bwd_diff(square)(x, 1.0);
    numbers[id.x] = x.d;
}
