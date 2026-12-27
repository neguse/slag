#version 450
#extension GL_EXT_samplerless_texture_functions : require

struct Surface_0
{
    int count_0;
};

struct Group_0
{
    Surface_0 surfaces_0[2];
    int padding_0;
};

struct Scene_0
{
    Group_0 groups_0[3];
};

layout(binding = 0, set = 1)
layout(std140) uniform block_Scene_0x5B2x5D_0
{
    Scene_0 _data[2];
} scenes_0;

layout(std430, binding = 1, set = 1) buffer StructuredBuffer_float_t_0
{
    float _data[];
} scenes_groups_surfaces_list_0[12];

layout(binding = 2, set = 1)
uniform texture2D scenes_groups_surfaces_image_0[12];

layout(std430, binding = 3, set = 1) buffer StructuredBuffer_float_t_1
{
    float _data[];
} scenes_all_0[2];

layout(binding = 0, set = 2)
uniform texture2D images_0[10];

layout(binding = 0, set = 3)
layout(std140) uniform block_Surface_0x5B4x5D_0
{
    Surface_0 _data[4];
} surfaces_1;

layout(std430, binding = 1, set = 3) buffer StructuredBuffer_float_t_2
{
    float _data[];
} surfaces_list_0[4];

struct Tool_0
{
    float scale_0;
};

layout(binding = 0, set = 4)
layout(std140) uniform block_Tool_0
{
    float scale_0;
} tool_0;

layout(binding = 0, set = 5)
layout(std140) uniform block_Surface_0x5B2x5D_0
{
    Surface_0 _data[2];
} tool_surfaces_0;

layout(std430, binding = 1, set = 5) buffer StructuredBuffer_float_t_3
{
    float _data[];
} tool_surfaces_list_0[2];

layout(binding = 1, set = 4)
layout(std140) uniform block_float_0
{
    float _data;
} tool_weights_0[3];

layout(std430, binding = 0) buffer StructuredBuffer_float_t_4
{
    float _data[];
} result_0;

layout(local_size_x = 1, local_size_y = 1, local_size_z = 1) in;
void main()
{
    result_0._data[0] = scenes_groups_surfaces_list_0[(gl_GlobalInvocationID.x * 3U + gl_GlobalInvocationID.y) * 2U + 1U]._data[gl_GlobalInvocationID.z] + scenes_all_0[1U]._data[0];
    result_0._data[1] = float(int(uint(scenes_0._data[0U].groups_0[2U].padding_0) + uint(scenes_0._data[0U].groups_0[gl_GlobalInvocationID.z].surfaces_0[0U].count_0)));
    result_0._data[2] = texelFetch(scenes_groups_surfaces_image_0[11U], ivec2(0), 0).x + texelFetch(images_0[gl_GlobalInvocationID.x * 5U + 3U], ivec2(0), 0).x;
    result_0._data[3] = surfaces_list_0[gl_GlobalInvocationID.x]._data[1] + float(surfaces_1._data[2U].count_0);
    result_0._data[4] = tool_surfaces_list_0[1U]._data[1] + float(tool_surfaces_0._data[gl_GlobalInvocationID.x].count_0) + tool_0.scale_0 * tool_weights_0[gl_GlobalInvocationID.y]._data + tool_weights_0[2U]._data;
}
