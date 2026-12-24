#version 450
#extension GL_EXT_samplerless_texture_functions : require

layout(binding = 0)
uniform sampler2D base_0;

layout(binding = 1)
uniform sampler2D layers_0[3];

layout(binding = 2)
uniform sampler2DShadow shadow_0;

layout(binding = 3)
uniform texture2D plain_0;

layout(binding = 4)
uniform sampler smooth_0;

layout(std430, binding = 5) buffer StructuredBuffer_vec4_t_0
{
    vec4 _data[];
} colors_0;

vec4 read_0(vec2 at_0)
{
    uvec2 size_0 = uvec2(textureSize(base_0, 0));
    return textureLod(base_0, at_0, 0.0) + texelFetch(base_0, ivec2(at_0 * vec2(float(size_0.x), float(size_0.y))), 0);
}

vec4 read_1(uint t_0, vec2 at_1)
{
    uvec2 size_1 = uvec2(textureSize(layers_0[t_0], 0));
    return textureLod(layers_0[t_0], at_1, 0.0) + texelFetch(layers_0[t_0], ivec2(at_1 * vec2(float(size_1.x), float(size_1.y))), 0);
}

vec4 read_2(vec2 at_2)
{
    uvec2 size_2 = uvec2(textureSize(plain_0, 0));
    return textureLod(sampler2D(plain_0, smooth_0), at_2, 0.0) + texelFetch(plain_0, ivec2(at_2 * vec2(float(size_2.x), float(size_2.y))), 0);
}

layout(local_size_x = 4, local_size_y = 1, local_size_z = 1) in;
void main()
{
    vec2 at_3 = vec2(gl_GlobalInvocationID.xy) * 0.25;
    colors_0._data[gl_GlobalInvocationID.x] = (read_0(at_3) + read_1(1U, at_3) + read_2(at_3)) * textureLod(shadow_0, vec3(at_3, 0.5), 0.0);
}
