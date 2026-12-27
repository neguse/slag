groupshared uint shared_0[4L];

RWStructuredBuffer<uint> counts_0 : register(u0);

RWByteAddressBuffer bytes_0 : register(u1);

struct Pair_0
{
    float first_0;
    float second_0;
};

struct Tile_0
{
    uint2 at_0;
    bool isLit_0;
    row_major float3x2 turn_0;
};

struct Work_0
{
    uint3 grid_0 : SV_DispatchGrid;
    Tile_0 tiles_0[2L];
    int hits_0;
    uint16_t small_0;
};

float Pair_sum_0(Pair_0 this_0)
{
    return this_0.first_0 + this_0.second_0;
}

[shader("node")][NodeLaunch("broadcasting")]
[NodeMaxDispatchGrid(16, 8, 1)]
[NodeID("start", 2)]
[NodeIsProgramEntry]
[WaveSize(16)]
[numthreads(4, 2, 1)]
void spread(DispatchNodeInputRecord<Work_0> input_0, [NodeID("tiles", 0)] [MaxRecords(8)] NodeOutput<Tile_0> tiles_1, [NodeID("sum", 1)] [MaxRecords(1)] NodeOutput<Pair_0> sums_0, uint3 thread_0 : SV_DispatchThreadID, uint3 group_0 : SV_GroupID, uint index_0 : SV_GroupIndex)
{
    int _S1 = input_0.Get().hits_0;
    uint16_t _S2 = input_0.Get().small_0;
    uint _S3 = index_0 & 1U;
    bool isWanted_0 = input_0.Get().tiles_0[_S3].isLit_0;
    float3x2 _S4 = input_0.Get().tiles_0[_S3].turn_0;
    uint2 at_1 = input_0.Get().tiles_0[_S3].at_0 + thread_0.xy;
    ThreadNodeOutputRecords<Tile_0> r_0 = tiles_1.GetThreadNodeOutputRecords(uint(isWanted_0 ? 1L : int(0)));
    if(isWanted_0)
    {
        r_0.Get(0U).at_0 = at_1;
        r_0.Get(0U).isLit_0 = at_1.x > 3U;
        r_0.Get(0U).turn_0 = float3x2(float2(1.0f, 2.0f), float2(3.0f, 4.0f), float2(5.0f, 6.0f));
    }
    r_0.OutputComplete();
    shared_0[index_0 & 3U] = uint(_S1) + uint(_S2);
    Barrier((GROUP_SHARED_MEMORY), (GROUP_SYNC | GROUP_SCOPE));
    GroupNodeOutputRecords<Pair_0> all_0 = sums_0.GetGroupNodeOutputRecords(1U);
    if(index_0 == 0U)
    {
        all_0.Get(0U).first_0 = float(shared_0[1L]) + _S4[1L].y;
        all_0.Get(0U).second_0 = float(group_0.x);
    }
    all_0.OutputComplete();
}

[shader("node")][NodeLaunch("coalescing")]
[NodeID("sum", 1)]
[numthreads(8, 1, 1)]
void gather([MaxRecords(16)] GroupNodeInputRecords<Pair_0> input_1, [NodeID("next", 0)] [MaxRecords(4)] [NodeArraySize(6)] [AllowSparseNodes] NodeOutputArray<Tile_0> next_0, [NodeID("ticks", 0)] [MaxRecords(4)] [NodeArraySize(3)] EmptyNodeOutputArray ticks_0, uint3 index_1 : SV_GroupThreadID)
{
    uint index_2 = index_1.x;
    float sum_0 = 0.0f;
    uint i_0 = index_2;
    for(;;)
    {
        if(!(i_0 < input_1.Count()))
        {
            break;
        }
        sum_0 = sum_0 + Pair_sum_0(input_1.Get(i_0)) * input_1.Get(i_0).first_0;
        i_0 = i_0 + 8U;
    }
    uint _S5 = uint(sum_0);
    NodeOutput<Tile_0> node_0 = next_0[NonUniformResourceIndex(_S5 % 6U)];
    if(node_0.IsValid())
    {
        uint2 at_2 = (uint2)index_2;
        bool isWanted_1 = sum_0 > 4.0f;
        ThreadNodeOutputRecords<Tile_0> r_1 = node_0.GetThreadNodeOutputRecords(uint(isWanted_1 ? 1L : int(0)));
        if(isWanted_1)
        {
            r_1.Get(0U).at_0 = at_2;
            r_1.Get(0U).isLit_0 = index_2 > 3U;
            r_1.Get(0U).turn_0 = float3x2(float2(1.0f, 2.0f), float2(3.0f, 4.0f), float2(5.0f, 6.0f));
        }
        r_1.OutputComplete();
    }
    ticks_0[1U].GroupIncrementOutputCount(2U);
    ticks_0[index_2 % 3U].ThreadIncrementOutputCount(1U);
    InterlockedAdd(counts_0[int(0)], _S5);
    Barrier((UAV_MEMORY | NODE_OUTPUT_MEMORY), (DEVICE_SCOPE));
    Barrier((ALL_MEMORY), (0U));
}

[shader("node")][NodeLaunch("thread")]
void tiles(ThreadNodeInputRecord<Tile_0> input_2, [NodeID("done", 0)] [MaxRecords(1)] EmptyNodeOutput done_0)
{
    uint2 at_3 = input_2.Get().at_0;
    bytes_0.Store(at_3.x * 4U, at_3.y);
    done_0.ThreadIncrementOutputCount(uint(input_2.Get().isLit_0 ? 1L : int(0)));
}

[shader("node")][NodeLaunch("coalescing")]
[numthreads(1, 1, 1)]
void ticks([MaxRecords(32)] EmptyNodeInput input_3)
{
    counts_0[1L] = counts_0[1L] + input_3.Count();
}
