#version 450
#extension GL_KHR_memory_scope_semantics : require

shared int own_0[2];

layout(std430, binding = 1) buffer StructuredBuffer_int_t_0
{
    int _data[];
} totals_0;

struct GlobalParams_0
{
    int kind_0;
};

layout(binding = 0)
layout(std140) uniform block_GlobalParams_0
{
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

layout(local_size_x = 8, local_size_y = 1, local_size_z = 1) in;
void main()
{
    bool _S3 = gl_LocalInvocationIndex == 0U;
    if(_S3)
    {
        own_0[1] = 6;
    }
    controlBarrier(gl_ScopeWorkgroup, gl_ScopeWorkgroup, gl_StorageSemanticsShared, gl_SemanticsAcquireRelease);
    ICounter_0 chosen_0 = counter_0(globalParams_0.kind_0);
    switch(chosen_0.type_0.x)
    {
    case 0U:
        {
            atomicAdd(own_0[1], int(-uint(int(chosen_0.bits_0.word0_0))));
            break;
        }
    case 1U:
        {
            atomicAdd(own_0[1], int(chosen_0.bits_0.word0_0));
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
            atomicAdd(totals_0._data[2], int(-uint(int(chosen_0.bits_0.word0_0))));
            break;
        }
    case 1U:
        {
            atomicAdd(totals_0._data[2], int(chosen_0.bits_0.word0_0));
            break;
        }
    default:
        {
            break;
        }
    }
    controlBarrier(gl_ScopeWorkgroup, gl_ScopeWorkgroup, gl_StorageSemanticsShared, gl_SemanticsAcquireRelease);
    if(_S3)
    {
        totals_0._data[0] = own_0[1];
    }
}
