// targets: spirv metal wgsl glsl
import experimental.workgraph;
RWStructuredBuffer<uint> o;

[shader("node")] [NodeLaunch("thread")]
void only_the_stage() { o[0] = 1; }
