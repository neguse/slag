#version 450
#extension GL_EXT_samplerless_texture_functions : require

layout(std430, binding = 0) buffer StructuredBuffer_int_t_0
{
    int _data[];
} list_0;

layout(binding = 0, set = 1)
uniform texture2D picture_0;

layout(binding = 0, set = 2)
layout(std140) uniform block_int_0
{
    int _data;
} scale_0;

struct Tints_0
{
    float bias_0;
};

layout(binding = 0, set = 3)
layout(std140) uniform block_Tints_0
{
    float bias_0;
} tints_0;

layout(binding = 1, set = 3)
layout(std140) uniform block_float_0
{
    float _data;
} tints_main_0;

layout(binding = 2, set = 3)
layout(std140) uniform block_vec2x5B2x5D_0
{
    vec2 _data[2];
} tints_turn_0;

layout(local_size_x = 4, local_size_y = 1, local_size_z = 1) in;
void main()
{
    list_0._data[gl_GlobalInvocationID.x] = int(uint(int(texelFetch(picture_0, ivec2(gl_GlobalInvocationID.xy), 0).x + (tints_main_0._data + tints_turn_0._data[1].x + tints_0.bias_0))) * uint(scale_0._data));
}
