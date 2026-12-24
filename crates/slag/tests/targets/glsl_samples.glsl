#version 450

layout(rgba32f)
layout(binding = 0)
uniform image2DMS image_0;

layout(r32ui)
layout(binding = 1)
uniform uimage2DMSArray numbers_0;

layout(r32i)
layout(binding = 2)
uniform iimage2DMS signs_0;

layout(local_size_x = 1, local_size_y = 1, local_size_z = 1) in;
void main()
{
    ivec2 at_0 = ivec2(gl_GlobalInvocationID.xy);
    int s_0 = int(gl_GlobalInvocationID.z);
    imageStore(image_0, at_0, s_0, imageLoad(image_0, at_0, 1) + 1.0);
    imageAtomicAdd(numbers_0, ivec3(at_0, 2), s_0, 5U);
    uint old_0 = imageAtomicCompSwap(numbers_0, ivec3(at_0, 2), 3, 7U, 9U);
    imageStore(numbers_0, ivec3(at_0, 0), 0, uvec4(old_0));
    int _S1 = imageAtomicXor(signs_0, at_0, s_0, -3);
    imageAtomicMin(signs_0, at_0, 1, _S1);
}
