#version 450

layout(r32ui)
layout(binding = 0)
uniform uimage2D image_0;

layout(r32ui)
layout(binding = 1)
uniform uimageBuffer texels_0;

layout(std430, binding = 2) buffer StructuredBuffer_uint_t_0
{
    uint _data[];
} numbers_0;

struct Item_0
{
    uint rows_0[2];
    uvec3 columns_0[2][1];
};

layout(std430, binding = 3) buffer StructuredBuffer_Item_t_0
{
    Item_0 _data[];
} items_0;

layout(local_size_x = 1, local_size_y = 1, local_size_z = 1) in;
void main()
{
    imageAtomicAdd(image_0, ivec2(gl_GlobalInvocationID.xy), 1U);
    uint old_0 = imageAtomicMax(texels_0, int(gl_GlobalInvocationID.x), gl_GlobalInvocationID.y);
    atomicOr(numbers_0._data[gl_GlobalInvocationID.x], old_0);
    atomicAdd(items_0._data[gl_GlobalInvocationID.x].rows_0[gl_GlobalInvocationID.y], 2U);
    atomicAdd(items_0._data[gl_GlobalInvocationID.x].columns_0[gl_GlobalInvocationID.y][0U][gl_GlobalInvocationID.z], 3U);
    items_0._data[gl_GlobalInvocationID.y].columns_0[1][0U][gl_GlobalInvocationID.z] = old_0;
}
