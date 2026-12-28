#version 450
#extension GL_EXT_null_initializer : require

struct List_0
{
    uint data_0[40000];
};

List_0 seen_0 = {};

struct Cell_0
{
    uint count_0;
    vec4 sum_0;
};

struct List_1
{
    Cell_0 data_1[32][64];
};

List_1 cells_0 = {};

layout(std430, binding = 0) buffer StructuredBuffer_float_t_0
{
    float _data[];
} result_0;

struct Table_0
{
    float data_2[5000];
};

Table_0 zeros_0()
{
    Table_0 x = {};
    return x;
}

Table_0 empty_0()
{
    return zeros_0();
}

layout(local_size_x = 1, local_size_y = 1, local_size_z = 1) in;
void main()
{
    uint _S1 = gl_GlobalInvocationID.x;
    seen_0.data_0[_S1] = seen_0.data_0[_S1] + 1U;
    uint _S2 = gl_GlobalInvocationID.x;
    uint _S3 = gl_GlobalInvocationID.y;
    cells_0.data_1[_S2][_S3].count_0 = cells_0.data_1[_S2][_S3].count_0 + seen_0.data_0[gl_GlobalInvocationID.z];
    Table_0 t_0 = empty_0();
    t_0.data_2[gl_GlobalInvocationID.x] = 1.0;
    result_0._data[0] = float(cells_0.data_1[gl_GlobalInvocationID.y][gl_GlobalInvocationID.x].count_0) + cells_0.data_1[gl_GlobalInvocationID.z][gl_GlobalInvocationID.x].sum_0.y + t_0.data_2[gl_GlobalInvocationID.y];
}
