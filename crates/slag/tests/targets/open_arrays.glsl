#version 450
#extension GL_EXT_nonuniform_qualifier : require
#extension GL_EXT_samplerless_texture_functions : require

layout(binding = 0)
uniform sampler2D textures_0[4];

layout(binding = 1)
uniform texture2D depths_0[2];

layout(std430, binding = 2) buffer StructuredBuffer_vec4_t_0
{
    vec4 _data[];
} result_0;

vec4 Set_at_0(uint i_0, vec2 uv_0)
{
    return textureLod(textures_0[nonuniformEXT(i_0)], uv_0, 0.0);
}

vec4 blend_0(uint i_1)
{
    return Set_at_0(i_1, vec2(0.5)) + Set_at_0(i_1 + 1U, vec2(0.25));
}

vec4 both_0(uint i_2)
{
    return blend_0(i_2);
}

layout(local_size_x = 1, local_size_y = 1, local_size_z = 1) in;
void main()
{
    ivec3 _S1 = ivec3(gl_GlobalInvocationID);
    result_0._data[0] = both_0(gl_GlobalInvocationID.x) * texelFetch(depths_0[gl_GlobalInvocationID.y], _S1.xy, _S1.z).x;
}
