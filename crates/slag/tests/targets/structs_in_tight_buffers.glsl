#version 450
#extension GL_EXT_shader_explicit_arithmetic_types_int64 : require
#extension GL_EXT_scalar_block_layout : require

struct Item_0
{
    uint64_t id_0;
    float weight_0;
};

struct Line_0
{
    Item_0 first_0;
    float tail_0;
    Item_0 items_0[2];
    float next_0;
};

layout(scalar, binding = 0) readonly buffer StructuredBuffer_Line_t_0
{
    Line_0 _data[];
} lines_0;

layout(scalar, binding = 1) buffer StructuredBuffer_Item_t_0
{
    Item_0 _data[];
} results_0;

layout(local_size_x = 4, local_size_y = 1, local_size_z = 1) in;
void main()
{
    uint i_0 = gl_GlobalInvocationID.x;
    results_0._data[i_0].id_0 = lines_0._data[i_0].first_0.id_0 + lines_0._data[i_0].items_0[1].id_0;
    results_0._data[i_0].weight_0 = lines_0._data[i_0].tail_0 + lines_0._data[i_0].next_0;
}
