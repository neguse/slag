// Products of cooperative vectors with matrices, whose form has to be known when the program is compiled.

ByteAddressBuffer matrix;
RWByteAddressBuffer sums;

typedef CoopVecComponentType Kind;
typedef CoopVecMatrixLayout Order;

CoopVec<float, 2> packed_without_a_number(CoopVec<uint, 1> v)
{
    return coopVecMatMul<float, 2>(v, Kind::SignedInt8Packed, matrix, 0, Kind::Float32, Order::RowMajor, false, 4);
}

CoopVec<float, 2> too_many_columns(CoopVec<uint, 1> v)
{
    return coopVecMatMulPacked<float, 2>(v, Kind::UnsignedInt8Packed, 5, matrix, 0, Kind::Float32, Order::RowMajor, false, 20);
}

CoopVec<float, 2> packed_matrix(CoopVec<float, 4> v)
{
    return coopVecMatMul<float, 2>(v, Kind::Float32, matrix, 0, Kind::SignedInt8Packed, Order::RowMajor, false, 4);
}

CoopVec<float, 2> order_of_the_caller(CoopVec<float, 4> v, Order order)
{
    return coopVecMatMul<float, 2>(v, Kind::Float32, matrix, 0, Kind::Float32, order, false, 16);
}

[shader("compute")]
[numthreads(1, 1, 1)]
void main(int3 id : SV_DispatchThreadID)
{
    let words = CoopVec<uint, 1>(1);
    let floats = CoopVec<float, 4>(1.0);
    let sum = packed_without_a_number(words) + too_many_columns(words) + packed_matrix(floats) + order_of_the_caller(floats, Order(id.x));
    coopVecReduceSumAccumulate(sum, sums, 0);
}
