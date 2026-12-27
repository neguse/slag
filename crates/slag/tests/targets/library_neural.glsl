#version 450
#extension GL_EXT_nonuniform_qualifier : require
#extension GL_EXT_shader_atomic_float : require

layout(std430, binding = 2, set = 1) buffer StructuredBuffer_float_t_0
{
    float _data[];
} _slang_resource_heap_0[];

struct GlobalParams_0
{
    uvec2 numbers_0;
};

layout(binding = 0)
layout(std140) uniform block_GlobalParams_0
{
    uvec2 numbers_0;
} globalParams_0;

struct BindlessAddress_0
{
    uvec2 handle_1;
    uint baseIndex_0;
};

struct InlineVector_0
{
    float data_0[2];
};

struct InlineVector_1
{
    float data_1[1];
};

struct List_0
{
    float data_2[1];
};

BindlessAddress_0 BindlessAddress_x24init_0(uvec2 handle_0)
{
    return BindlessAddress_0(handle_0, 0U);
}

InlineVector_0 InlineVector_x24init_0(float value_0)
{
    return InlineVector_0(float[2](value_0, value_0));
}

BindlessAddress_0 BindlessAddress_getOffset_0(BindlessAddress_0 this_0, int elements_0)
{
    return BindlessAddress_0(BindlessAddress_x24init_0(this_0.handle_1).handle_1, this_0.baseIndex_0 + uint(elements_0));
}

InlineVector_1 InlineVector_x24init_1()
{
    List_0 _S1;
    int _S2 = 0;
    for(;;)
    {
        if(!(_S2 < 1))
        {
            break;
        }
        _S1.data_2[_S2] = 0.0;
        _S2 = _S2 + 1;
    }
    return InlineVector_1(_S1.data_2);
}

float BindlessAddress_operatorx5Bx5D_get_0(BindlessAddress_0 this_1, uint index_0)
{
    return _slang_resource_heap_0[this_1.handle_1.x]._data[this_1.baseIndex_0 + index_0];
}

InlineVector_1 InlineVector_linearTransform_0(InlineVector_0 this_2, BindlessAddress_0 weightAddress_0)
{
    InlineVector_1 output_0 = InlineVector_x24init_1();
    int row_0 = 0;
    for(;;)
    {
        if(!(row_0 < 1))
        {
            break;
        }
        BindlessAddress_0 weights_0 = BindlessAddress_getOffset_0(weightAddress_0, row_0 * 2);
        output_0.data_1[row_0] = 0.0 + this_2.data_0[0] * BindlessAddress_operatorx5Bx5D_get_0(weights_0, 0U) + this_2.data_0[1] * BindlessAddress_operatorx5Bx5D_get_0(weights_0, 1U);
        row_0 = row_0 + 1;
    }
    return output_0;
}

InlineVector_1 InlineVector_linearTransform_1(InlineVector_0 this_3, BindlessAddress_0 weightAddress_1, BindlessAddress_0 biasAddress_0)
{
    return InlineVector_1(float[1](InlineVector_linearTransform_0(this_3, weightAddress_1).data_1[0] + BindlessAddress_operatorx5Bx5D_get_0(biasAddress_0, 0U)));
}

layout(local_size_x = 1, local_size_y = 1, local_size_z = 1) in;
void main()
{
    uint id_0 = gl_GlobalInvocationID.x;
    BindlessAddress_0 address_0 = BindlessAddress_x24init_0(globalParams_0.numbers_0);
    atomicAdd(_slang_resource_heap_0[address_0.handle_1.x]._data[address_0.baseIndex_0 + id_0], InlineVector_linearTransform_1(InlineVector_x24init_0(float(id_0)), address_0, BindlessAddress_getOffset_0(address_0, 2)).data_1[0]);
}
