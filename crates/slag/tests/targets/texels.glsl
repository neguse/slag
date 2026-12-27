#version 450
#extension GL_KHR_memory_scope_semantics : require

layout(r32ui)
layout(binding = 0, set = 1)
uniform uimage2D images_count_0;

layout(r32i)
layout(binding = 1, set = 1)
uniform iimage2DArray images_layers_0[2];

layout(r32ui)
layout(binding = 0)
uniform uimage3D room_0;

layout(r32ui)
layout(binding = 1)
uniform uimageBuffer list_0;

layout(r32f)
layout(binding = 2)
uniform image2D shade_0;

layout(std430, binding = 3) buffer StructuredBuffer_uint_t_0
{
    uint _data[];
} o_0;

uint add_0(uvec2 at_0, uint n_0)
{
    imageAtomicAdd(images_count_0, ivec2(at_0), n_0);
    return imageLoad(images_count_0, ivec2(at_0)).x;
}

layout(local_size_x = 8, local_size_y = 8, local_size_z = 1) in;
void main()
{
    imageStore(images_count_0, ivec2(gl_GlobalInvocationID.xy), uvec4(1U, 0U, 0U, 0U));
    uint sum_0 = add_0(gl_GlobalInvocationID.xy, gl_GlobalInvocationID.x);
    controlBarrier(gl_ScopeWorkgroup, gl_ScopeDevice, gl_StorageSemanticsShared | gl_StorageSemanticsImage | gl_StorageSemanticsBuffer, gl_SemanticsAcquireRelease);
    uint sum_1 = sum_0 + imageLoad(images_count_0, ivec2(gl_GlobalInvocationID.yx)).x;
    imageAtomicMax(images_layers_0[gl_GlobalInvocationID.x & 1U], ivec3(gl_GlobalInvocationID), 7);
    imageStore(images_layers_0[1U], ivec3(gl_GlobalInvocationID), ivec4(int(uint(imageLoad(images_layers_0[1U], ivec3(gl_GlobalInvocationID)).x) + 2U), 0, 0, 0));
    imageAtomicOr(room_0, ivec3(gl_GlobalInvocationID), 4U);
    imageStore(room_0, ivec3(gl_GlobalInvocationID), uvec4(imageLoad(room_0, ivec3(gl_GlobalInvocationID)).x ^ 1U, 0U, 0U, 0U));
    uint old_0 = imageAtomicCompSwap(list_0, int(gl_GlobalInvocationID.x), 3U, 4U);
    imageStore(list_0, int(gl_GlobalInvocationID.x), uvec4(old_0 + imageLoad(list_0, int(gl_GlobalInvocationID.y)).x, 0U, 0U, 0U));
    float before_0 = imageLoad(shade_0, ivec2(gl_GlobalInvocationID.xy)).x;
    imageStore(shade_0, ivec2(gl_GlobalInvocationID.xy), vec4(float(sum_1), 0.0, 0.0, 0.0));
    o_0._data[gl_GlobalInvocationID.x] = floatBitsToUint(before_0 + imageLoad(shade_0, ivec2(gl_GlobalInvocationID.xy)).x);
}

#version 450

layout(r32ui)
layout(binding = 0, set = 1)
uniform readonly uimage2D images_count_0;

layout(r32ui)
layout(binding = 1)
uniform readonly uimageBuffer list_0;

layout(std430, binding = 3) buffer StructuredBuffer_uint_t_0
{
    uint _data[];
} o_0;

layout(local_size_x = 8, local_size_y = 8, local_size_z = 1) in;
void main()
{
    o_0._data[gl_GlobalInvocationID.x] = imageLoad(images_count_0, ivec2(gl_GlobalInvocationID.xy)).x + imageLoad(list_0, int(gl_GlobalInvocationID.x)).x;
}
