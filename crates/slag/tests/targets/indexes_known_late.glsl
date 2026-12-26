#version 450

shared float shared_0[4];

layout(std430, binding = 0) buffer StructuredBuffer_float_t_0
{
    float _data[];
} result_0;

struct Pack_0
{
    float list_0[3];
    vec2 pair_0;
    vec3 grid_0[3];
};

layout(std430, binding = 1) buffer StructuredBuffer_Pack_t_0
{
    Pack_0 _data[];
} packs_0;

layout(local_size_x = 1, local_size_y = 1, local_size_z = 1) in;
void main()
{
    uint _S1 = gl_GlobalInvocationID.x;
    float p_0 = packs_0._data[_S1].list_0[2U];
    vec3 _S2 = packs_0._data[_S1].grid_0[0U];
    vec3 _S3 = packs_0._data[_S1].grid_0[2U];
    vec2 p_1 = packs_0._data[_S1].pair_0;
    p_1.y = 2.0;
    uint _S4 = gl_GlobalInvocationID.x;
    packs_0._data[_S4].list_0[0U] = packs_0._data[_S1].list_0[0U];
    packs_0._data[_S4].list_0[1U] = 2.0;
    packs_0._data[_S4].list_0[2U] = p_0;
    packs_0._data[_S4].pair_0 = p_1;
    packs_0._data[_S4].grid_0[0U] = _S2;
    packs_0._data[_S4].grid_0[1U] = vec3(3.0, 4.0, 3.0);
    packs_0._data[_S4].grid_0[2U] = _S3;
    result_0._data[0] = 0.0 + 0.0 + 0.0 + 8.0;
    shared_0[2] = 1.0;
    result_0._data[1] = 0.0 + shared_0[2];
    float _S5 = 0.0 + 0.0;
    result_0._data[3] = 5.0;
    result_0._data[2] = _S5 + (result_0._data[3] + packs_0._data[3].list_0[1]);
}
