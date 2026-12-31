typealias Matrix = linalg.CoopMat<float, MemoryScope.Subgroup, 8, 8, linalg.CoopMatMatrixUse.MatrixA>;
RWStructuredBuffer<uint> output;

[shader("compute")] [numthreads(32, 1, 1)]
void fill()
{
    output[0] = Matrix.GetLength();
}
