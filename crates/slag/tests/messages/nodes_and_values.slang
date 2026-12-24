// targets: hlsl-6.8
import experimental.workgraph;
RWStructuredBuffer<uint> values;

[shader("node")] [NodeLaunch("broadcasting")] [NodeDispatchGrid(1, 1, 1)] [numthreads(4, 1, 1)]
void read()
{
    let memory = (BarrierMemoryTypeFlags)values[0];
    Barrier(memory, BarrierSemanticFlags.GROUP_SYNC);
}
[shader("node")] [NodeLaunch("broadcasting")] [NodeDispatchGrid(1, 1, 1)] [numthreads(4, 1, 1)]
void calculated()
{
    uint n = values[0] + 1;
    Barrier(BarrierMemoryTypeFlags.UAV_MEMORY, (BarrierSemanticFlags)n);
}
