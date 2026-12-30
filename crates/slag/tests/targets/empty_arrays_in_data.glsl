#version 450
#extension GL_ARB_shader_draw_parameters : require

layout(location = 0)
out float entryPointParam_corner_lights_0_far_0;

layout(location = 1)
out float entryPointParam_corner_lights_1_far_0;

layout(location = 2)
out float entryPointParam_corner_share_0;

struct Light_0
{
    float far_0;
};

struct Settings_0
{
    vec4 many_0[8];
    Light_0 lights_0[2];
};

layout(binding = 0)
layout(std140) uniform block_Settings_0
{
    vec4 many_0[8];
    Light_0 lights_0[2];
} settings_0;

void main()
{
    uint id_0 = uint(gl_VertexIndex) - uint(gl_BaseVertexARB);
    float _S1 = settings_0.many_0[id_0].x;
    float _S2;
    if(id_0 < 0U)
    {
        _S2 = 0.0 + 0.0;
    }
    else
    {
        _S2 = 0.0;
    }
    float c_0 = _S1 + _S2;
    gl_Position = settings_0.many_0[id_0];
    entryPointParam_corner_lights_0_far_0 = 0.0;
    entryPointParam_corner_lights_1_far_0 = 0.0;
    entryPointParam_corner_share_0 = c_0;
}

#version 450

layout(location = 1)
in float c_lights_1_far_0;

layout(location = 2)
in float c_share_0;

layout(location = 0)
out vec4 entryPointParam_colour_0;

void main()
{
    entryPointParam_colour_0 = vec4(c_share_0 + c_lights_1_far_0);
}
