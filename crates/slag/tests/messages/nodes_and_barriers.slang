// targets: hlsl-6.8
import experimental.workgraph;

[shader("node")] [NodeLaunch("broadcasting")] [NodeDispatchGrid(1, 1, 1)] [numthreads(4, 1, 1)]
void waits()
{
    Barrier((BarrierMemoryTypeFlags)0, BarrierSemanticFlags.REORDER);
    Barrier((BarrierMemoryTypeFlags)16, BarrierSemanticFlags.GROUP_SYNC);
    Barrier(BarrierMemoryTypeFlags.UAV_MEMORY, (BarrierSemanticFlags)9);
}
