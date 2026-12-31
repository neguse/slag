// targets: hlsl dxil
import experimental.workgraph;
using namespace linalg;
typealias Sum = CoopMat<float, MemoryScope.Workgroup, 4, 16, CoopMatMatrixUse.MatrixAccumulator>;
RWByteAddressBuffer numbers;

[shader("node")] [NodeLaunch("thread")]
void later() { numbers.Store(0, 1); }

[shader("compute")] [numthreads(32, 1, 1)]
void sums() { (Sum(1) * 2).Store<CoopMatMatrixLayout.RowMajor>(numbers, 256, 16); }
