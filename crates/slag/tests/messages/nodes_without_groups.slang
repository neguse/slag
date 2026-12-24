// targets: hlsl-6.8
import experimental.workgraph;
struct R { uint a; };
RWStructuredBuffer<uint> o;
groupshared uint shared;

[shader("node")] [NodeLaunch("thread")]
void uses_shared_memory(ThreadNodeInputRecord<R> i) { shared = i.Get().a; o[0] = shared; }
[shader("node")] [NodeLaunch("thread")]
void waits() { o[0] = 1; GroupMemoryBarrierWithGroupSync(); }
[shader("node")] [NodeLaunch("thread")]
void waits_for_all() { Barrier(BarrierMemoryTypeFlags.ALL_MEMORY, BarrierSemanticFlags.GROUP_SYNC); }
[shader("node")] [NodeLaunch("coalescing")] [numthreads(1, 1, 1)]
void device_scope() { Barrier(BarrierMemoryTypeFlags.GROUP_SHARED_MEMORY, BarrierSemanticFlags.DEVICE_SCOPE); }
[shader("compute")] [numthreads(1, 1, 1)]
void records() { Barrier(BarrierMemoryTypeFlags.NODE_INPUT_MEMORY, BarrierSemanticFlags.DEVICE_SCOPE); }
[shader("fragment")]
void group() { Barrier(BarrierMemoryTypeFlags.UAV_MEMORY, BarrierSemanticFlags.GROUP_SCOPE); }
