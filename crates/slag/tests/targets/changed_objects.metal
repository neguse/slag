#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct Down_0
{
    int n_0;
    int steps_0;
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
    int n_1;
};

ICounter_0 make_ICounter_0(Down_0 _S1)
{
    return ICounter_0{ uint2(0U), uint2(0U), ICounter_bits_0{ as_type<uint>(_S1.n_0), as_type<uint>(_S1.steps_0), 0U, 0U } };
}

ICounter_0 make_ICounter_1(Up_0 _S2)
{
    return ICounter_0{ uint2(0U), uint2(1U, 0U), ICounter_bits_0{ as_type<uint>(_S2.n_1), 0U, 0U, 0U } };
}

ICounter_0 counter_0(uint i_0)
{
    if(i_0 == 0U)
    {
        return make_ICounter_1(Up_0{ int(1) });
    }
    return make_ICounter_0(Down_0{ int(2), int(0) });
}

void Up_add_0(Up_0 thread* this_0, int k_0)
{
    this_0->n_1 = int(uint(this_0->n_1) + uint(k_0));
}

void Down_add_0(Down_0 thread* this_1, int k_1)
{
    this_1->n_0 = int(uint(this_1->n_0) - uint(k_1));
    this_1->steps_0 = int(uint(this_1->steps_0) + 1U);
}

void ICounter_addx24defaultImpl_0(uint _S3, ICounter_0 thread* _S4, int _S5)
{
    switch(_S3)
    {
    case 0U:
        {
            ICounter_0 _S6 = *_S4;
            Down_0 _S7 = Down_0{ as_type<int>(_S6.bits_0.word0_0), as_type<int>(_S6.bits_0.word1_0) };
            Down_add_0(&_S7, _S5);
            Down_0 _S8 = _S7;
            _S4->bits_0 = ICounter_bits_0{ as_type<uint>(_S8.n_0), as_type<uint>(_S8.steps_0), 0U, 0U };
            break;
        }
    case 1U:
        {
            Up_0 _S9 = Up_0{ as_type<int>(_S4->bits_0.word0_0) };
            Up_add_0(&_S9, _S5);
            _S4->bits_0 = ICounter_bits_0{ as_type<uint>(_S9.n_1), 0U, 0U, 0U };
            break;
        }
    default:
        {
            break;
        }
    }
}

int Up_get_0(Up_0 this_2)
{
    return this_2.n_1;
}

int Down_get_0(Down_0 this_3)
{
    return int(uint(this_3.n_0) * uint(this_3.steps_0));
}

int ICounter_getx24defaultImpl_0(uint _S10, ICounter_0 _S11)
{
    int _S12;
    switch(_S10)
    {
    case 0U:
        {
            _S12 = Down_get_0(Down_0{ as_type<int>(_S11.bits_0.word0_0), as_type<int>(_S11.bits_0.word1_0) });
            break;
        }
    case 1U:
        {
            _S12 = Up_get_0(Up_0{ as_type<int>(_S11.bits_0.word0_0) });
            break;
        }
    default:
        {
            _S12 = int(0);
            break;
        }
    }
    return _S12;
}

[[kernel]] void main_0(uint i_1 [[thread_index_in_threadgroup]], int device* result_0 [[buffer(0)]])
{
    ICounter_0 c_0 = counter_0(i_1);
    ICounter_0 _S14 = c_0;
    ICounter_addx24defaultImpl_0(c_0.type_0.x, &_S14, int(i_1));
    ICounter_0 c_1 = _S14;
    result_0[i_1] = ICounter_getx24defaultImpl_0(c_1.type_0.x, c_1);
}
