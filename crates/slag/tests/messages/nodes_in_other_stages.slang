// targets: hlsl-6.8
import experimental.workgraph;
struct R { uint a; };
RWStructuredBuffer<uint> o;
struct H { NodeOutput<R> n; };

[shader("compute")] [numthreads(1, 1, 1)] void a(NodeOutput<R> x) { o[0] = x.IsValid(); }
[shader("fragment")] void b(ThreadNodeInputRecord<R> x) { o[0] = x.Get().a; }
[shader("node")] [NodeLaunch("thread")] void c(H h) { o[0] = h.n.IsValid(); }
[shader("node")] [NodeLaunch("thread")] void d(NodeOutput<R> x[2]) { o[0] = x[1].IsValid(); }
