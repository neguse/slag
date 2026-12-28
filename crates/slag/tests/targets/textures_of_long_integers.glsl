#version 450
#extension GL_EXT_shader_image_int64 : require
#extension GL_EXT_shader_explicit_arithmetic_types_int64 : require

layout(r64ui)
layout(binding = 0)
uniform u64image2D nearest_0;

layout(r64ui)
layout(binding = 1)
uniform u64image2DArray farthest_0;

layout(r64ui)
layout(binding = 2)
uniform readonly u64image2D before_0;

layout(r64ui)
layout(binding = 3)
uniform u64image2D after_0;

layout(std430, binding = 4) buffer StructuredBuffer_uvec2_t_0
{
    uvec2 _data[];
} result_0;

layout(local_size_x = 1, local_size_y = 1, local_size_z = 1) in;
void main()
{
    uint64_t surface_0 = (uint64_t(gl_GlobalInvocationID.z) << 32UL) | uint64_t(gl_GlobalInvocationID.x);
    imageAtomicMax(nearest_0, ivec2(gl_GlobalInvocationID.xy), surface_0);
    imageAtomicMin(farthest_0, ivec3(gl_GlobalInvocationID), surface_0);
    uint64_t old_0 = imageLoad(before_0, ivec2(gl_GlobalInvocationID.xy)).x;
    if(old_0 > surface_0)
    {
        imageStore(after_0, ivec2(gl_GlobalInvocationID.yx), u64vec4(old_0, 0UL, 0UL, 0UL));
    }
    result_0._data[gl_GlobalInvocationID.x] = uvec2(uint(old_0), uint(imageLoad(after_0, ivec2(gl_GlobalInvocationID.xy)).x >> 32UL));
}
