var<workgroup> own_0 : array<atomic<i32>, i32(2)>;

@binding(1) @group(0) var<storage, read_write> totals_0 : array<atomic<i32>>;

struct GlobalParams_std140_0
{
    kind_0 : i32,
};

@binding(0) @group(0) var<uniform> globalParams_0 : GlobalParams_std140_0;

struct Down_0
{
    step_0 : i32,
};

struct ICounter_bits_0
{
    word0_0 : u32,
    word1_0 : u32,
    word2_0 : u32,
    word3_0 : u32,
};

struct ICounter_0
{
    rtti_0 : vec2<u32>,
    type_0 : vec2<u32>,
    bits_0 : ICounter_bits_0,
};

struct Up_0
{
    step_1 : i32,
};

fn make_ICounter_0(_S1 : Down_0) -> ICounter_0
{
    return ICounter_0(vec2<u32>(u32(0)), vec2<u32>(u32(0)), ICounter_bits_0(bitcast<u32>(_S1.step_0), u32(0), u32(0), u32(0)));
}

fn make_ICounter_1(_S2 : Up_0) -> ICounter_0
{
    return ICounter_0(vec2<u32>(u32(0)), vec2<u32>(u32(1), u32(0)), ICounter_bits_0(bitcast<u32>(_S2.step_1), u32(0), u32(0), u32(0)));
}

fn counter_0(kind_1 : i32) -> ICounter_0
{
    if(kind_1 == i32(0))
    {
        return make_ICounter_1(Up_0(i32(3)));
    }
    return make_ICounter_0(Down_0(i32(2)));
}

@compute
@workgroup_size(8, 1, 1)
fn compute_main(@builtin(local_invocation_index) index_0 : u32)
{
    var _S4 : bool = index_0 == u32(0);
    if(_S4)
    {
        atomicStore(&own_0[i32(1)], i32(6));
    }
    workgroupBarrier();
    var chosen_0 : ICounter_0 = counter_0(globalParams_0.kind_0);
    switch(chosen_0.type_0.x)
    {
    case u32(0) :
        {
            atomicAdd(&own_0[i32(1)], -bitcast<i32>(chosen_0.bits_0.word0_0));
        }
    case u32(1) :
        {
            atomicAdd(&own_0[i32(1)], bitcast<i32>(chosen_0.bits_0.word0_0));
        }
    default :
        {
        }
    }
    switch(chosen_0.type_0.x)
    {
    case u32(0) :
        {
            atomicAdd(&totals_0[i32(2)], -bitcast<i32>(chosen_0.bits_0.word0_0));
        }
    case u32(1) :
        {
            atomicAdd(&totals_0[i32(2)], bitcast<i32>(chosen_0.bits_0.word0_0));
        }
    default :
        {
        }
    }
    workgroupBarrier();
    if(_S4)
    {
        atomicStore(&totals_0[i32(0)], atomicLoad(&own_0[i32(1)]));
    }
}
