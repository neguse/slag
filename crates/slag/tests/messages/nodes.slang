// targets: hlsl
import experimental.workgraph;
struct R { uint a; };

[shader("node")] void no_launch() {}
[shader("node")] [NodeLaunch("pipeline")] [numthreads(1, 1, 1)] void other_launch() {}
[shader("node")] [NodeLaunch("thread")] [numthreads(1, 1, 1)] void own_group(ThreadNodeInputRecord<R> i) {}
[shader("node")] [NodeLaunch("coalescing")] void no_group(GroupNodeInputRecords<R> i) {}
[shader("node")] [NodeLaunch("coalescing")] [NodeDispatchGrid(1, 1, 1)] [numthreads(1, 1, 1)] void own_grid() {}
[shader("node")] [NodeLaunch("thread")] void one_node([AllowSparseNodes] NodeOutput<R> o) {}
[shader("node")] [NodeLaunch("thread")] [NodeLaunch("thread")] void twice() {}
[shader("node")] [NodeLaunch("broadcasting")] [NodeDispatchGrid(1, 1, 1)] [NodeMaxDispatchGrid(1, 1, 1)] [numthreads(1, 1, 1)] void grids() {}
[shader("node")] [NodeLaunch("thread", 2)] void too_many() {}
[shader("node")] [NodeLaunch("thread")] void names([NodeID(3)] NodeOutput<R> a, [NodeID("b", "c")] NodeOutput<R> b) {}
[shader("node")] [NodeLaunch("thread")] void generic<int N>([MaxRecords(N)] NodeOutput<R> o) {}
[NodeLaunch("thread")] struct Q { [NodeID("x")] int q; };
