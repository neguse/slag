#version 450
#extension GL_EXT_buffer_reference : require
#extension GL_EXT_buffer_reference2 : require

layout(buffer_reference, std430, buffer_reference_align = 4) buffer BufferPointer_int_0
{
    int _data;
};

struct GlobalParams_0
{
    BufferPointer_int_0 counts_0;
    int kind_0;
};

layout(binding = 0)
layout(std140) uniform block_GlobalParams_0
{
    BufferPointer_int_0 counts_0;
    int kind_0;
} globalParams_0;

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
    uvec2 rtti_0;
    uvec2 type_0;
    ICounter_bits_0 bits_0;
};

struct Up_0
{
    int step_1;
};

ICounter_0 make_ICounter_0(Down_0 _S1)
{
    return ICounter_0(uvec2(0U), uvec2(0U), ICounter_bits_0(uint(_S1.step_0), 0U, 0U, 0U));
}

ICounter_0 make_ICounter_1(Up_0 _S2)
{
    return ICounter_0(uvec2(0U), uvec2(1U, 0U), ICounter_bits_0(uint(_S2.step_1), 0U, 0U, 0U));
}

ICounter_0 counter_0(int kind_1)
{
    if(kind_1 == 0)
    {
        return make_ICounter_1(Up_0(3));
    }
    return make_ICounter_0(Down_0(2));
}

void Up_count_0(Up_0 this_0, BufferPointer_int_0 to_0)
{
    to_0._data = int(uint(to_0._data) + uint(this_0.step_1));
}

void Down_count_0(Down_0 this_1, BufferPointer_int_0 to_1)
{
    to_1._data = int(uint(to_1._data) - uint(this_1.step_0));
}

void ICounter_countx24defaultImpl_0(uint _S3, ICounter_0 _S4, BufferPointer_int_0 _S5)
{
    switch(_S3)
    {
    case 0U:
        {
            Down_count_0(Down_0(int(_S4.bits_0.word0_0)), _S5);
            break;
        }
    case 1U:
        {
            Up_count_0(Up_0(int(_S4.bits_0.word0_0)), _S5);
            break;
        }
    default:
        {
            break;
        }
    }
}

layout(local_size_x = 8, local_size_y = 1, local_size_z = 1) in;
void main()
{
    ICounter_0 _S6 = counter_0(globalParams_0.kind_0);
    ICounter_countx24defaultImpl_0(_S6.type_0.x, _S6, (globalParams_0.counts_0 + gl_LocalInvocationIndex));
}
