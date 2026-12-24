// targets: spirv metal wgsl glsl
import experimental.workgraph;
struct R { uint a; };
RWStructuredBuffer<uint> o;

[shader("node")] [NodeLaunch("thread")]
void reads(ThreadNodeInputRecord<R> i) { o[0] = i.Get().a; }
[shader("compute")] [numthreads(1, 1, 1)]
void orders() { Barrier(BarrierMemoryTypeFlags.UAV_MEMORY, BarrierSemanticFlags.DEVICE_SCOPE); }
