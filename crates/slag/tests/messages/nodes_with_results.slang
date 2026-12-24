// targets: hlsl-6.8
import experimental.workgraph;

[shader("node")] [NodeLaunch("thread")] uint gives() : SV_Target { return 1; }
