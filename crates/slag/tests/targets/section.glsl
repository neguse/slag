#version 450
#extension GL_ARB_fragment_shader_interlock : require

layout(location = 0)
in vec4 color_0;

layout(location = 0)
out vec4 entryPointParam_swap_0;

layout(rgba32f)
layout(binding = 0)
uniform image2D layers_0;

layout(pixel_interlock_ordered) in;
void main()
{
    uvec2 p_0 = uvec2(gl_FragCoord.xy);
    vec4 color_1 = sqrt(color_0);
    beginInvocationInterlockARB();
    vec4 old_0 = imageLoad(layers_0, ivec2(p_0));
    imageStore(layers_0, ivec2(p_0), color_1);
    endInvocationInterlockARB();
    entryPointParam_swap_0 = old_0;
}
