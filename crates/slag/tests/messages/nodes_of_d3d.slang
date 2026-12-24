// targets: hlsl-6.8
import experimental.workgraph;
struct R { uint a; };
struct Q { RWBuffer<uint> b; };
struct Nothing {};
struct Wide { uint4 grid : SV_DispatchGrid; };
struct Twice { uint3 grid : SV_DispatchGrid; uint other : SV_DispatchGrid; };

[shader("node")] [NodeLaunch("broadcasting")] [numthreads(1, 1, 1)] void no_grid(DispatchNodeInputRecord<R> i) {}
[shader("node")] [NodeLaunch("broadcasting")] [NodeDispatchGrid(0, -1, 1)] [numthreads(1, 1, 1)] void bad_grid(DispatchNodeInputRecord<R> i) {}
[shader("node")] [NodeLaunch("broadcasting")] [NodeMaxDispatchGrid(4, 1, 1)] [numthreads(1, 1, 1)] void grid_of_nobody(DispatchNodeInputRecord<R> i) {}
[shader("node")] [NodeLaunch("thread")] void other_input(DispatchNodeInputRecord<R> i) {}
[shader("node")] [NodeLaunch("thread")] void two_inputs(ThreadNodeInputRecord<R> i, ThreadNodeInputRecord<R> k) {}
[shader("node")] [NodeLaunch("thread")] void own_records(ThreadNodeOutputRecords<R> o) {}
[shader("node")] [NodeLaunch("thread")] void written(out NodeOutput<R> o) {}
[shader("node")] [NodeLaunch("thread")] void not_a_struct(NodeOutput<uint> o) {}
[shader("node")] [NodeLaunch("thread")] void with_buffer(NodeOutput<Q> o) {}
[shader("node")] [NodeLaunch("thread")] void nothing(NodeOutput<Nothing> o) {}
[shader("node")] [NodeLaunch("thread")] void wide(NodeOutput<Wide> o) {}
[shader("node")] [NodeLaunch("thread")] void two_grids(NodeOutput<Twice> o) {}
[shader("node")] [NodeLaunch("thread")] void words([MaxRecords(2)] [NodeID("x")] ThreadNodeInputRecord<R> i, [NodeArraySize(2)] NodeOutput<R> o) {}
[shader("node")] [NodeLaunch("coalescing")] [numthreads(1, 1, 1)] void no_dispatch(uint3 i : SV_DispatchThreadID) {}
[shader("node")] [NodeLaunch("thread")] void no_group(uint i : SV_GroupIndex) {}
