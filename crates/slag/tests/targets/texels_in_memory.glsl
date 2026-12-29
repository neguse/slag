#version 450
#extension GL_ARB_sparse_texture2 : require
#extension GL_EXT_shader_explicit_arithmetic_types_int16 : require
#extension GL_EXT_shader_16bit_storage : require

layout(rgba32f)
layout(binding = 0)
uniform readonly image2DMS samples_0;

layout(r16ui)
layout(binding = 1)
uniform readonly uimage2DArray layers_0;

layout(rg32f)
layout(binding = 2)
uniform readonly image3D pairs_0;

layout(std430, binding = 3) buffer StructuredBuffer_vec4_t_0
{
    vec4 _data[];
} result_0;

layout(local_size_x = 1, local_size_y = 1, local_size_z = 1) in;
void main()
{
    ivec3 id_0 = ivec3(gl_GlobalInvocationID);
    uint a_0;
    vec4 _S1;
    a_0 = uint(sparseImageLoadARB(samples_0, id_0.xy + ivec2(1, 0), id_0.z, _S1));
    result_0._data[0] = _S1 * float(a_0);
    uint b_0;
    uvec4 _S2;
    b_0 = uint(sparseImageLoadARB(layers_0, id_0 + 1, _S2));
    result_0._data[1] = vec4(float(uint(uint16_t(_S2.x)) * b_0));
    uint c_0;
    vec4 _S3;
    c_0 = uint(sparseImageLoadARB(pairs_0, id_0 + ivec3(1, 2, 3), _S3));
    result_0._data[2] = vec4(float(c_0));
}
