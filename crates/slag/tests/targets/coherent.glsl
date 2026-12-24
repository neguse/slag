#version 450
#extension GL_KHR_memory_scope_semantics : require

struct Counts_0
{
    uint done_0;
    uint waiting_0[4];
};

coherent layout(std430, binding = 0) buffer StructuredBuffer_Counts_t_0
{
    Counts_0 _data[];
} counts_0;

coherent layout(std430, binding = 1) buffer StructuredBuffer_float_t_0
{
    float _data[];
} values_0;

layout(std430, binding = 2) buffer StructuredBuffer_float_t_1
{
    float _data[];
} others_0;

coherent layout(std430, binding = 3) buffer ByteAddressBuffer_0
{
    uint _data[];
} raw_0;

layout(r32f)
layout(binding = 0, set = 1)
uniform coherent image2D images_depth_0;

layout(r32f)
layout(binding = 1, set = 1)
uniform readonly image2D images_plain_0;

coherent layout(std430, binding = 4) readonly buffer StructuredBuffer_float_t_2
{
    float _data[];
} fixed_0;

void add_0(uint i_0, float x_0)
{
    values_0._data[i_0] = values_0._data[i_0] + x_0;
}

void add_1(uint i_1, float x_1)
{
    others_0._data[i_1] = others_0._data[i_1] + x_1;
}

layout(local_size_x = 8, local_size_y = 1, local_size_z = 1) in;
void main()
{
    atomicAdd(counts_0._data[0].done_0, 1U);
    counts_0._data[1].waiting_0[gl_GlobalInvocationID.y] = 2U;
    add_0(gl_GlobalInvocationID.x, fixed_0._data[gl_GlobalInvocationID.x]);
    add_1(gl_GlobalInvocationID.x, 1.0);
    raw_0._data[4U * gl_GlobalInvocationID.x / 4U] = raw_0._data[0U] + 1U;
    imageStore(images_depth_0, ivec2(gl_GlobalInvocationID.xy), vec4(imageLoad(images_depth_0, ivec2(gl_GlobalInvocationID.yx)).x + imageLoad(images_plain_0, ivec2(gl_GlobalInvocationID.xy)).x, 0.0, 0.0, 0.0));
    memoryBarrier(gl_ScopeDevice, gl_StorageSemanticsShared | gl_StorageSemanticsImage | gl_StorageSemanticsBuffer, gl_SemanticsAcquireRelease);
}
