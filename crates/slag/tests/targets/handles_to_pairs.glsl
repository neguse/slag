#version 450
#extension GL_EXT_nonuniform_qualifier : require
#extension GL_EXT_samplerless_texture_functions : require

struct Object_0
{
    uvec2 picture_0;
    uvec2 plain_0;
};

layout(std430, binding = 0) readonly buffer StructuredBuffer_Object_t_0
{
    Object_0 _data[];
} objects_0;

layout(std430, binding = 1) buffer StructuredBuffer_vec4_t_0
{
    vec4 _data[];
} colors_0;

layout(binding = 1, set = 1)
uniform sampler2D _slang_resource_heap_0[];

layout(binding = 2, set = 1)
uniform texture2D _slang_resource_heap_1[];

vec4 pick_0(uint picture_1)
{
    return textureLod(_slang_resource_heap_0[picture_1], vec2(0.5), 0.0);
}

layout(local_size_x = 4, local_size_y = 1, local_size_z = 1) in;
void main()
{
    uint _S1 = gl_GlobalInvocationID.x;
    colors_0._data[gl_GlobalInvocationID.x] = pick_0(objects_0._data[_S1].picture_0.x) + texelFetch(_slang_resource_heap_1[objects_0._data[_S1].plain_0.x], ivec2(0), 0);
}
