#version 450
#extension GL_ARB_fragment_shader_interlock : require

layout(location = 0)
in vec4 color_0;

layout(location = 0)
out vec4 entryPointParam_blend_0;

layout(rgba32f)
layout(binding = 0)
uniform image2D layers_0;

layout(std430, binding = 1) buffer StructuredBuffer_uint_t_0
{
    uint _data[];
} counts_0;

layout(std430, binding = 2) buffer ByteAddressBuffer_0
{
    uint _data[];
} bytes_0;

layout(rgba32f)
layout(binding = 3)
uniform imageBuffer totals_0;

layout(pixel_interlock_ordered) in;
void main()
{
    beginInvocationInterlockARB();
    uvec2 p_0 = uvec2(gl_FragCoord.xy);
    vec4 _S1;
    if(color_0.w == 0.0)
    {
        _S1 = imageLoad(layers_0, ivec2(p_0));
    }
    else
    {
        uint _S2 = p_0.x;
        counts_0._data[_S2] = counts_0._data[_S2] + 1U;
        bytes_0._data[4U * p_0.y / 4U] = counts_0._data[p_0.x];
        uint _S3 = p_0.x;
        imageStore(totals_0, int(_S3), imageLoad(totals_0, int(_S3)) + color_0);
        vec4 all_0 = imageLoad(layers_0, ivec2(p_0)) * (1.0 - color_0.w) + color_0;
        imageStore(layers_0, ivec2(p_0), all_0);
        _S1 = all_0;
    }
    entryPointParam_blend_0 = _S1;
    endInvocationInterlockARB();
}
