#version 460
#extension GL_EXT_control_flow_attributes : require
#extension GL_KHR_shader_subgroup_basic : require

layout(std430, binding = 0) buffer StructuredBuffer_float_t_0
{
    float _data[];
} sums_0;

struct Pair_0
{
    float a_0;
    float b_0;
};

float sum_of_0(Pair_0 p_0)
{
    return p_0.a_0 + p_0.b_0;
}

layout(local_size_x = 4, local_size_y = 1, local_size_z = 1) in;
void main()
{
    uint _S1 = gl_GlobalInvocationID.x;
    float _S2 = sum_of_0(Pair_0(float(gl_GlobalInvocationID.x), 0.5));
    sums_0._data[_S1] = _S2;
}
