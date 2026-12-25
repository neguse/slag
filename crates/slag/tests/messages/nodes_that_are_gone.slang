// targets: hlsl-6.10 dxil-6.10
import experimental.workgraph;
RWStructuredBuffer<uint> o;

[shader("node")] [NodeLaunch("thread")]
void later() { o[0] = 1; }
