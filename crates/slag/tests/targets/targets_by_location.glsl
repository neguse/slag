#version 450

layout(location = 0)
in vec2 at_0;

layout(location = 3)
out vec4 far_color_0;

layout(location = 4)
out vec4 far_glow_0;

layout(location = 0)
out vec4 free_0;

layout(location = 1)
out vec4 near_0;

void main()
{
    vec4 _S1 = at_0.yxyx;
    vec4 free_1 = at_0.xxyy;
    vec4 near_1 = at_0.yyxx;
    far_color_0 = at_0.xyxy;
    far_glow_0 = _S1;
    free_0 = free_1;
    near_0 = near_1;
}

#version 450

layout(location = 0)
in vec2 at_0;

layout(location = 1)
out vec4 entryPointParam_name_one_0;

layout(location = 0)
out vec4 entryPointParam_name_two_0;

void main()
{
    vec4 _S1 = at_0.yxyx;
    entryPointParam_name_one_0 = at_0.xyxy;
    entryPointParam_name_two_0 = _S1;
}
