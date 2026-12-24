// How a matrix lies in memory is a part of the instruction, so no call can choose it while the shader runs.

ByteAddressBuffer matrix;
RWByteAddressBuffer sums;

typedef CoopVecComponentType Kind;
typedef CoopVecMatrixLayout Order;

CoopVec<float, 2> order_of_the_caller(CoopVec<float, 4> v, Order order)
{
    return coopVecMatMul<float, 2>(v, Kind::Float32, matrix, 0, Kind::Float32, order, false, 16);
}

[shader("compute")]
[numthreads(1, 1, 1)]
void main(int3 id : SV_DispatchThreadID)
{
    let sum = order_of_the_caller(CoopVec<float, 4>(1.0), Order(id.x));
    coopVecReduceSumAccumulate(sum, sums, 0);
}
