#version 450
#extension GL_EXT_nonuniform_qualifier : require
#extension GL_EXT_shader_atomic_float : require

layout(std430, binding = 2, set = 1) buffer StructuredBuffer_float_0
{
    float _data[];
} _slang_resource_heap_0[];

struct GlobalParams_0
{
    uvec2 numbers_0;
};

layout(std140, binding = 0) uniform block_GlobalParams_0
{
    uvec2 numbers_0;
} globalParams_0;

struct BindlessAddressx3Cfloatx3E_0
{
    uvec2 handle_1;
    uint baseIndex_0;
};

struct InlineVectorx3Cfloatx2Cx202x3E_0
{
    float data_0[2];
};

struct InlineVectorx3Cfloatx2Cx201x3E_0
{
    float data_1[1];
};

BindlessAddressx3Cfloatx3E_0 x24init_0(uvec2 handle_0)
{
    return BindlessAddressx3Cfloatx3E_0(handle_0, 0U);
}

InlineVectorx3Cfloatx2Cx202x3E_0 x24init_1(float value_0)
{
    return InlineVectorx3Cfloatx2Cx202x3E_0(float[2](value_0, value_0));
}

BindlessAddressx3Cfloatx3E_0 getOffset_0(BindlessAddressx3Cfloatx3E_0 this_0, int elements_0)
{
    return BindlessAddressx3Cfloatx3E_0(x24init_0(this_0.handle_1).handle_1, this_0.baseIndex_0 + uint(elements_0));
}

InlineVectorx3Cfloatx2Cx201x3E_0 x24init_2()
{
    float _S1[1];
    int _S2 = 0;
    for(;;)
    {
        if(!(_S2 < 1))
        {
            break;
        }
        _S1[_S2] = 0.0;
        _S2 = _S2 + 1;
    }
    return InlineVectorx3Cfloatx2Cx201x3E_0(_S1);
}

float get_0(BindlessAddressx3Cfloatx3E_0 this_1, uint index_0)
{
    return _slang_resource_heap_0[this_1.handle_1.x]._data[this_1.baseIndex_0 + index_0];
}

InlineVectorx3Cfloatx2Cx201x3E_0 linearTransform_0(InlineVectorx3Cfloatx2Cx202x3E_0 this_2, BindlessAddressx3Cfloatx3E_0 weightAddress_0)
{
    InlineVectorx3Cfloatx2Cx201x3E_0 output_0 = x24init_2();
    int row_0 = 0;
    for(;;)
    {
        if(!(row_0 < 1))
        {
            break;
        }
        BindlessAddressx3Cfloatx3E_0 weights_0 = getOffset_0(weightAddress_0, row_0 * 2);
        output_0.data_1[row_0] = 0.0 + this_2.data_0[0] * get_0(weights_0, 0U) + this_2.data_0[1] * get_0(weights_0, 1U);
        row_0 = row_0 + 1;
    }
    return output_0;
}

InlineVectorx3Cfloatx2Cx201x3E_0 linearTransform_1(InlineVectorx3Cfloatx2Cx202x3E_0 this_3, BindlessAddressx3Cfloatx3E_0 weightAddress_1, BindlessAddressx3Cfloatx3E_0 biasAddress_0)
{
    return InlineVectorx3Cfloatx2Cx201x3E_0(float[1](linearTransform_0(this_3, weightAddress_1).data_1[0] + get_0(biasAddress_0, 0U)));
}

layout(local_size_x = 1, local_size_y = 1, local_size_z = 1) in;
void main()
{
    uint id_0 = gl_GlobalInvocationID.x;
    BindlessAddressx3Cfloatx3E_0 address_0 = x24init_0(globalParams_0.numbers_0);
    atomicAdd(_slang_resource_heap_0[address_0.handle_1.x]._data[address_0.baseIndex_0 + id_0], linearTransform_1(x24init_1(float(id_0)), address_0, getOffset_0(address_0, 2)).data_1[0]);
}
