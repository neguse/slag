// targets: spirv hlsl-6.10 glsl dxil
// Products of cooperative vectors with matrices in buffers, and sums in buffers. Where a target has no instruction for one, there is a loop.

ByteAddressBuffer weights;
RWByteAddressBuffer gradients;
RWStructuredBuffer<float> results;

typedef CoopVecComponentType Kind;
typedef CoopVecMatrixLayout Order;

[shader("compute")]
[numthreads(4, 1, 1)]
void run(uint3 id : SV_DispatchThreadID)
{
    let input = coopVecLoad<8, half>(weights, 0);
    let hidden = coopVecMatMulAdd<half, 6>(input, Kind::Float16, weights, 128, Kind::Float16, weights, 1024, Kind::Float32, Order::InferencingOptimal, false, 0);
    let bytes = coopVecLoad<2, uint>(weights, 16);
    let packed = coopVecMatMulPacked<float, 6>(bytes, Kind::SignedInt8Packed, 7, weights, 256, Kind::SignedInt8, Order::RowMajor, true, 8);
    let own = coopVecMatMul<float, 6>(hidden, Kind::Float16, gradients, 0, Kind::Float32, Order::ColumnMajor, false, 24);

    coopVecOuterProductAccumulate(hidden, input, gradients, 256, 0, Order::TrainingOptimal, Kind::Float16);
    coopVecOuterProductAccumulate(hidden, input, gradients, 512, 16, Order::RowMajor, Kind::Float16);
    coopVecReduceSumAccumulate(hidden, gradients, 1024);

    let sum = packed + own;
    results[id.x] = sum[id.x] + sum[5];
}
