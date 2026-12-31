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
    int device* counts_0;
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

void Up_count_0(Up_0 this_0, int device* to_0)
{
    *to_0 = int(uint(*to_0) + uint(this_0.step_1));
}

void Down_count_0(Down_0 this_1, int device* to_1)
{
    *to_1 = int(uint(*to_1) - uint(this_1.step_0));
}

void ICounter_countx24defaultImpl_0(uint _S3, ICounter_0 _S4, int device* _S5)
{
    switch(_S3)
    {
    case 0U:
        {
            Down_count_0(Down_0{ as_type<int>(_S4.bits_0.word0_0) }, _S5);
            break;
        }
    case 1U:
        {
            Up_count_0(Up_0{ as_type<int>(_S4.bits_0.word0_0) }, _S5);
            break;
        }
    default:
        {
            break;
        }
    }
}

[[kernel]] void compute_main(uint index_0 [[thread_index_in_threadgroup]], GlobalParams_0 constant* globalParams_0 [[buffer(0)]])
{
    ICounter_0 _S7 = counter_0(globalParams_0->kind_1);
    ICounter_countx24defaultImpl_0(_S7.type_0.x, _S7, (globalParams_0->counts_0 + index_0));
}
