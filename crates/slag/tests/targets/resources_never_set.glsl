#version 450
#extension GL_EXT_samplerless_texture_functions : require

layout(binding = 1)
uniform texture2D grass_0;

layout(binding = 2)
uniform sampler near_0;

struct Item_0
{
    vec4 color_0;
    uint count_0;
};

layout(binding = 3)
layout(std140) uniform block_Item_0
{
    vec4 color_0;
    uint count_0;
} day_0;

struct Item_1
{
    vec4 color_1;
    uint count_1;
};

layout(std430, binding = 4) buffer StructuredBuffer_Item_t_0
{
    Item_1 _data[];
} items_0;

layout(std430, binding = 5) buffer StructuredBuffer_vec4_t_0
{
    vec4 _data[];
} colors_0;

struct GlobalParams_0
{
    int kind_0;
};

layout(binding = 0)
layout(std140) uniform block_GlobalParams_0
{
    int kind_0;
} globalParams_0;

vec4 shade_0(float m_0, vec2 uv_0)
{
    vec4 sum_0 = textureLod(sampler2D(grass_0, near_0), uv_0, 0.0) * m_0;
    vec4 sum_1;
    if(globalParams_0.kind_0 == 7)
    {
        sum_1 = sum_0 + 0.0;
    }
    else
    {
        sum_1 = sum_0;
    }
    return sum_1;
}

layout(local_size_x = 4, local_size_y = 4, local_size_z = 1) in;
void main()
{
    vec4 sum_2 = shade_0(0.5, vec2(gl_GlobalInvocationID.xy) * 0.25);
    vec4 sum_3;
    if(globalParams_0.kind_0 == 1)
    {
        sum_3 = sum_2 + 0.0;
    }
    else
    {
        sum_3 = sum_2;
    }
    vec4 sum_4;
    if(globalParams_0.kind_0 == 2)
    {
        sum_4 = sum_3 + 0.0;
    }
    else
    {
        sum_4 = sum_3;
    }
    vec4 sum_5;
    if(globalParams_0.kind_0 == 3)
    {
        sum_5 = sum_4 + 0.0;
    }
    else
    {
        sum_5 = sum_4;
    }
    vec4 sum_6 = sum_5 + day_0.color_0;
    vec4 sum_7;
    if(globalParams_0.kind_0 == 4)
    {
        sum_7 = sum_6 + 0.0;
    }
    else
    {
        sum_7 = sum_6;
    }
    vec4 sum_8 = sum_7 + texelFetch(grass_0, ivec2(gl_GlobalInvocationID.xy), 1);
    items_0._data[gl_GlobalInvocationID.x].count_1 = 1U;
    colors_0._data[gl_GlobalInvocationID.x] = sum_8;
}
