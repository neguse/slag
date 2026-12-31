#version 450

layout(rgba16f)
layout(binding = 0)
uniform writeonly image2D named_0;

layout(rgba8)
layout(binding = 1)
uniform writeonly image2D many_0[2];

layout(rgba32f)
layout(binding = 3)
uniform writeonly image2D plain_0;

layout(rgba8)
layout(binding = 4)
uniform writeonly image2D positive_0;

layout(rgba8_snorm)
layout(binding = 5)
uniform writeonly image2D signed_0;

layout(std430, binding = 6) readonly buffer ByteAddressBuffer_0
{
    uint _data[];
} ids_0;

layout(local_size_x = 1, local_size_y = 1, local_size_z = 1) in;
void main()
{
    uvec2 _S1 = uvec3(ids_0._data[0U], ids_0._data[1U], ids_0._data[2U]).xy;
    imageStore(named_0, ivec2(_S1), vec4(0.0));
    imageStore(many_0[1], ivec2(_S1), vec4(0.0));
    imageStore(plain_0, ivec2(_S1), vec4(0.0));
    imageStore(positive_0, ivec2(_S1), vec4(0.0));
    imageStore(signed_0, ivec2(_S1), vec4(0.0));
}
