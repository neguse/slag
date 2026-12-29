#version 450
#extension GL_ARB_shader_draw_parameters : require

layout(location = 0)
in vec3 input_position_0;

layout(location = 2)
in vec2 input_uv_0;

layout(location = 1)
out vec2 entryPointParam_main_uv_0;

struct Push_0
{
    vec4 model_0[4];
    uint first_0;
};

layout(push_constant)
layout(std430) uniform block_Push_0
{
    vec4 model_0[4];
    uint first_0;
} push_0;

struct SLANG_ParameterGroup_Scene_0
{
    vec4 projection_0[4];
    float scales_0[2];
    float bias_0;
};

layout(binding = 1)
layout(std140) uniform block_SLANG_ParameterGroup_Scene_0
{
    vec4 projection_0[4];
    float scales_0[2];
    float bias_0;
} Scene_0;

void main()
{
    vec2 output_0 = input_uv_0 + Scene_0.bias_0;
    gl_Position = (vec4(input_position_0, 1.0) * mat4x4(push_0.model_0[0U], push_0.model_0[1U], push_0.model_0[2U], push_0.model_0[3U]) * Scene_0.scales_0[(uint(gl_VertexIndex) - uint(gl_BaseVertexARB) + push_0.first_0) & 1U]) * mat4x4(Scene_0.projection_0[0U], Scene_0.projection_0[1U], Scene_0.projection_0[2U], Scene_0.projection_0[3U]);
    entryPointParam_main_uv_0 = output_0;
}
