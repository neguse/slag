// targets: hlsl-6.8
import experimental.workgraph;
RWBuffer<int> texels;

[shader("node")] [NodeLaunch("broadcasting")] [NodeDispatchGrid(1, 1, 1)] [numthreads(4, 1, 1)]
void read_from_texels()
{
    BarrierMemoryTypeFlags memory = (BarrierMemoryTypeFlags)texels[0];
    Barrier(memory, BarrierSemanticFlags.GROUP_SYNC);
}
[shader("node")] [NodeLaunch("broadcasting")] [NodeDispatchGrid(1, 1, 1)] [numthreads(4, 1, 1)]
void waits_for_texels()
{
    BarrierSemanticFlags waits = (BarrierSemanticFlags)texels[1];
    Barrier(BarrierMemoryTypeFlags.UAV_MEMORY, waits);
}
