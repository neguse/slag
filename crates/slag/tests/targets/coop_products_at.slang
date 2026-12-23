// targets: spirv
// The same with addresses, structured buffers and shared memory, which only SPIR-V has.

struct Data
{
    half* matrix;
    int* bias;
    float* sums;
}
[vk::push_constant] Data data;
StructuredBuffer<int8_t> bytes;
RWStructuredBuffer<float> sums;
groupshared half gradients[256];

typedef CoopVecComponentType Kind;
typedef CoopVecMatrixLayout Order;

[shader("compute")]
[numthreads(4, 1, 1)]
void run()
{
    let input = coopVecLoad<4, half>(data.matrix);
    let first = coopVecMatMulAdd<int, 4>(input, Kind::Float16, (void*)data.matrix, Kind::Float16, (void*)data.bias, Kind::SignedInt32, Order::RowMajor, false, 8);
    let second = coopVecMatMul<int, 4>(first, Kind::SignedInt32, bytes, 64, Kind::SignedInt8, Order::ColumnMajor, true, 4);
    let sum = CoopVec<float, 4>(second);

    coopVecOuterProductAccumulate(sum, sum, (void*)data.sums, 0, Order::TrainingOptimal, Kind::Float32);
    coopVecOuterProductAccumulate(sum, sum, sums, 64, 0, Order::TrainingOptimal, Kind::Float32);
    coopVecOuterProductAccumulate(input, input, gradients, 64, 0, Order::TrainingOptimal, Kind::Float16);
    coopVecReduceSumAccumulate(sum, (void*)data.sums);
    coopVecReduceSumAccumulate(sum, sums, 256);
    coopVecReduceSumAccumulate(input, gradients, 256);
}
