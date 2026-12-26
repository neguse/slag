#version 450
#extension GL_EXT_samplerless_texture_functions : require

layout(binding = 0)
uniform texture2D image_0;

layout(binding = 1)
uniform texture2DArray images_0;

layout(binding = 2)
uniform itexture3D solid_0;

layout(std430, binding = 3) buffer StructuredBuffer_vec4_t_0
{
    vec4 _data[];
} results_0;

layout(local_size_x = 4, local_size_y = 1, local_size_z = 1) in;
void main()
{
    results_0._data[gl_GlobalInvocationID.x] = texelFetch(image_0, ivec2(gl_GlobalInvocationID.xy) + ivec2(8, -9), 0) + texelFetch(images_0, ivec3(gl_GlobalInvocationID) + ivec3(-100, 0, 0), 1).x + vec4(texelFetch(solid_0, ivec3(gl_GlobalInvocationID) + ivec3(1, 2, 300), 0)) + texelFetchOffset(image_0, ivec2(gl_GlobalInvocationID.xy), 1, ivec2(-8, 7));
}
