#version 450

const mat3x3 corner_0 = mat3x3(vec3(1.0, 2.0, 3.0), vec3(5.0, 6.0, 7.0), vec3(9.0, 10.0, 11.0));

struct Light_0
{
    vec3 color_0;
    mat2x2 turn_0;
};

Light_0 light_0 = Light_0(vec3(6.0, 4.0, 4.0), mat2x2(vec2(2.0, 0.0), vec2(2.0)));

const vec3 row_0 = vec3(5.0, 6.0, 7.0);

const float table_0[6] = float[6](0.0, 1.0, 4.0, 9.0, -1.0, 25.0);

int length_0 = 5;

layout(std430, binding = 0) buffer StructuredBuffer_float_t_0
{
    float _data[];
} o_0;

layout(local_size_x = 1, local_size_y = 1, local_size_z = 1) in;
void main()
{
    uint i_0 = gl_GlobalInvocationID.x;
    uint _S1 = i_0 % 3U;
    light_0.color_0[_S1] = light_0.color_0[_S1] + corner_0[_S1].z;
    uint _S2 = 4U * i_0;
    o_0._data[_S2] = light_0.color_0.y + light_0.turn_0[i_0 & 1U].x;
    o_0._data[_S2 + 1U] = row_0[_S1];
    o_0._data[_S2 + 2U] = table_0[i_0 % 6U];
    o_0._data[_S2 + 3U] = float(length_0);
}
