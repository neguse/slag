#version 450
#extension GL_EXT_shader_explicit_arithmetic_types_float16 : require
#extension GL_EXT_shader_16bit_storage : require
#extension GL_NV_shader_subgroup_partitioned : require
#extension GL_KHR_shader_subgroup_clustered : require
#extension GL_KHR_shader_subgroup_rotate : require
#extension GL_EXT_shader_subgroup_extended_types_float16 : require

layout(std430, binding = 0) buffer StructuredBuffer_uint_t_0
{
    uint _data[];
} values_0;

layout(std430, binding = 1) buffer StructuredBuffer_float16_t_t_0
{
    float16_t _data[];
} halves_0;

layout(local_size_x = 64, local_size_y = 1, local_size_z = 1) in;
void main()
{
    uint i_0 = gl_GlobalInvocationID.x;
    uint x_0 = values_0._data[i_0];
    uvec4 set_0 = subgroupPartitionNV(x_0);
    values_0._data[i_0] = subgroupClusteredAdd(x_0, 4U) + subgroupClusteredMax(uvec2(x_0, i_0), 8U).y + subgroupClusteredAnd(x_0, 2U);
    values_0._data[i_0] = values_0._data[i_0] + (subgroupRotate(x_0, i_0) + subgroupClusteredRotate(x_0, 1U, 4U));
    values_0._data[i_0] = values_0._data[i_0] + (subgroupPartitionedMulNV(x_0, set_0) + subgroupPartitionedInclusiveMinNV(x_0, set_0) + uint(subgroupPartitionedExclusiveMaxNV(int(x_0), set_0)));
    values_0._data[i_0] = values_0._data[i_0] + uint(subgroupPartitionedXorNV(x_0 > 2U, set_0));
    halves_0._data[i_0] = subgroupPartitionedMinNV(halves_0._data[i_0], set_0);
}
