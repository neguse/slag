#version 450
#extension GL_EXT_samplerless_texture_functions : require

layout(std430, binding = 0) buffer StructuredBuffer_int_t_0
{
    int _data[];
} list_0;

layout(binding = 0, set = 1)
uniform texture2D picture_0;

layout(local_size_x = 4, local_size_y = 1, local_size_z = 1) in;
void main()
{
    list_0._data[gl_GlobalInvocationID.x] = int(texelFetch(picture_0, ivec2(gl_GlobalInvocationID.xy), 0).x);
}
