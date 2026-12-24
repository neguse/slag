#version 450
#extension GL_EXT_null_initializer : require
#extension GL_KHR_memory_scope_semantics : require

layout(constant_id = 0)
const int COUNT_0 = 4;

const int _S1 = (3 * COUNT_0) - 7 * ((3 * COUNT_0) / 7);

shared float together_0[_S1];

float owned_0[COUNT_0];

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

void assign_0(out float to[_S2], float from[_S2])
{
    for(int i = 0; i < int(_S2); i++)
    {
        to[i] = from[i];
    }
}

void assign_1(out float to[COUNT_0], float from[COUNT_0])
{
    for(int i = 0; i < int(COUNT_0); i++)
    {
        to[i] = from[i];
    }
}

void assign_2(out Track_0 to, Track_0 from)
{
    to.number_0 = from.number_0;
    assign_0(to.at_0, from.at_0);
}

struct Item_1
{
    vec3 at_2;
    float size_1;
};

void assign_3(out Item_1 to[COUNT_0], Item_1 from[COUNT_0])
{
    for(int i = 0; i < int(COUNT_0); i++)
    {
        to[i] = from[i];
    }
}

void assign_4(out vec2 to[_S3], vec2 from[_S3])
{
    for(int i = 0; i < int(_S3); i++)
    {
        to[i] = from[i];
    }
}

void fill_0(out float a_0[COUNT_0], float first_1)
{
    int i_0 = 0;
    for(;;)
    {
        if(!(i_0 < COUNT_0))
        {
            break;
        }
        a_0[i_0] = first_1 + float(i_0);
        i_0 = i_0 + 1;
    }
}

Track_0 make_0(int number_2)
{
    float t_0[_S2];
    assign_0(t_0, zeros_0());
    t_0[min(1, int(_S2) - 1)] = float(number_2);
    return Track_0(number_2, t_0);
}

layout(local_size_x = 4, local_size_y = 1, local_size_z = 1) in;
void main()
{
    together_0[gl_LocalInvocationIndex] = float(gl_LocalInvocationIndex);
    controlBarrier(gl_ScopeWorkgroup, gl_ScopeWorkgroup, gl_StorageSemanticsShared, gl_SemanticsAcquireRelease);
    float a_1[COUNT_0];
    fill_0(a_1, 1.0);
    assign_1(owned_0, a_1);
    Track_0 t_1;
    if(gl_LocalInvocationIndex == 0U)
    {
        assign_2(t_1, make_0(2));
    }
    else
    {
        assign_2(t_1, start_0);
    }
    uint _S5 = uint(COUNT_0);
    Item_1 _S6[COUNT_0];
    uint _S7 = 0U;
    for(;;)
    {
        if(!(_S7 < _S5))
        {
            break;
        }
        _S6[_S7] = Item_1(items_0.all_0[_S7].at_1, items_0.all_0[_S7].size_0);
        _S7 = _S7 + 1U;
    }
    Item_1 copied_0[COUNT_0];
    assign_3(copied_0, _S6);
    uint _S8 = uint(1 + COUNT_0);
    vec2 _S9[_S3];
    uint _S10 = 0U;
    for(;;)
    {
        if(!(_S10 < _S8))
        {
            break;
        }
        _S9[_S10] = weights_0.all_1[_S10];
        _S10 = _S10 + 1U;
    }
    vec2 rows_0[_S3];
    assign_4(rows_0, _S9);
    written_0._data[0] = a_1[0] + a_1[3] + a_1[min(5, int(COUNT_0) - 1)] + owned_0[gl_LocalInvocationIndex] + t_1.at_0[min(1, int(_S2) - 1)] + t_1.at_0[gl_LocalInvocationIndex];
    written_0._data[1] = copied_0[gl_LocalInvocationIndex].size_1 + rows_0[gl_LocalInvocationIndex].y + items_0.all_0[gl_LocalInvocationIndex].at_1.z + Loose_0.list_0[gl_LocalInvocationIndex] + weights_0.all_1[gl_LocalInvocationIndex].x;
    written_0._data[2] = textureLod(sampler2D(images_all_0[gl_LocalInvocationIndex], images_smooth_0), vec2(0.0), 0.0).x;
    many_0[gl_LocalInvocationIndex]._data[0] = together_0[gl_LocalInvocationIndex] + float(bool(weights_0.wide_0));
}
