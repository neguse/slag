#version 450

layout(location = 0)
in vec4 tint_0;

layout(location = 0)
out vec4 color_0;

layout(location = 0, index = 1)
out vec4 factor_0;

void main()
{
    vec4 factor_1 = vec4(tint_0.w);
    color_0 = tint_0;
    factor_0 = factor_1;
}
