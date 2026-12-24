// targets: spirv
// What only SPIR-V has: functions of the numbers, tensors, and memory that other threads change.
using namespace linalg;

typealias Sum = CoopMat<float, MemoryScope.Subgroup, 4, 8, CoopMatMatrixUse.MatrixAccumulator>;

RWByteAddressBuffer numbers;
RWStructuredBuffer<float> plain;
RWStructuredBuffer<float, Std140DataLayout> padded;
uniform float* outside;
uniform float by;

float larger(float x, float y) { return max(x, y); }
float moved(uint row, uint column, float x) { return x + row * 8 + column; }
struct Scaled : IFunc<float, uint, uint, float, float>
{
    float by;
    float operator()(uint row, uint column, float x, float y) { return x * by + y; }
}
float byteOf(uint* block, uint at[2], uint inside[2]) { return ((*block >> (8 * inside[1])) & 0xff) + at[0]; }

[shader("compute")]
[numthreads(32, 1, 1)]
void run(uint3 id : SV_GroupThreadID)
{
    let m = Sum.LoadCoherent<CoopMatMatrixLayout.RowMajor>(outside, 0, 8, MemoryScope.Workgroup);
    let turned = m.Transpose();
    turned.Store<CoopMatMatrixLayout.RowMajor>(plain, 0, 4);
    let most = m.ReduceRowAndColumn<4, 8>(larger);
    let mapped = makeTuple(m.MapElement(moved), most).MapElement(Scaled(by));

    TensorLayout<2, CoopMatClampMode.Constant> all;
    let tensor = all.Dimension(16, 32).Slice(4, 4, 0, 8).ClampValue(asuint(1.0));
    TensorView<2, true, 1, 0> view;
    let part = Sum.Load(numbers, 0, tensor, view.Dimension(8, 4).Clip(0, 2, 0, 8));
    TensorLayout<2, CoopMatClampMode.Repeat> blocks;
    let decoded = Sum.Load<uint>(numbers, 512, blocks.BlockSize(1, 4).Dimension(4, 32), byteOf);
    (part + decoded * mapped).Store(numbers, 1024, tensor);
    mapped.StoreCoherent<CoopMatMatrixLayout.ColumnMajor>(outside, 32, 4, MemoryScope.Device);

    let left = CoopMat<int8_t, MemoryScope.Subgroup, 4, 16, CoopMatMatrixUse.MatrixA>(int8_t(3));
    let right = CoopMat<int8_t, MemoryScope.Subgroup, 16, 8, CoopMatMatrixUse.MatrixB>(int8_t(-2));
    let sum = coopMatMulAdd<int, true>(left, right, CoopMat<int, MemoryScope.Subgroup, 4, 8, CoopMatMatrixUse.MatrixAccumulator>(1));
    Sum(sum).Store<CoopMatMatrixLayout.RowMajor>(plain, 64, 8);
    // The elements of this buffer are 16 bytes apart, and the stride counts them.
    Sum.Load<CoopMatMatrixLayout.RowMajor>(padded, 2, 8).Store<CoopMatMatrixLayout.RowMajor>(padded, 64, 4);
}
