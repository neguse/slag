#version 450

layout(rgba32f)
layout(binding = 0)
uniform image2DMS image_0;

layout(r32ui)
layout(binding = 1)
uniform uimage2DMSArray numbers_0;

layout(rg32f)
layout(binding = 2)
uniform writeonly image2DMS pairs_0;

layout(local_size_x = 1, local_size_y = 1, local_size_z = 1) in;
void main()
{
    imageStore(image_0, ivec2(gl_GlobalInvocationID.xy), int(gl_GlobalInvocationID.z), imageLoad(image_0, ivec2(gl_GlobalInvocationID.xy), 1) + 1.0);
    imageStore(numbers_0, ivec3(gl_GlobalInvocationID), 2, uvec4(imageLoad(numbers_0, ivec3(gl_GlobalInvocationID), 1).x + 3U, 0U, 0U, 0U));
    imageStore(pairs_0, ivec2(gl_GlobalInvocationID.xy), 3, vec4(vec2(1.0, 2.0), 0.0, 0.0));
}
