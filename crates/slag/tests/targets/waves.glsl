#version 450
#extension GL_KHR_shader_subgroup_arithmetic : require
#extension GL_KHR_shader_subgroup_basic : require
#extension GL_NV_shader_subgroup_partitioned : require
#extension GL_KHR_shader_subgroup_ballot : require

layout(std430, binding = 0) buffer StructuredBuffer_uint_0
{
    uint _data[];
} keys_0;

layout(std430, binding = 1) buffer StructuredBuffer_float_0
{
    float _data[];
} sums_0;

layout(std430, binding = 2) buffer StructuredBuffer_uint_1
{
    uint _data[];
} bits_0;

uint WavePrefixBitXor_0(uint expr_0)
{
    return subgroupExclusiveXor(expr_0);
}

void GroupMemoryBarrierWithWaveMaskSync_0(uint mask_0)
{
    subgroupBarrier();
}

layout(local_size_x = 64, local_size_y = 1, local_size_z = 1) in;
void main()
{
    uint i_0 = gl_GlobalInvocationID.x;
    uvec4 set_0 = subgroupPartitionNV(keys_0._data[i_0]);
    float x_0 = sums_0._data[i_0];
    sums_0._data[i_0] = subgroupPartitionedExclusiveAddNV(x_0, set_0) + subgroupPartitionedInclusiveMulNV(vec2(x_0, 2.0), set_0).y;
    bits_0._data[i_0] = subgroupPartitionedExclusiveAndNV(i_0, set_0) + subgroupPartitionedInclusiveOrNV(i_0, set_0);
    subgroupBarrier();
    bits_0._data[i_0] = bits_0._data[i_0] + (WavePrefixBitXor_0(i_0) + subgroupPartitionedExclusiveAddNV(i_0, uvec4(subgroupBallot(true).x, 0U, 0U, 0U)));
    GroupMemoryBarrierWithWaveMaskSync_0(3U);
    float _S1 = sums_0._data[i_0];
    mat2x2 value_0 = mat2x2(vec2(x_0), vec2(x_0));
    mat2x2 result_0;
    int i_1 = 0;
    for(;;)
    {
        if(!(i_1 < 2))
        {
            break;
        }
        result_0[i_1] = subgroupPartitionedAddNV(value_0[i_1], uvec4(5U, 0U, 0U, 0U));
        i_1 = i_1 + 1;
    }
    sums_0._data[i_0] = _S1 + result_0[1].x;
}
