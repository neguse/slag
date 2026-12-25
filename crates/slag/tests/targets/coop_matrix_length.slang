// targets: spirv
// A device needs the memory model of Vulkan for these matrices, also when a shader has no value of such a type.

RWStructuredBuffer<uint> length;

[shader("compute")]
[numthreads(32, 1, 1)]
void measure()
{
    length[0] = linalg.CoopMat<float, MemoryScope.Subgroup, 16, 8, linalg.CoopMatMatrixUse.MatrixA>.GetLength();
}
