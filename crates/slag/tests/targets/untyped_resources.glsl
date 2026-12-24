#version 450
#extension GL_EXT_nonuniform_qualifier : require

layout(std430, binding = 0, set = 1) readonly buffer StructuredBuffer_vec4_t_0
{
    vec4 _data[];
} resources_0[];

layout(binding = 0, set = 1)
uniform texture2D resources_1[];

layout(rgba32f)
layout(binding = 0, set = 1)
uniform writeonly image2D resources_2[];

layout(binding = 1, set = 1)
uniform sampler samplers_0[];

layout(std430, binding = 0) readonly buffer StructuredBuffer_vec4_t_1
{
    vec4 _data[];
} single_0;

layout(std430, binding = 1) buffer StructuredBuffer_vec4_t_2
{
    vec4 _data[];
} result_0;

vec4 first_0(uint from_0)
{
    return resources_0[from_0]._data[0];
}

vec4 first_1()
{
    return single_0._data[0];
}

layout(local_size_x = 4, local_size_y = 1, local_size_z = 1) in;
void main()
{
    vec4 c_0 = textureLod(sampler2D(resources_1[gl_GlobalInvocationID.x], samplers_0[1U]), vec2(gl_GlobalInvocationID.xy), 0.0) + first_0(gl_GlobalInvocationID.z);
    imageStore(resources_2[nonuniformEXT(gl_GlobalInvocationID.y)], ivec2(gl_GlobalInvocationID.xy), c_0);
    result_0._data[gl_GlobalInvocationID.x] = c_0 + first_1();
}
