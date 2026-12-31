#version 450

layout(std430, binding = 0) buffer StructuredBuffer_uint_t_0
{
    uint _data[];
} out_0;

layout(local_size_x = 4, local_size_y = 2, local_size_z = 1) in;
void main()
{
    out_0._data[gl_LocalInvocationIndex] = ((gl_GlobalInvocationID + gl_WorkGroupID) * gl_LocalInvocationID).y;
}
