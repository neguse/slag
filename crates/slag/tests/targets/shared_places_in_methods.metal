#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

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

struct GlobalParams_0
{
    int kind_1;
};

ICounter_0 make_ICounter_0(Down_0 _S1)
{
    return ICounter_0{ uint2(0U), uint2(0U), ICounter_bits_0{ as_type<uint>(_S1.step_0), 0U, 0U, 0U } };
}

ICounter_0 make_ICounter_1(Up_0 _S2)
{
    return ICounter_0{ uint2(0U), uint2(1U, 0U), ICounter_bits_0{ as_type<uint>(_S2.step_1), 0U, 0U, 0U } };
}

ICounter_0 counter_0(int kind_0)
{
    if(kind_0 == int(0))
    {
        return make_ICounter_1(Up_0{ int(3) });
    }
    return make_ICounter_0(Down_0{ int(2) });
}

[[kernel]] void compute_main(uint index_0 [[thread_index_in_threadgroup]], int device* totals_0 [[buffer(1)]], GlobalParams_0 constant* globalParams_0 [[buffer(0)]])
{
    threadgroup array<int, int(2)> own_0;
    bool _S4 = index_0 == 0U;
    if(_S4)
    {
        own_0[int(1)] = int(6);
    }
    threadgroup_barrier(mem_flags::mem_threadgroup);
    ICounter_0 chosen_0 = counter_0(globalParams_0->kind_1);
    switch(chosen_0.type_0.x)
    {
    case 0U:
        {
            atomic_fetch_add_explicit((atomic_int threadgroup*)&own_0[int(1)], int(-uint(as_type<int>(chosen_0.bits_0.word0_0))), memory_order_relaxed);
            break;
        }
    case 1U:
        {
            atomic_fetch_add_explicit((atomic_int threadgroup*)&own_0[int(1)], as_type<int>(chosen_0.bits_0.word0_0), memory_order_relaxed);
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
            atomic_fetch_add_explicit((atomic_int device*)&totals_0[int(2)], int(-uint(as_type<int>(chosen_0.bits_0.word0_0))), memory_order_relaxed);
            break;
        }
    case 1U:
        {
            atomic_fetch_add_explicit((atomic_int device*)&totals_0[int(2)], as_type<int>(chosen_0.bits_0.word0_0), memory_order_relaxed);
            break;
        }
    default:
        {
            break;
        }
    }
    threadgroup_barrier(mem_flags::mem_threadgroup);
    if(_S4)
    {
        totals_0[int(0)] = own_0[int(1)];
    }
}
