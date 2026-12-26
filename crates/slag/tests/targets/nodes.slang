// targets: hlsl-6.8 dxil-6.8
// Nodes of a work graph in every launch mode, and what they receive, send and wait for.

import experimental.workgraph;

struct Tile { uint2 at; bool isLit; float3x2 turn; }
struct Work { uint3 grid : SV_DispatchGrid; Tile tiles[2]; int hits; uint16_t small; }
struct Pair<T : IFloat> { T first; T second; T sum() { return first + second; } }

RWStructuredBuffer<uint> counts;
RWByteAddressBuffer bytes;
groupshared uint shared[4];

void send(NodeOutput<Tile> to, uint2 at, bool isWanted)
{
    let r = to.GetThreadNodeOutputRecords(isWanted ? 1 : 0);
    if (isWanted)
    {
        r.Get().at = at;
        r.Get().isLit = at.x > 3;
        r.Get().turn = float3x2(1, 2, 3, 4, 5, 6);
    }
    r.OutputComplete();
}

// The size of the grid comes with each record.
[shader("node")]
[NodeLaunch("broadcasting")]
[NodeIsProgramEntry]
[NodeID("start", 2)]
[NodeMaxDispatchGrid(16, 8, 1)]
[WaveSize(16)]
[numthreads(4, 2, 1)]
void spread(
    DispatchNodeInputRecord<Work> input,
    [MaxRecords(8)] NodeOutput<Tile> tiles,
    [NodeID("sum", 1)] [MaxRecords(1)] NodeOutput<Pair<float>> sums,
    uint3 thread : SV_DispatchThreadID,
    uint3 group : SV_GroupID,
    uint index : SV_GroupIndex)
{
    let work = input.Get();
    let tile = work.tiles[index & 1];
    send(tiles, tile.at + thread.xy, tile.isLit);
    shared[index & 3] = work.hits + work.small;
    Barrier(BarrierMemoryTypeFlags.GROUP_SHARED_MEMORY, BarrierSemanticFlags.GROUP_SYNC | BarrierSemanticFlags.GROUP_SCOPE);
    let all = sums.GetGroupNodeOutputRecords(1);
    if (index == 0)
    {
        all[0].first = shared[1] + tile.turn[1].y;
        all[0].second = group.x;
    }
    all.OutputComplete();
}

// Several records come together to a group.
[shader("node")]
[NodeLaunch("coalescing")]
[NodeID("sum", 1)]
[numthreads(8, 1, 1)]
void gather(
    [MaxRecords(16)] GroupNodeInputRecords<Pair<float>> input,
    [MaxRecords(4)] [NodeArraySize(6)] [AllowSparseNodes] NodeOutputArray<Tile> next,
    [MaxRecords(4)] [NodeArraySize(3)] EmptyNodeOutputArray ticks,
    uint index : SV_GroupThreadID)
{
    float sum = 0;
    for (uint i = index; i < input.Count(); i += 8)
        sum += input[i].sum() * input.Get(i).first;
    let node = next[NonUniformResourceIndex(uint(sum) % 6)];
    if (node.IsValid()) send(node, uint2(index), sum > 4);
    ticks[1].GroupIncrementOutputCount(2);
    ticks[index % 3].ThreadIncrementOutputCount(1);
    InterlockedAdd(counts[0], uint(sum));
    Barrier(BarrierMemoryTypeFlags.UAV_MEMORY | BarrierMemoryTypeFlags.NODE_OUTPUT_MEMORY, BarrierSemanticFlags.DEVICE_SCOPE);
    Barrier(BarrierMemoryTypeFlags.ALL_MEMORY, BarrierSemanticFlags.REORDER);
}

// Each record starts a thread of its own.
[shader("node")]
[NodeLaunch("thread")]
void tiles(ThreadNodeInputRecord<Tile> input, [MaxRecords(1)] EmptyNodeOutput done)
{
    let at = input.Get().at;
    bytes.Store(at.x * 4, at.y);
    done.ThreadIncrementOutputCount(input.Get().isLit ? 1 : 0);
}

// Only the number of these records is known.
[shader("node")]
[NodeLaunch("coalescing")]
[numthreads(1, 1, 1)]
void ticks([MaxRecords(32)] EmptyNodeInput input)
{
    counts[1] += input.Count();
}
