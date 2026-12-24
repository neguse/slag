// targets: dxil-6.10
// Products of cooperative vectors with matrices that the driver holds, from shader model 6.10 on.

ByteAddressBuffer weights;
RWByteAddressBuffer gradients;

typedef CoopVecComponentType Kind;
typedef CoopVecMatrixLayout Order;

[shader("compute")]
[numthreads(4, 1, 1)]
void run(uint3 id : SV_DispatchThreadID)
{
    let input = coopVecLoad<8, half>(weights, 0);
    // The driver arranges this matrix, so the stride does not count.
    let hidden = coopVecMatMulAdd<half, 6>(input, Kind::Float16, weights, 128, Kind::Float16, weights, 1024, Kind::Float32, Order::InferencingOptimal, false, 16);
    // Four numbers are in each word of the bias, and the last word has two that do not count.
    let small = coopVecMatMulAdd<float, 6>(input, Kind::FloatE4M3, weights, 256, Kind::FloatE4M3, weights, 1088, Kind::FloatE4M3, Order::InferencingOptimal, true, 0);
    let bytes = coopVecLoad<3, uint>(weights, 16);
    let packed = coopVecMatMulPacked<int, 6>(bytes, Kind::SignedInt8Packed, 7, weights, 384, Kind::SignedInt8, Order::RowMajor, true, 8);
    // The operation takes no fewer than four columns, and no matrix from a buffer that the shader writes.
    let narrow = coopVecMatMul<float, 2>(CoopVec<float, 3>(1, 2, 3), Kind::Float32, weights, 512, Kind::Float32, Order::RowMajor, false, 12);

    coopVecOuterProductAccumulate(hidden, input, gradients, 256, 0, Order::TrainingOptimal, Kind::Float16);
    coopVecReduceSumAccumulate(small, gradients, 1024);
    packed.store(gradients, 2048 + 24 * int(id.x));
    narrow.store(gradients, 4096 + 8 * int(id.x));
}
