// targets: hlsl-6.8
import experimental.workgraph;
struct R { uint a; };

[shader("node")] [NodeLaunch("thread")]
void counted<int N>([MaxRecords(N)] NodeOutput<R> o) {}
