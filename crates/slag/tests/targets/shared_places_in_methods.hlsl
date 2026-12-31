groupshared int own_0[2L];

RWStructuredBuffer<int> totals_0 : register(u0);

struct GlobalParams_0
{
    int kind_0;
};

cbuffer globalParams_0 : register(b0)
{
    GlobalParams_0 globalParams_0;
}

struct Down_0
{
    int step_0;
};

struct ICounter_bits_0
{
    uint word0_0;
    uint word1_0;
    uint word2_0;
    uint word3_0;
};

struct ICounter_0
{
    uint2 rtti_0;
    uint2 type_0;
    ICounter_bits_0 bits_0;
};

struct Up_0
{
    int step_1;
};

static const Up_0 _S5 = { 3L };

static const Down_0 _S6 = { 2L };

ICounter_0 make_ICounter_0(Down_0 _S1)
{
    ICounter_0 _S2 = { (uint2)0U, (uint2)0U, { uint(_S1.step_0), 0U, 0U, 0U } };
    return _S2;
}

ICounter_0 make_ICounter_1(Up_0 _S3)
{
    ICounter_0 _S4 = { (uint2)0U, uint2(1U, 0U), { uint(_S3.step_1), 0U, 0U, 0U } };
    return _S4;
}

ICounter_0 counter_0(int kind_1)
{
    if(kind_1 == int(0))
    {
        return make_ICounter_1(_S5);
    }
    return make_ICounter_0(_S6);
}

[shader("compute")]
[numthreads(8, 1, 1)]
void compute_main(uint index_0 : SV_GroupIndex)
{
    bool _S7 = index_0 == 0U;
    if(_S7)
    {
        own_0[1L] = 6L;
    }
    GroupMemoryBarrierWithGroupSync();
    ICounter_0 chosen_0 = counter_0(globalParams_0.kind_0);
    switch(chosen_0.type_0.x)
    {
    case 0U:
        {
            InterlockedAdd(own_0[1L], int(-uint(int(chosen_0.bits_0.word0_0))));
            break;
        }
    case 1U:
        {
            InterlockedAdd(own_0[1L], int(chosen_0.bits_0.word0_0));
            break;
        }
    default:
        {
            break;
        }
    }
    switch(chosen_0.type_0.x)
    {
    case 0U:
        {
            InterlockedAdd(totals_0[2L], int(-uint(int(chosen_0.bits_0.word0_0))));
            break;
        }
    case 1U:
        {
            InterlockedAdd(totals_0[2L], int(chosen_0.bits_0.word0_0));
            break;
        }
    default:
        {
            break;
        }
    }
    GroupMemoryBarrierWithGroupSync();
    if(_S7)
    {
        totals_0[int(0)] = own_0[1L];
    }
}
