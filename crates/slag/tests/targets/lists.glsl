#version 450

struct Lamp_0
{
    vec3 color_0;
    float power_0;
    float reach_0[2];
};

layout(binding = 0)
layout(std140) uniform block_Lamp_0
{
    vec3 color_0;
    float power_0;
    float reach_0[2];
} lamps_0[3];

struct Tint_0
{
    float amount_0;
};

layout(binding = 1)
layout(std140) uniform block_Tint_0
{
    float amount_0;
} tints_0[2];

layout(binding = 2)
layout(std140) uniform block_vec4_0
{
    vec4 _data;
} plain_0[2];

layout(std430, binding = 3) buffer StructuredBuffer_vec4_t_0
{
    vec4 _data[];
} result_0;

struct Lamp_1
{
    vec4 color_1;
    float power_1;
    float reach_1[2];
};

vec3 shine_0(Lamp_1 lamp_0, float distance_0)
{
    float t_0;
    if(distance_0 < lamp_0.reach_1[0])
    {
        t_0 = 1.0;
    }
    else
    {
        t_0 = lamp_0.reach_1[1];
    }
    return lamp_0.color_1.xyz * (lamp_0.power_1 * t_0);
}

layout(local_size_x = 4, local_size_y = 1, local_size_z = 1) in;
void main()
{
    uint _S1 = gl_GlobalInvocationID.y;
    uint _S2 = gl_GlobalInvocationID.z;
    vec3 _S3 = shine_0(Lamp_1(vec4(lamps_0[_S1].color_0, 0.0), lamps_0[_S1].power_0, float[2](lamps_0[_S1].reach_0[0U], lamps_0[_S1].reach_0[1U])), 1.0) + shine_0(Lamp_1(vec4(lamps_0[_S2].color_0, 0.0), lamps_0[_S2].power_0, float[2](lamps_0[_S2].reach_0[0U], lamps_0[_S2].reach_0[1U])), 2.0);
    result_0._data[gl_GlobalInvocationID.x] = vec4(_S3, lamps_0[0U].power_0);
    uint _S4 = gl_GlobalInvocationID.x;
    result_0._data[_S4] = result_0._data[_S4] * (plain_0[gl_GlobalInvocationID.y]._data * tints_0[gl_GlobalInvocationID.y].amount_0);
}
