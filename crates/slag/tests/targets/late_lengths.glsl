#version 450
#extension GL_EXT_null_initializer : require
#extension GL_KHR_memory_scope_semantics : require

layout(constant_id = 0)
const int COUNT_0 = 4;

const int _S1 = (3 * COUNT_0) - 7 * ((3 * COUNT_0) / 7);

shared float together_0[_S1];

struct List_0
{
    float data_0[COUNT_0];
};

List_0 owned_0;

const int _S2 = 2 * COUNT_0;

struct Track_0
{
    int number_0;
    float at_0[_S2];
};

Track_0 start_0 = {};

struct Item_0
{
    vec3 at_1;
    float size_0;
};

struct Items_0
{
    int number_1;
    Item_0 all_0[COUNT_0];
};

layout(binding = 0)
layout(std140) uniform block_Items_0
{
    int number_1;
    Item_0 all_0[COUNT_0];
} items_0;

const int _S3 = 1 + COUNT_0;

struct Weights_0
{
    uint wide_0;
    uint pad_0;
    uint pad_1;
    uint pad_2;
    vec2 all_1[_S3];
};

layout(binding = 0, set = 1)
layout(std140) uniform block_Weights_0
{
    uint wide_0;
    uint pad_0;
    uint pad_1;
    uint pad_2;
    vec2 all_1[_S3];
} weights_0;

struct SLANG_ParameterGroup_Loose_0
{
    int first_0;
    uint pad_3;
    uint pad_4;
    uint pad_5;
    float list_0[_S2];
};

layout(binding = 1)
layout(std140) uniform block_SLANG_ParameterGroup_Loose_0
{
    int first_0;
    uint pad_3;
    uint pad_4;
    uint pad_5;
    float list_0[_S2];
} Loose_0;

layout(constant_id = 3)
const uint FEW_0 = 3U;

const int _S4 = int(FEW_0);

layout(binding = 2)
uniform texture2D images_all_0[_S4];

layout(binding = 3)
uniform sampler images_smooth_0;

layout(std430, binding = 4) buffer StructuredBuffer_float_t_0
{
    float _data[];
} many_0[_S3];

layout(std430, binding = 5) buffer StructuredBuffer_float_t_1
{
    float _data[];
} written_0;

float[_S2] zeros_0()
{
    float x[_S2] = {};
    return x;
}

struct List_1
{
    float data_1[_S2];
};

void assign_0(out float to[_S2], float from[_S2])
{
    for(int i = 0; i < int(_S2); i++)
    {
        to[i] = from[i];
    }
}

void assign_1(out List_1 to, List_1 from)
{
    assign_0(to.data_1, from.data_1);
}

void assign_2(out float to[COUNT_0], float from[COUNT_0])
{
    for(int i = 0; i < int(COUNT_0); i++)
    {
        to[i] = from[i];
    }
}

void assign_3(out List_0 to, List_0 from)
{
    assign_2(to.data_0, from.data_0);
}

void assign_4(out Track_0 to, Track_0 from)
{
    to.number_0 = from.number_0;
    assign_0(to.at_0, from.at_0);
}

struct Item_1
{
    vec4 at_2;
    float size_1;
};

struct List_2
{
    Item_1 data_2[COUNT_0];
};

void assign_5(out Item_1 to[COUNT_0], Item_1 from[COUNT_0])
{
    for(int i = 0; i < int(COUNT_0); i++)
    {
        to[i] = from[i];
    }
}

void assign_6(out List_2 to, List_2 from)
{
    assign_5(to.data_2, from.data_2);
}

struct List_3
{
    vec2 data_3[_S3];
};

void assign_7(out vec2 to[_S3], vec2 from[_S3])
{
    for(int i = 0; i < int(_S3); i++)
    {
        to[i] = from[i];
    }
}

void assign_8(out List_3 to, List_3 from)
{
    assign_7(to.data_3, from.data_3);
}

void fill_0(out List_0 a_0, float first_1)
{
    int i_0 = 0;
    for(;;)
    {
        if(!(i_0 < COUNT_0))
        {
            break;
        }
        a_0.data_0[i_0] = first_1 + float(i_0);
        i_0 = i_0 + 1;
    }
}

Track_0 make_0(int number_2)
{
    List_1 t_0;
    assign_1(t_0, List_1(zeros_0()));
    t_0.data_1[min(1, int(_S2) - 1)] = float(number_2);
    return Track_0(number_2, t_0.data_1);
}

layout(local_size_x = 4, local_size_y = 1, local_size_z = 1) in;
void main()
{
    together_0[gl_LocalInvocationIndex] = float(gl_LocalInvocationIndex);
    controlBarrier(gl_ScopeWorkgroup, gl_ScopeWorkgroup, gl_StorageSemanticsShared, gl_SemanticsAcquireRelease);
    List_0 a_1;
    fill_0(a_1, 1.0);
    assign_3(owned_0, a_1);
    Track_0 t_1;
    if(gl_LocalInvocationIndex == 0U)
    {
        assign_4(t_1, make_0(2));
    }
    else
    {
        assign_4(t_1, start_0);
    }
    uint _S5 = uint(COUNT_0);
    List_2 _S6;
    uint _S7 = 0U;
    for(;;)
    {
        if(!(_S7 < _S5))
        {
            break;
        }
        _S6.data_2[_S7] = Item_1(vec4(items_0.all_0[_S7].at_1, 0.0), items_0.all_0[_S7].size_0);
        _S7 = _S7 + 1U;
    }
    List_2 copied_0;
    assign_6(copied_0, _S6);
    uint _S8 = uint(1 + COUNT_0);
    List_3 _S9;
    uint _S10 = 0U;
    for(;;)
    {
        if(!(_S10 < _S8))
        {
            break;
        }
        _S9.data_3[_S10] = weights_0.all_1[_S10];
        _S10 = _S10 + 1U;
    }
    List_3 rows_0;
    assign_8(rows_0, _S9);
    written_0._data[0] = a_1.data_0[0] + a_1.data_0[3] + a_1.data_0[min(5, int(COUNT_0) - 1)] + owned_0.data_0[gl_LocalInvocationIndex] + t_1.at_0[min(1, int(_S2) - 1)] + t_1.at_0[gl_LocalInvocationIndex];
    written_0._data[1] = copied_0.data_2[gl_LocalInvocationIndex].size_1 + rows_0.data_3[gl_LocalInvocationIndex].y + items_0.all_0[gl_LocalInvocationIndex].at_1.z + Loose_0.list_0[gl_LocalInvocationIndex] + weights_0.all_1[gl_LocalInvocationIndex].x;
    written_0._data[2] = textureLod(sampler2D(images_all_0[gl_LocalInvocationIndex], images_smooth_0), vec2(0.0), 0.0).x;
    many_0[gl_LocalInvocationIndex]._data[0] = together_0[gl_LocalInvocationIndex] + float(bool(weights_0.wide_0));
}
